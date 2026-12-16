//! Central VoxShunt real-time audio engine:
//! Reconciles app routing rules, manages WASAPI Process Loopback captures,
//! mixes audio into per-profile `voxshunt-dsp` processors, and renders to physical outputs.

use crate::com::ComGuard;
use crate::devices::{get_default_playback_device_id, list_playback_devices};
use crate::error::{AudioError, AudioResult};
use crate::loopback::{ProcessLoopbackCapture, ENGINE_CHANNELS, ENGINE_SAMPLE_RATE};
use crate::policy::{
    clear_all_persisted_app_endpoints, get_app_playback_endpoint, reset_app_playback_endpoint,
    set_app_playback_endpoint,
};
use crate::render::WasapiRenderStream;
use crate::sessions::list_audio_apps;
use crate::types::{EngineStatus, ProfileConfig, ProfileMeterUpdate, RoutingRule};
use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use rtrb::{Consumer, Producer};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use voxshunt_dsp::{ProfileDspParams, ProfileProcessor, SharedDspParams};

#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW,
};

/// Mixer tick size: 10 ms = 480 stereo frames @ 48 kHz.
const MIX_BLOCK_FRAMES: usize = (ENGINE_SAMPLE_RATE as usize) / 100;
const MIX_BLOCK_SAMPLES: usize = MIX_BLOCK_FRAMES * (ENGINE_CHANNELS as usize);

/// Maximum buffered capture audio per stream before trimming excess (~45 ms).
const MAX_CAPTURE_QUEUE_SAMPLES: usize =
    (ENGINE_SAMPLE_RATE as usize) * (ENGINE_CHANNELS as usize) * 45 / 1000;

pub type MeterCallback = Arc<dyn Fn(Vec<ProfileMeterUpdate>) + Send + Sync>;
pub type LedgerCallback = Arc<dyn Fn(Vec<u32>) + Send + Sync>;

enum MixerCommand {
    UpsertProfile {
        profile_id: String,
        target_device_id: Option<String>,
        shared_dsp: Arc<SharedDspParams>,
    },
    RemoveProfile {
        profile_id: String,
    },
    SetVirtualSink {
        sink_id: Option<String>,
    },
    AddCaptureStream {
        pid: u32,
        profile_id: String,
        consumer: Consumer<f32>,
    },
    ReassignCaptureStream {
        pid: u32,
        profile_id: String,
    },
    RemoveCaptureStream {
        pid: u32,
    },
    ClearAllCaptures,
    Shutdown,
}

struct ManagedProfile {
    config: ProfileConfig,
    shared_dsp: Arc<SharedDspParams>,
}

struct ActiveCapture {
    _app_id: String,
    profile_id: String,
    capture: ProcessLoopbackCapture,
}

struct EngineState {
    running: bool,
    virtual_sink_id: Option<String>,
    profiles: HashMap<String, ManagedProfile>,
    rules: HashMap<String, RoutingRule>,   // app_id -> rule
    captures: HashMap<u32, ActiveCapture>, // pid -> active loopback capture
    routed_pids: HashSet<u32>,
    last_error: Option<String>,
}

/// Thread-safe handle to the running VoxShunt audio routing & DSP engine.
pub struct AudioEngine {
    state: Arc<Mutex<EngineState>>,
    mixer_tx: Sender<MixerCommand>,
    reconcile_tx: Sender<()>,
    stop_flag: Arc<AtomicBool>,
    active_renders_count: Arc<std::sync::atomic::AtomicUsize>,
    ledger_cb: Option<LedgerCallback>,
    mixer_thread: Option<JoinHandle<()>>,
    reconciler_thread: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn new(
        meter_cb: Option<MeterCallback>,
        ledger_cb: Option<LedgerCallback>,
    ) -> AudioResult<Self> {
        let state = Arc::new(Mutex::new(EngineState {
            running: false,
            virtual_sink_id: None,
            profiles: HashMap::new(),
            rules: HashMap::new(),
            captures: HashMap::new(),
            routed_pids: HashSet::new(),
            last_error: None,
        }));

        let (mixer_tx, mixer_rx) = crossbeam_channel::unbounded();
        let (reconcile_tx, reconcile_rx) = crossbeam_channel::bounded(8);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let active_renders_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));

        let mixer_renders = active_renders_count.clone();
        let mixer_thread = thread::Builder::new()
            .name("voxshunt-mixer".into())
            .spawn(move || {
                let _com = ComGuard::init_mta();
                run_mixer_loop(mixer_rx, meter_cb, mixer_renders);
            })
            .map_err(|e| AudioError::Engine(format!("Failed to spawn mixer thread: {e}")))?;

        let rec_state = state.clone();
        let rec_mixer_tx = mixer_tx.clone();
        let rec_stop = stop_flag.clone();
        let rec_ledger = ledger_cb.clone();
        let reconciler_thread = thread::Builder::new()
            .name("voxshunt-reconciler".into())
            .spawn(move || {
                let _com = ComGuard::init_mta();
                run_reconciler_loop(rec_state, rec_mixer_tx, reconcile_rx, rec_stop, rec_ledger);
            })
            .map_err(|e| AudioError::Engine(format!("Failed to spawn reconciler thread: {e}")))?;

        Ok(Self {
            state,
            mixer_tx,
            reconcile_tx,
            stop_flag,
            active_renders_count,
            ledger_cb,
            mixer_thread: Some(mixer_thread),
            reconciler_thread: Some(reconciler_thread),
        })
    }

    /// Synchronize full profile list, routing rules, and virtual sink into the engine.
    pub fn apply_configuration(
        &self,
        virtual_sink_id: Option<String>,
        profiles: &[ProfileConfig],
        rules: &[RoutingRule],
    ) {
        {
            let mut st = self.state.lock();
            let sink_changed = st.virtual_sink_id != virtual_sink_id;
            st.virtual_sink_id = virtual_sink_id.clone();

            let _ = self.mixer_tx.send(MixerCommand::SetVirtualSink {
                sink_id: virtual_sink_id,
            });

            // Remove deleted profiles
            let incoming_ids: HashSet<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
            let removed: Vec<String> = st
                .profiles
                .keys()
                .filter(|id| !incoming_ids.contains(id.as_str()))
                .cloned()
                .collect();
            for id in removed {
                st.profiles.remove(&id);
                let _ = self
                    .mixer_tx
                    .send(MixerCommand::RemoveProfile { profile_id: id });
            }

            // Upsert profiles
            for prof in profiles {
                if let Some(existing) = st.profiles.get_mut(&prof.id) {
                    let target_changed = existing.config.target_device_id != prof.target_device_id;
                    existing.shared_dsp.update(prof.dsp.clone());
                    existing.config = prof.clone();
                    if target_changed {
                        let _ = self.mixer_tx.send(MixerCommand::UpsertProfile {
                            profile_id: prof.id.clone(),
                            target_device_id: prof.target_device_id.clone(),
                            shared_dsp: existing.shared_dsp.clone(),
                        });
                    }
                } else {
                    let shared = SharedDspParams::new(prof.dsp.clone());
                    let _ = self.mixer_tx.send(MixerCommand::UpsertProfile {
                        profile_id: prof.id.clone(),
                        target_device_id: prof.target_device_id.clone(),
                        shared_dsp: shared.clone(),
                    });
                    st.profiles.insert(
                        prof.id.clone(),
                        ManagedProfile {
                            config: prof.clone(),
                            shared_dsp: shared,
                        },
                    );
                }
            }

            // Replace rules
            st.rules.clear();
            for r in rules {
                st.rules.insert(r.app_id.to_ascii_lowercase(), r.clone());
            }

            // If virtual sink changed while running, unroute current PIDs so reconciler re-routes them cleanly.
            if sink_changed && st.running {
                unroute_all_locked(&mut st, &self.mixer_tx, self.ledger_cb.as_ref());
            }
        }

        self.trigger_reconcile();
    }

    /// Lock-free instant DSP update (volume, mute, EQ) for a single profile without touching audio routing.
    pub fn update_profile_dsp(&self, profile_id: &str, dsp: ProfileDspParams) {
        let mut st = self.state.lock();
        if let Some(prof) = st.profiles.get_mut(profile_id) {
            prof.config.dsp = dsp.clone();
            prof.shared_dsp.update(dsp);
        }
    }

    /// Update a profile's target physical output device live.
    pub fn set_profile_target_device(&self, profile_id: &str, target_device_id: Option<String>) {
        let mut st = self.state.lock();
        if let Some(prof) = st.profiles.get_mut(profile_id) {
            prof.config.target_device_id = target_device_id.clone();
            let _ = self.mixer_tx.send(MixerCommand::UpsertProfile {
                profile_id: profile_id.to_string(),
                target_device_id,
                shared_dsp: prof.shared_dsp.clone(),
            });
        }
    }

    /// Start active per-app routing and real-time audio processing.
    pub fn start(&self) -> AudioResult<()> {
        {
            let mut st = self.state.lock();
            if st.virtual_sink_id.is_none() {
                st.last_error = Some("Select a virtual audio sink first.".into());
                return Err(AudioError::NoVirtualSink);
            }
            st.running = true;
            st.last_error = None;
        }
        self.trigger_reconcile();
        Ok(())
    }

    /// Stop active routing, tear down captures, and restore every routed app to Windows default output.
    pub fn stop(&self) {
        let mut st = self.state.lock();
        st.running = false;
        unroute_all_locked(&mut st, &self.mixer_tx, self.ledger_cb.as_ref());
    }

    /// Emergency reset: stops routing and clears ALL persisted Windows per-app audio endpoint overrides.
    pub fn emergency_reset_all_routing(&self) -> AudioResult<()> {
        self.stop();
        clear_all_persisted_app_endpoints()
    }

    /// Restore a list of PIDs left behind by an unclean crash on a previous run,
    /// and surgically restore any currently running apps still persisted to `virtual_sink_id`.
    pub fn recover_orphaned_routes(pids: &[u32], virtual_sink_id: Option<&str>) {
        for &pid in pids {
            let _ = reset_app_playback_endpoint(pid);
        }
        if let Some(sink_id) = virtual_sink_id {
            restore_apps_persisted_to_sink(sink_id);
        }
    }

    pub fn trigger_reconcile(&self) {
        let _ = self.reconcile_tx.try_send(());
    }

    pub fn status(&self) -> EngineStatus {
        let st = self.state.lock();
        let sink_name = st.virtual_sink_id.as_ref().and_then(|id| {
            list_playback_devices()
                .ok()
                .and_then(|devs| devs.into_iter().find(|d| &d.id == id).map(|d| d.name))
        });
        EngineStatus {
            running: st.running,
            virtual_sink_id: st.virtual_sink_id.clone(),
            virtual_sink_name: sink_name,
            active_captures: st.captures.len(),
            active_renders: self.active_renders_count.load(Ordering::Relaxed),
            sample_rate: ENGINE_SAMPLE_RATE,
            last_error: st.last_error.clone(),
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop();
        self.stop_flag.store(true, Ordering::Release);
        let _ = self.reconcile_tx.try_send(());
        let _ = self.mixer_tx.send(MixerCommand::Shutdown);
        if let Some(h) = self.reconciler_thread.take() {
            let _ = h.join();
        }
        if let Some(h) = self.mixer_thread.take() {
            let _ = h.join();
        }
    }
}

fn restore_apps_persisted_to_sink(sink_id: &str) {
    let Ok(apps) = list_audio_apps() else {
        return;
    };
    for app in apps {
        for pid in app.pids {
            let persisted = get_app_playback_endpoint(pid).ok().flatten();
            if persisted.as_deref() == Some(sink_id) {
                let _ = reset_app_playback_endpoint(pid);
            }
        }
    }
}

fn unroute_all_locked(
    st: &mut EngineState,
    mixer_tx: &Sender<MixerCommand>,
    ledger_cb: Option<&LedgerCallback>,
) {
    let _ = mixer_tx.send(MixerCommand::ClearAllCaptures);
    for (_, mut cap) in st.captures.drain() {
        cap.capture.stop();
    }
    for pid in st.routed_pids.drain() {
        if let Err(e) = reset_app_playback_endpoint(pid) {
            tracing::warn!(pid, "Failed to reset app playback endpoint on stop: {e}");
        }
    }
    if let Some(ref sink_id) = st.virtual_sink_id {
        restore_apps_persisted_to_sink(sink_id);
    }
    if let Some(cb) = ledger_cb {
        cb(Vec::new());
    }
}

fn run_reconciler_loop(
    state: Arc<Mutex<EngineState>>,
    mixer_tx: Sender<MixerCommand>,
    reconcile_rx: Receiver<()>,
    stop_flag: Arc<AtomicBool>,
    ledger_cb: Option<LedgerCallback>,
) {
    while !stop_flag.load(Ordering::Acquire) {
        let _ = reconcile_rx.recv_timeout(Duration::from_millis(1200));
        if stop_flag.load(Ordering::Acquire) {
            break;
        }
        reconcile_once(&state, &mixer_tx, ledger_cb.as_ref());
    }
}

fn reconcile_once(
    state: &Arc<Mutex<EngineState>>,
    mixer_tx: &Sender<MixerCommand>,
    ledger_cb: Option<&LedgerCallback>,
) {
    // Snapshot desired state quickly without holding lock across Windows COM calls.
    let (running, sink_id, rules, valid_profiles) = {
        let st = state.lock();
        if !st.running {
            return;
        }
        let Some(sink) = st.virtual_sink_id.clone() else {
            return;
        };
        let valid: HashSet<String> = st.profiles.keys().cloned().collect();
        (st.running, sink, st.rules.clone(), valid)
    };

    if !running {
        return;
    }

    let apps = match list_audio_apps() {
        Ok(a) => a,
        Err(e) => {
            tracing::warn!("Session scan failed during reconcile: {e}");
            return;
        }
    };

    // Build desired mapping: pid -> (app_id, profile_id)
    let mut desired: HashMap<u32, (String, String)> = HashMap::new();
    for app in &apps {
        let key = app.app_id.to_ascii_lowercase();
        if let Some(rule) = rules.get(&key) {
            if valid_profiles.contains(&rule.profile_id) {
                for &pid in &app.pids {
                    desired.insert(pid, (key.clone(), rule.profile_id.clone()));
                }
            }
        }
    }

    // Reconcile against active captures.
    let mut st = state.lock();
    if !st.running {
        return;
    }

    let mut ledger_dirty = false;

    // 1. Remove captures whose PID exited, died, or is no longer matched by any rule.
    let stale_pids: Vec<u32> = st
        .captures
        .iter()
        .filter(|(&pid, cap)| !desired.contains_key(&pid) || !cap.capture.is_alive())
        .map(|(&pid, _)| pid)
        .collect();

    for pid in stale_pids {
        let _ = mixer_tx.send(MixerCommand::RemoveCaptureStream { pid });
        if let Some(mut old) = st.captures.remove(&pid) {
            old.capture.stop();
        }
        if st.routed_pids.remove(&pid) {
            let _ = reset_app_playback_endpoint(pid);
            ledger_dirty = true;
        }
    }

    // 2. Reassign or start captures for desired PIDs.
    for (pid, (app_id, profile_id)) in desired {
        if let Some(existing) = st.captures.get_mut(&pid) {
            if existing.profile_id != profile_id {
                existing.profile_id = profile_id.clone();
                let _ = mixer_tx.send(MixerCommand::ReassignCaptureStream { pid, profile_id });
            }
            continue;
        }

        // Park the app's Windows default audio endpoint on the silent virtual sink.
        if let Err(e) = set_app_playback_endpoint(pid, &sink_id) {
            tracing::warn!(pid, app = %app_id, "Failed to park app on virtual sink: {e}");
            st.last_error = Some(format!("Routing {app_id} failed: {e}"));
            continue;
        }
        st.routed_pids.insert(pid);
        ledger_dirty = true;

        match ProcessLoopbackCapture::start(pid) {
            Ok((capture, consumer)) => {
                let _ = mixer_tx.send(MixerCommand::AddCaptureStream {
                    pid,
                    profile_id: profile_id.clone(),
                    consumer,
                });
                st.captures.insert(
                    pid,
                    ActiveCapture {
                        _app_id: app_id,
                        profile_id,
                        capture,
                    },
                );
            }
            Err(e) => {
                tracing::warn!(pid, app = %app_id, "Failed to start loopback capture: {e}");
                st.last_error = Some(format!("Capture {app_id} failed: {e}"));
                // Roll back policy routing so the app isn't left stranded silent!
                let _ = reset_app_playback_endpoint(pid);
                st.routed_pids.remove(&pid);
                ledger_dirty = true;
            }
        }
    }

    if ledger_dirty {
        if let Some(cb) = ledger_cb {
            let pids: Vec<u32> = st.routed_pids.iter().copied().collect();
            cb(pids);
        }
    }
}

struct MixerProfileSlot {
    target_device_id: Option<String>,
    processor: ProfileProcessor,
}

struct CaptureInput {
    profile_id: String,
    consumer: Consumer<f32>,
}

struct ActiveRenderSlot {
    stream: WasapiRenderStream,
    producer: Producer<f32>,
}

fn run_mixer_loop(
    rx: Receiver<MixerCommand>,
    meter_cb: Option<MeterCallback>,
    active_renders_count: Arc<std::sync::atomic::AtomicUsize>,
) {
    // Elevate mixer thread to Pro Audio priority via MMCSS.
    #[cfg(windows)]
    let mmcss_handle = unsafe {
        let mut task_index = 0u32;
        let task_name: Vec<u16> = "Pro Audio"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        AvSetMmThreadCharacteristicsW(PCWSTR(task_name.as_ptr()), &mut task_index).ok()
    };

    let mut profiles: HashMap<String, MixerProfileSlot> = HashMap::new();
    let mut captures: HashMap<u32, CaptureInput> = HashMap::new();
    let mut renders: HashMap<String, ActiveRenderSlot> = HashMap::new();
    let mut virtual_sink_id: Option<String> = None;

    // Pre-allocated scratch buffers so the 10 ms real-time tick performs zero allocations.
    let mut profile_buf = vec![0.0_f32; MIX_BLOCK_SAMPLES];
    let mut device_bufs: HashMap<String, Vec<f32>> = HashMap::new();
    let mut meter_updates: Vec<ProfileMeterUpdate> = Vec::with_capacity(8);

    let tick_duration = Duration::from_millis(10);
    let mut next_tick = Instant::now() + tick_duration;
    let mut last_meter_emit = Instant::now();
    let mut cached_default_dev: Option<String> = get_default_playback_device_id().ok().flatten();
    let mut last_default_check = Instant::now();

    'mixer: loop {
        // Drain all pending control commands without blocking.
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                MixerCommand::UpsertProfile {
                    profile_id,
                    target_device_id,
                    shared_dsp,
                } => {
                    if let Some(slot) = profiles.get_mut(&profile_id) {
                        slot.target_device_id = target_device_id;
                    } else {
                        profiles.insert(
                            profile_id,
                            MixerProfileSlot {
                                target_device_id,
                                processor: ProfileProcessor::new(
                                    shared_dsp,
                                    ENGINE_SAMPLE_RATE as f32,
                                ),
                            },
                        );
                    }
                }
                MixerCommand::RemoveProfile { profile_id } => {
                    profiles.remove(&profile_id);
                }
                MixerCommand::SetVirtualSink { sink_id } => {
                    virtual_sink_id = sink_id;
                }
                MixerCommand::AddCaptureStream {
                    pid,
                    profile_id,
                    consumer,
                } => {
                    captures.insert(
                        pid,
                        CaptureInput {
                            profile_id,
                            consumer,
                        },
                    );
                }
                MixerCommand::ReassignCaptureStream { pid, profile_id } => {
                    if let Some(cap) = captures.get_mut(&pid) {
                        cap.profile_id = profile_id;
                    }
                }
                MixerCommand::RemoveCaptureStream { pid } => {
                    captures.remove(&pid);
                }
                MixerCommand::ClearAllCaptures => {
                    captures.clear();
                }
                MixerCommand::Shutdown => break 'mixer,
            }
        }

        // Refresh Windows default playback device every ~2 seconds for profiles with target_device_id == None.
        if last_default_check.elapsed() >= Duration::from_secs(2) {
            cached_default_dev = get_default_playback_device_id().ok().flatten();
            last_default_check = Instant::now();
        }

        // Zero any active device mix buffers.
        for buf in device_bufs.values_mut() {
            buf.fill(0.0);
        }

        let mut active_target_devices: HashSet<String> = HashSet::new();
        let emit_meters =
            meter_cb.is_some() && last_meter_emit.elapsed() >= Duration::from_millis(33);
        if emit_meters {
            meter_updates.clear();
        }

        // Mix every profile that has active captures (or still update meter decay smoothly).
        for (profile_id, slot) in profiles.iter_mut() {
            profile_buf.fill(0.0);
            let mut has_input = false;

            for cap in captures.values_mut() {
                if cap.profile_id != *profile_id {
                    continue;
                }
                has_input = true;

                // Keep capture latency bounded if this stream drifted slightly ahead.
                let queued = cap.consumer.slots();
                if queued > MAX_CAPTURE_QUEUE_SAMPLES + MIX_BLOCK_SAMPLES {
                    let drop_samples = ((queued - MAX_CAPTURE_QUEUE_SAMPLES) / 2) * 2;
                    if let Ok(chunk) = cap.consumer.read_chunk(drop_samples) {
                        chunk.commit_all();
                    }
                }

                let avail = cap.consumer.slots().min(MIX_BLOCK_SAMPLES);
                let aligned = (avail / 2) * 2;
                if aligned > 0 {
                    if let Ok(chunk) = cap.consumer.read_chunk(aligned) {
                        let (s1, s2) = chunk.as_slices();
                        for (dst, &src) in profile_buf.iter_mut().zip(s1.iter()) {
                            *dst += src;
                        }
                        if !s2.is_empty() {
                            for (dst, &src) in profile_buf[s1.len()..].iter_mut().zip(s2.iter()) {
                                *dst += src;
                            }
                        }
                        chunk.commit_all();
                    }
                }
            }

            let meter = slot.processor.process_interleaved_stereo(&mut profile_buf);
            if emit_meters {
                meter_updates.push(ProfileMeterUpdate {
                    profile_id: profile_id.clone(),
                    meter,
                });
            }

            if !has_input {
                continue;
            }

            let resolved_target = slot
                .target_device_id
                .as_ref()
                .or(cached_default_dev.as_ref())
                .cloned();

            let Some(target_id) = resolved_target else {
                continue;
            };

            // Feedback loop guard: never render back into the virtual parking sink!
            if virtual_sink_id.as_deref() == Some(target_id.as_str()) {
                continue;
            }

            active_target_devices.insert(target_id.clone());
            let dev_buf = device_bufs
                .entry(target_id)
                .or_insert_with(|| vec![0.0_f32; MIX_BLOCK_SAMPLES]);
            for (dst, &src) in dev_buf.iter_mut().zip(profile_buf.iter()) {
                *dst += src;
            }
        }

        // Tear down render streams that are no longer targeted or died (e.g., unplugged headphones).
        let stale_renders: Vec<String> = renders
            .iter()
            .filter(|(id, r)| !active_target_devices.contains(id.as_str()) || !r.stream.is_alive())
            .map(|(id, _)| id.clone())
            .collect();
        for id in stale_renders {
            if let Some(mut slot) = renders.remove(&id) {
                slot.stream.stop();
            }
            device_bufs.remove(&id);
        }

        // Spin up needed render streams and push mixed audio.
        for dev_id in &active_target_devices {
            if !renders.contains_key(dev_id) {
                match WasapiRenderStream::start(dev_id) {
                    Ok((stream, producer)) => {
                        renders.insert(dev_id.clone(), ActiveRenderSlot { stream, producer });
                    }
                    Err(e) => {
                        tracing::warn!(device = %dev_id, "Failed to open WASAPI render stream: {e}");
                        continue;
                    }
                }
            }

            if let (Some(render_slot), Some(buf)) =
                (renders.get_mut(dev_id), device_bufs.get(dev_id))
            {
                // Clamp master device sum safely in case multiple hot profiles share one physical output.
                let free = render_slot.producer.slots().min(buf.len());
                if free > 0 {
                    if let Ok(chunk) = render_slot.producer.write_chunk_uninit(free) {
                        chunk.fill_from_iter(buf[..free].iter().map(|&s| s.clamp(-0.995, 0.995)));
                    }
                }
            }
        }

        active_renders_count.store(renders.len(), Ordering::Relaxed);

        if emit_meters {
            if let Some(ref cb) = meter_cb {
                cb(meter_updates.clone());
            }
            last_meter_emit = Instant::now();
        }

        // Pace cleanly to 10 ms ticks without cumulative drift.
        let now = Instant::now();
        if next_tick > now {
            thread::sleep(next_tick - now);
            next_tick += tick_duration;
        } else {
            next_tick = now + tick_duration;
        }
    }

    for (_, mut slot) in renders.drain() {
        slot.stream.stop();
    }
    active_renders_count.store(0, Ordering::Relaxed);

    #[cfg(windows)]
    if let Some(h) = mmcss_handle {
        unsafe {
            let _ = AvRevertMmThreadCharacteristics(h);
        }
    }
}

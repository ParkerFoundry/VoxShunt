//! Shared-mode WASAPI physical output renderer with automatic sample-rate/format conversion.

use crate::com::ComGuard;
use crate::devices::open_playback_device;
use crate::error::{AudioError, AudioResult};
use crate::loopback::{canonical_wave_format, ENGINE_CHANNELS, ENGINE_SAMPLE_RATE};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

/// Output ring buffer capacity (~250 ms of 48 kHz stereo float32 audio).
const RENDER_RING_SAMPLES: usize = (ENGINE_SAMPLE_RATE as usize) * (ENGINE_CHANNELS as usize) / 4;

/// Maximum queued audio kept in render ring buffer before trimming excess (~50 ms).
const MAX_QUEUED_RENDER_SAMPLES: usize =
    (ENGINE_SAMPLE_RATE as usize) * (ENGINE_CHANNELS as usize) / 20;

#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
#[cfg(windows)]
use windows::Win32::Media::Audio::{
    IAudioClient, IAudioRenderClient, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
};
#[cfg(windows)]
use windows::Win32::System::Com::CLSCTX_ALL;
#[cfg(windows)]
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW,
    WaitForSingleObject,
};

/// Active WASAPI playback stream targeting one physical output endpoint.
pub struct WasapiRenderStream {
    pub device_id: String,
    stop_flag: Arc<AtomicBool>,
    alive_flag: Arc<AtomicBool>,
    join_handle: Option<JoinHandle<()>>,
}

impl WasapiRenderStream {
    #[cfg(windows)]
    pub fn start(device_id: &str) -> AudioResult<(Self, Producer<f32>)> {
        let (producer, consumer) = RingBuffer::<f32>::new(RENDER_RING_SAMPLES);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let alive_flag = Arc::new(AtomicBool::new(true));

        let dev_id = device_id.to_string();
        let dev_id_thread = dev_id.clone();
        let stop_clone = stop_flag.clone();
        let alive_clone = alive_flag.clone();
        let (init_tx, init_rx) = crossbeam_channel::bounded::<AudioResult<()>>(1);

        let join_handle = thread::Builder::new()
            .name("voxshunt-render".into())
            .spawn(move || {
                let _com = ComGuard::init_mta();
                let res = run_render_loop(&dev_id_thread, consumer, stop_clone, &init_tx);
                if let Err(err) = res {
                    tracing::warn!(device = %dev_id_thread, "WASAPI render exited with error: {err}");
                }
                alive_clone.store(false, Ordering::Release);
            })
            .map_err(|e| AudioError::Engine(format!("Failed to spawn render thread: {e}")))?;

        match init_rx.recv() {
            Ok(Ok(())) => Ok((
                Self {
                    device_id: dev_id,
                    stop_flag,
                    alive_flag,
                    join_handle: Some(join_handle),
                },
                producer,
            )),
            Ok(Err(e)) => {
                let _ = join_handle.join();
                Err(e)
            }
            Err(_) => {
                let _ = join_handle.join();
                Err(AudioError::Engine(format!(
                    "Render thread for device {device_id} terminated before init"
                )))
            }
        }
    }

    #[cfg(not(windows))]
    pub fn start(device_id: &str) -> AudioResult<(Self, Producer<f32>)> {
        let (producer, _consumer) = RingBuffer::<f32>::new(RENDER_RING_SAMPLES);
        Ok((
            Self {
                device_id: device_id.to_string(),
                stop_flag: Arc::new(AtomicBool::new(false)),
                alive_flag: Arc::new(AtomicBool::new(false)),
                join_handle: None,
            },
            producer,
        ))
    }

    pub fn is_alive(&self) -> bool {
        self.alive_flag.load(Ordering::Acquire)
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WasapiRenderStream {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
fn run_render_loop(
    device_id: &str,
    mut consumer: Consumer<f32>,
    stop_flag: Arc<AtomicBool>,
    init_tx: &crossbeam_channel::Sender<AudioResult<()>>,
) -> AudioResult<()> {
    let (device, _) = match open_playback_device(Some(device_id)) {
        Ok(d) => d,
        Err(e) => {
            let _ = init_tx.send(Err(e));
            return Ok(());
        }
    };

    let client: IAudioClient = match unsafe { device.Activate(CLSCTX_ALL, None) } {
        Ok(c) => c,
        Err(e) => {
            let _ = init_tx.send(Err(e.into()));
            return Ok(());
        }
    };

    let format = canonical_wave_format();
    let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
        | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
        | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;

    let init_res = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            200_000, // 20 ms shared buffer
            0,
            &format.Format,
            None,
        )
    };
    if let Err(e) = init_res {
        let _ = init_tx.send(Err(e.into()));
        return Ok(());
    }

    let buffer_frames = match unsafe { client.GetBufferSize() } {
        Ok(n) => n,
        Err(e) => {
            let _ = init_tx.send(Err(e.into()));
            return Ok(());
        }
    };

    let event = match unsafe { CreateEventW(None, false, false, PCWSTR::null()) } {
        Ok(ev) => ev,
        Err(e) => {
            let _ = init_tx.send(Err(e.into()));
            return Ok(());
        }
    };

    if let Err(e) = unsafe { client.SetEventHandle(event) } {
        unsafe {
            let _ = CloseHandle(event);
        }
        let _ = init_tx.send(Err(e.into()));
        return Ok(());
    }

    let render_client: IAudioRenderClient = match unsafe { client.GetService() } {
        Ok(r) => r,
        Err(e) => {
            unsafe {
                let _ = CloseHandle(event);
            }
            let _ = init_tx.send(Err(e.into()));
            return Ok(());
        }
    };

    // Prime initial buffer with silence so Start() begins cleanly without a click.
    if let Ok(ptr) = unsafe { render_client.GetBuffer(buffer_frames) } {
        let total_samples = (buffer_frames as usize) * (ENGINE_CHANNELS as usize);
        let out = unsafe { std::slice::from_raw_parts_mut(ptr as *mut f32, total_samples) };
        out.fill(0.0);
        let _ = unsafe { render_client.ReleaseBuffer(buffer_frames, 0) };
    }

    if let Err(e) = unsafe { client.Start() } {
        unsafe {
            let _ = CloseHandle(event);
        }
        let _ = init_tx.send(Err(e.into()));
        return Ok(());
    }

    let mut task_index = 0u32;
    let mmcss_handle = unsafe {
        let task_name: Vec<u16> = "Pro Audio"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        AvSetMmThreadCharacteristicsW(PCWSTR(task_name.as_ptr()), &mut task_index).ok()
    };

    let _ = init_tx.send(Ok(()));

    while !stop_flag.load(Ordering::Acquire) {
        let wait = unsafe { WaitForSingleObject(event, 40) };
        if wait != WAIT_OBJECT_0 {
            continue;
        }

        let padding = match unsafe { client.GetCurrentPadding() } {
            Ok(p) => p,
            Err(_) => break,
        };
        let available_frames = buffer_frames.saturating_sub(padding);
        if available_frames == 0 {
            continue;
        }

        let needed_samples = (available_frames as usize) * (ENGINE_CHANNELS as usize);

        // Trim any excess latency buildup so clock drift never accumulates over long sessions.
        let queued = consumer.slots();
        if queued > MAX_QUEUED_RENDER_SAMPLES + needed_samples {
            let drop_samples = ((queued - MAX_QUEUED_RENDER_SAMPLES) / 2) * 2;
            if let Ok(chunk) = consumer.read_chunk(drop_samples) {
                chunk.commit_all();
            }
        }

        let Ok(ptr) = (unsafe { render_client.GetBuffer(available_frames) }) else {
            break;
        };
        let out = unsafe { std::slice::from_raw_parts_mut(ptr as *mut f32, needed_samples) };

        let to_read = consumer.slots().min(needed_samples);
        let mut written = 0usize;
        if to_read > 0 {
            if let Ok(chunk) = consumer.read_chunk(to_read) {
                let (s1, s2) = chunk.as_slices();
                out[..s1.len()].copy_from_slice(s1);
                written = s1.len();
                if !s2.is_empty() {
                    out[written..written + s2.len()].copy_from_slice(s2);
                    written += s2.len();
                }
                chunk.commit_all();
            }
        }

        // Pad any remaining frames cleanly with silence on underrun.
        if written < needed_samples {
            out[written..].fill(0.0);
        }

        if unsafe { render_client.ReleaseBuffer(available_frames, 0) }.is_err() {
            break;
        }
    }

    unsafe {
        let _ = client.Stop();
        if let Some(h) = mmcss_handle {
            let _ = AvRevertMmThreadCharacteristics(h);
        }
        let _ = CloseHandle(event);
    }

    Ok(())
}

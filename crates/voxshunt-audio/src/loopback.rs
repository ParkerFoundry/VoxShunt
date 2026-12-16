//! Real-time per-process WASAPI loopback capture via `VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK`.

use crate::com::ComGuard;
use crate::error::{AudioError, AudioResult};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

pub const ENGINE_SAMPLE_RATE: u32 = 48_000;
pub const ENGINE_CHANNELS: u16 = 2;

/// Ring buffer capacity (~250 ms of 48 kHz stereo float32 audio).
const CAPTURE_RING_SAMPLES: usize = (ENGINE_SAMPLE_RATE as usize) * (ENGINE_CHANNELS as usize) / 4;

#[cfg(windows)]
use windows::core::{implement, Interface, GUID, HRESULT, PCWSTR, PROPVARIANT};
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
#[cfg(windows)]
use windows::Win32::Media::Audio::{
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVEFORMATEXTENSIBLE_0,
};
#[cfg(windows)]
use windows::Win32::Media::KernelStreaming::{
    SPEAKER_FRONT_LEFT, SPEAKER_FRONT_RIGHT, WAVE_FORMAT_EXTENSIBLE,
};
#[cfg(windows)]
use windows::Win32::System::Com::BLOB;
#[cfg(windows)]
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, SetEvent,
    WaitForSingleObject,
};
#[cfg(windows)]
use windows::Win32::System::Variant::VT_BLOB;

/// Standard `KSDATAFORMAT_SUBTYPE_IEEE_FLOAT` GUID (`{00000003-0000-0010-8000-00aa00389b71}`).
#[cfg(windows)]
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: GUID =
    GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);

/// Stack-owned `VT_BLOB` PROPVARIANT matching the Win32 ABI layout without heap-owning the blob.
#[cfg(windows)]
#[repr(C)]
struct RawBlobPropVariant {
    vt: u16,
    w_reserved1: u16,
    w_reserved2: u16,
    w_reserved3: u16,
    blob: BLOB,
}

/// Build the canonical 48 kHz stereo 32-bit IEEE float `WAVEFORMATEXTENSIBLE`.
#[cfg(windows)]
pub(crate) fn canonical_wave_format() -> WAVEFORMATEXTENSIBLE {
    let block_align = ENGINE_CHANNELS * 4;
    let avg_bytes_per_sec = ENGINE_SAMPLE_RATE * (block_align as u32);
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
            nChannels: ENGINE_CHANNELS,
            nSamplesPerSec: ENGINE_SAMPLE_RATE,
            nAvgBytesPerSec: avg_bytes_per_sec,
            nBlockAlign: block_align,
            wBitsPerSample: 32,
            cbSize: (std::mem::size_of::<WAVEFORMATEXTENSIBLE>()
                - std::mem::size_of::<WAVEFORMATEX>()) as u16,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 {
            wValidBitsPerSample: 32,
        },
        dwChannelMask: SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
        SubFormat: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
    }
}

#[cfg(windows)]
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct ActivationHandler {
    event: HANDLE,
}

#[cfg(windows)]
impl IActivateAudioInterfaceCompletionHandler_Impl for ActivationHandler_Impl {
    fn ActivateCompleted(
        &self,
        _activateoperation: Option<&IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        unsafe {
            let _ = SetEvent(self.event);
        }
        Ok(())
    }
}

#[cfg(windows)]
fn activate_process_loopback_client(pid: u32) -> AudioResult<IAudioClient> {
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null())? };
    let handler: IActivateAudioInterfaceCompletionHandler = ActivationHandler { event }.into();

    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };

    const _: () = assert!(
        std::mem::size_of::<RawBlobPropVariant>() == std::mem::size_of::<PROPVARIANT>()
    );

    let prop = RawBlobPropVariant {
        vt: VT_BLOB.0,
        w_reserved1: 0,
        w_reserved2: 0,
        w_reserved3: 0,
        blob: BLOB {
            cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            pBlobData: (&mut params as *mut AUDIOCLIENT_ACTIVATION_PARAMS).cast(),
        },
    };

    let async_op = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some((&prop as *const RawBlobPropVariant).cast::<PROPVARIANT>()),
            &handler,
        )?
    };

    // Wait up to 3 seconds for activation to complete.
    let wait_res = unsafe { WaitForSingleObject(event, 3000) };
    unsafe {
        let _ = CloseHandle(event);
    }

    if wait_res != WAIT_OBJECT_0 {
        return Err(AudioError::Windows(format!(
            "Process loopback activation timed out for PID {pid}"
        )));
    }

    let mut activate_hr = HRESULT(0);
    let mut activated_iface = None;
    unsafe {
        async_op.GetActivateResult(&mut activate_hr, &mut activated_iface)?;
    }
    activate_hr.ok()?;

    let unknown = activated_iface.ok_or_else(|| {
        AudioError::Windows(format!(
            "Process loopback activation returned null interface for PID {pid}"
        ))
    })?;

    Ok(unknown.cast::<IAudioClient>()?)
}

/// Active background thread capturing audio for a single target process tree.
pub struct ProcessLoopbackCapture {
    pub pid: u32,
    stop_flag: Arc<AtomicBool>,
    alive_flag: Arc<AtomicBool>,
    join_handle: Option<JoinHandle<()>>,
}

impl ProcessLoopbackCapture {
    /// Start capturing stereo 48 kHz float32 audio for `pid`, returning the capture handle
    /// and the lock-free `rtrb::Consumer<f32>` for the real-time mixer.
    #[cfg(windows)]
    pub fn start(pid: u32) -> AudioResult<(Self, Consumer<f32>)> {
        let (producer, consumer) = RingBuffer::<f32>::new(CAPTURE_RING_SAMPLES);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let alive_flag = Arc::new(AtomicBool::new(true));

        let stop_clone = stop_flag.clone();
        let alive_clone = alive_flag.clone();
        let (init_tx, init_rx) = crossbeam_channel::bounded::<AudioResult<()>>(1);

        let join_handle = thread::Builder::new()
            .name(format!("voxshunt-cap-{pid}"))
            .spawn(move || {
                let _com = ComGuard::init_mta();
                let res = run_capture_loop(pid, producer, stop_clone, &init_tx);
                if let Err(err) = res {
                    tracing::warn!(pid, "Process loopback capture exited with error: {err}");
                }
                alive_clone.store(false, Ordering::Release);
            })
            .map_err(|e| AudioError::Engine(format!("Failed to spawn capture thread: {e}")))?;

        match init_rx.recv() {
            Ok(Ok(())) => Ok((
                Self {
                    pid,
                    stop_flag,
                    alive_flag,
                    join_handle: Some(join_handle),
                },
                consumer,
            )),
            Ok(Err(e)) => {
                let _ = join_handle.join();
                Err(e)
            }
            Err(_) => {
                let _ = join_handle.join();
                Err(AudioError::Engine(format!(
                    "Capture thread for PID {pid} terminated before init"
                )))
            }
        }
    }

    #[cfg(not(windows))]
    pub fn start(pid: u32) -> AudioResult<(Self, Consumer<f32>)> {
        let (_producer, consumer) = RingBuffer::<f32>::new(CAPTURE_RING_SAMPLES);
        Ok((
            Self {
                pid,
                stop_flag: Arc::new(AtomicBool::new(false)),
                alive_flag: Arc::new(AtomicBool::new(false)),
                join_handle: None,
            },
            consumer,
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

impl Drop for ProcessLoopbackCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
fn run_capture_loop(
    pid: u32,
    mut producer: Producer<f32>,
    stop_flag: Arc<AtomicBool>,
    init_tx: &crossbeam_channel::Sender<AudioResult<()>>,
) -> AudioResult<()> {
    let client = match activate_process_loopback_client(pid) {
        Ok(c) => c,
        Err(e) => {
            let _ = init_tx.send(Err(e));
            return Ok(());
        }
    };

    let format = canonical_wave_format();
    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK;

    let init_res = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            200_000, // 20 ms buffer
            0,
            &format.Format,
            None,
        )
    };
    if let Err(e) = init_res {
        let _ = init_tx.send(Err(e.into()));
        return Ok(());
    }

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

    let capture_client: IAudioCaptureClient = match unsafe { client.GetService() } {
        Ok(c) => c,
        Err(e) => {
            unsafe {
                let _ = CloseHandle(event);
            }
            let _ = init_tx.send(Err(e.into()));
            return Ok(());
        }
    };

    if let Err(e) = unsafe { client.Start() } {
        unsafe {
            let _ = CloseHandle(event);
        }
        let _ = init_tx.send(Err(e.into()));
        return Ok(());
    }

    // Elevate capture thread priority via MMCSS.
    let mut task_index = 0u32;
    let mmcss_handle = unsafe {
        let task_name: Vec<u16> = "Pro Audio".encode_utf16().chain(std::iter::once(0)).collect();
        AvSetMmThreadCharacteristicsW(PCWSTR(task_name.as_ptr()), &mut task_index).ok()
    };

    let _ = init_tx.send(Ok(()));

    while !stop_flag.load(Ordering::Acquire) {
        let wait = unsafe { WaitForSingleObject(event, 40) };
        if wait != WAIT_OBJECT_0 {
            continue;
        }

        loop {
            let packet_len = match unsafe { capture_client.GetNextPacketSize() } {
                Ok(n) => n,
                Err(_) => break,
            };
            if packet_len == 0 {
                break;
            }

            let mut data_ptr = std::ptr::null_mut();
            let mut num_frames = 0u32;
            let mut buf_flags = 0u32;

            let hr = unsafe {
                capture_client.GetBuffer(
                    &mut data_ptr,
                    &mut num_frames,
                    &mut buf_flags,
                    None,
                    None,
                )
            };
            if hr.is_err() {
                break;
            }

            let sample_count = (num_frames as usize) * (ENGINE_CHANNELS as usize);
            let is_silent = (buf_flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0;

            if !is_silent && !data_ptr.is_null() && sample_count > 0 {
                let slice =
                    unsafe { std::slice::from_raw_parts(data_ptr as *const f32, sample_count) };
                if let Ok(chunk) = producer.write_chunk_uninit(sample_count.min(producer.slots())) {
                    let n = chunk.len();
                    chunk.fill_from_iter(slice[..n].iter().copied());
                }
            }

            let _ = unsafe { capture_client.ReleaseBuffer(num_frames) };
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

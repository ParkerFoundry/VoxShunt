use std::time::Duration;
use voxshunt_audio::{
    get_default_playback_device_id, ProcessLoopbackCapture, WasapiRenderStream,
};

fn main() {
    println!("=== VoxShunt WASAPI Loopback + Render Smoke Test ===");

    let pid = std::process::id();
    println!("1. Starting ProcessLoopbackCapture for PID {pid}...");
    let (mut cap, _cap_rx) =
        ProcessLoopbackCapture::start(pid).expect("ProcessLoopbackCapture::start failed");
    assert!(cap.is_alive(), "Capture thread should be alive");
    println!("   OK: Process loopback stream active!");

    let default_dev = get_default_playback_device_id()
        .expect("Failed to query default playback device")
        .expect("No default playback device found");
    println!("2. Starting WasapiRenderStream on default device {default_dev}...");
    let (mut render, _render_tx) =
        WasapiRenderStream::start(&default_dev).expect("WasapiRenderStream::start failed");
    assert!(render.is_alive(), "Render thread should be alive");
    println!("   OK: WASAPI render stream active!");

    std::thread::sleep(Duration::from_millis(150));
    assert!(cap.is_alive(), "Capture thread died prematurely");
    assert!(render.is_alive(), "Render thread died prematurely");

    cap.stop();
    render.stop();
    println!("3. Clean teardown verified. SUCCESS!");
}

# VoxShunt

**Lightweight, bloat-free Windows per-app audio router and parametric EQ mixer.**

VoxShunt lets you group Windows applications into named audio profiles (*Game*, *Music*, *Chat*, *Media*, or custom buses), apply independent volume and 8-band parametric EQ to each profile, and route each profile to a different physical output device (for example: *Music* → Desk Speakers, *Game* → Headphones/USB DAC)—without heavyweight vendor suites or paid multi-cable virtual drivers.

---

## Architecture

Instead of requiring a separate virtual sound card for every profile, VoxShunt uses **a single silent virtual playback sink** combined with **Windows 11 WASAPI Process Loopback**:

```mermaid
flowchart LR
    Apps["Windows Apps\n(Spotify, Games, Discord)"] -->|Per-app override\nIAudioPolicyConfigFactory| Sink["Single Silent Virtual Sink\n(VB-Cable / Virtual Audio Driver /\nSteam Streaming Speakers)"]
    Apps -.->|Per-PID tree capture\nPROCESS_LOOPBACK| RB["Lock-Free Ring Buffers\n(rtrb)"]
    RB --> Mixer["Real-Time Rust Mixer\n(Pro Audio MMCSS)"]
    Mixer --> DSP["voxshunt-dsp\n8-Band Biquad EQ + Limiter + VU"]
    DSP -->|WASAPI Render| Out1["Physical Output A\n(e.g. Speakers)"]
    DSP -->|WASAPI Render| Out2["Physical Output B\n(e.g. Headphones / DAC)"]
```

### Engineering Highlights
- **Pure-Rust Real-Time DSP (`crates/voxshunt-dsp`):** Transposed Direct Form II RBJ biquad filters (Low Shelf, Peaking, High Shelf, High-Pass, Low-Pass), lock-free atomic parameter updates via `arc-swap`, click-free exponential gain smoothing, soft-knee clipping limiter, and stereo Peak/RMS VU ballistics—fully decoupled from Windows APIs and verified with sine-wave unit tests.
- **Native Windows Audio Engine (`crates/voxshunt-audio`):** Device & active session enumeration, Windows 10/11 `IAudioPolicyConfigFactory` per-app endpoint routing, `VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK` capture, shared-mode WASAPI render streams (`AUTOCONVERTPCM`), lock-free `rtrb` ring buffers, and MMCSS (`Pro Audio`) real-time thread scheduling.
- **Crash-Safe Audio Restoration:** Every routed PID is recorded in `%APPDATA%\VoxShunt\active_routes.json`. Quitting from the window/tray, stopping the engine, clicking **Reset Audio**, or relaunching after an unexpected crash automatically restores Windows per-app routing so no app is stranded silent.
- **Minimal Desktop Footprint (`src-tauri` + `src`):** Built on **Tauri v2** (native WebView2) + React 19 + TypeScript + HTML5 Canvas interactive EQ curve, with close-to-tray background operation.

---

## Requirements

- **Windows 10 (Build 20348+)** or **Windows 11** (required for WASAPI Process Loopback)
- **One free, signed virtual audio playback device** to act as the silent parking sink. Any of the following work out of the box:
  - [VB-Audio Virtual Cable](https://vb-audio.com/Cable/) (Free)
  - [VirtualDrivers / Virtual-Audio-Driver](https://github.com/VirtualDrivers/Virtual-Audio-Driver) (MIT, SignPath-signed)
  - **Steam Streaming Speakers** (already installed if you have Steam)

---

## Development & Building from Source

### Prerequisites
- Rust (`stable-x86_64-pc-windows-msvc` — pinned locally via `rust-toolchain.toml`)
- Visual Studio C++ Build Tools (MSVC)
- Node.js 20+ & npm
- Microsoft Edge WebView2 Runtime (preinstalled on Windows 11)

### Commands

```powershell
# Install frontend dependencies
npm install

# Run pure-Rust DSP unit tests
cargo test -p voxshunt-dsp

# Run Windows audio discovery & policy routing probe
cargo run -p voxshunt-audio --example audio_probe

# Run live development app
npm run tauri dev

# Build production installer / binary
npm run tauri build
```

---

## Project Structure

```text
├── crates/
│   ├── voxshunt-dsp/     # Pure-Rust parametric EQ, soft limiter, VU meter, presets
│   └── voxshunt-audio/   # Windows WASAPI loopback, render streams, policy router, mixer
├── src-tauri/            # Tauri v2 app shell, IPC commands, config persistence, system tray
└── src/                  # React + TypeScript dark-industrial mixer & Canvas EQ UI
```

---

## License

MIT — see [LICENSE](LICENSE).

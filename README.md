<div align="center">
  <img src="docs/assets/logo.svg" alt="VoxShunt Emblem" width="84" height="84" />
  <h1>VoxShunt</h1>
  <p><strong>Lightweight Windows Per-App Audio Router &amp; Real-Time Parametric EQ Mixer</strong></p>

  <p>
    <a href="https://github.com/ParkerFoundry/VoxShunt/actions/workflows/ci.yml">
      <img src="https://github.com/ParkerFoundry/VoxShunt/actions/workflows/ci.yml/badge.svg" alt="CI Status" />
    </a>
    <img src="https://img.shields.io/badge/Rust-WASAPI%20%2B%20DSP-d89b3c?logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/Tauri%20v2-React%20%2B%20TypeScript-4e8cc2?logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-5ba87a?logo=windows&logoColor=white" alt="Windows 10/11" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-8b8f99" alt="MIT License" />
    </a>
  </p>
</div>

---

## Why VoxShunt?

Gaming peripheral suites like **SteelSeries Sonar** offer one genuinely useful workflow—grouping programs into virtual audio profiles (*Game*, *Music*, *Chat*, *Media*) with custom EQ tuning and sending each profile to a different physical output (e.g., *Music* → desk speakers, *Game* → headphones)—at the cost of hundreds of megabytes of background bloat, telemetry, and driver instability.

**VoxShunt** distills that exact workflow into a native, low-footprint desktop mixer built with a **real-time Rust audio/DSP engine** and a **Tauri v2 + React/TypeScript** interface.

---

## Key Features

- **Unlimited Audio Profiles, Single Virtual Sink:** Create as many audio buses as you want (*Game*, *Music*, *Chat*, *Media*, or custom profiles) without paying for or managing multi-cable virtual sound cards.
- **Per-App Auto-Routing:** Assign any running `.exe` (or pre-register executables before launching) to a profile. Rules persist across restarts and auto-attach when the application opens.
- **Independent Physical Output Mapping:** Route each profile to any physical playback endpoint (USB DAC, headphones, monitor speakers, controller audio) and switch outputs live with zero restart.
- **8-Band Parametric EQ & Presets:** Interactive logarithmic 20 Hz–20 kHz canvas (drag nodes for frequency/gain, scroll wheel for Q, double-click to flatten) backed by real-time RBJ biquad filters, soft-clipping guard, 6 built-in presets, and custom preset saving.
- **Real-Time Telemetry & System Tray:** Live 30 Hz stereo Peak/RMS VU meters per profile, minimize-to-tray background operation, and crash-safe Windows audio restoration on exit or recovery.

---

## System Architecture

Rather than creating one virtual audio device per profile, VoxShunt pairs **one silent virtual parking sink** with **Windows 10/11 WASAPI Process Loopback**:

```mermaid
flowchart LR
    subgraph Apps["Windows Applications"]
        A1["Spotify.exe"]
        A2["Game.exe"]
        A3["Discord.exe"]
    end

    subgraph WinAudio["Windows Audio Subsystem"]
        Policy["IAudioPolicyConfigFactory\n(Per-App Endpoint Override)"]
        Sink["Single Silent Virtual Sink\n(VB-Cable / Virtual Audio Driver /\nSteam Streaming Speakers)"]
        Loopback["WASAPI Process Loopback\n(Per-PID Tree Capture)"]
    end

    subgraph Engine["VoxShunt Real-Time Engine (Rust)"]
        RB["Lock-Free SPSC Ring Buffers\n(rtrb)"]
        Mixer["Pro Audio MMCSS Mixer Thread\n(10 ms Tick, Zero-Alloc)"]
        DSP["voxshunt-dsp\n8-Band Biquad EQ + Limiter + VU"]
    end

    subgraph Outputs["Physical WASAPI Outputs"]
        Out1["Speakers / Monitor"]
        Out2["Headphones / USB DAC"]
    end

    subgraph Shell["Tauri v2 + React/TS"]
        IPC["Typed IPC + 30 Hz Meters"]
        Tray["System Tray + Recovery Ledger"]
    end

    Apps -->|Parked silently| Policy
    Policy --> Sink
    Apps -.->|Captured independently| Loopback
    Loopback --> RB
    RB --> Mixer
    Mixer --> DSP
    DSP -->|AUTOCONVERTPCM| Out1
    DSP -->|AUTOCONVERTPCM| Out2
    Engine <--> IPC
    Shell --> Tray
```

### Engineering Highlights

| Subsystem | Implementation Details |
|---|---|
| **Pure-Rust DSP (`voxshunt-dsp`)** | Transposed Direct Form II biquads (Low Shelf, Peaking, High Shelf, HPF, LPF) with denormal flushing, analytical transfer-function evaluation, click-free 5 ms exponential gain smoothing, soft-knee `tanh` clipping guard, and stereo Peak/RMS ballistics. Completely OS-independent and verified with sine-wave unit tests. |
| **Lock-Free Audio Path** | Audio threads never contend on UI mutexes: per-process capture streams feed `rtrb` wait-free SPSC ring buffers, while EQ/volume updates swap atomically via `arc-swap` generation counters. Excess buffer drift is bounded to ~45 ms so latency stays tight across multi-hour sessions. |
| **Windows COM / WASAPI (`voxshunt-audio`)** | Uses `IAudioPolicyConfigFactory` (`Windows.Media.Internal.AudioPolicyConfig`, supporting both Win11 21H2+ and Win10 IIDs) to silently park routed apps, `VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK` to capture per-PID trees at 48 kHz float32, and shared-mode `AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM` render streams elevated via MMCSS (`Pro Audio`). |
| **Crash-Safe Watchdog & Ledger** | Active routed PIDs are persisted to `%APPDATA%\VoxShunt\active_routes.json`, and a detached zero-CPU kernel watchdog (`--watchdog <pid>`) waits on the parent process handle. Even if VoxShunt is killed via `Ctrl+C`, Task Manager, or a crash, the watchdog immediately wakes up and surgically restores every app parked on the virtual sink. |

---

## Requirements

- **OS:** Windows 10 (Build 20348+) or Windows 11
- **Virtual Parking Sink (1 free signed device):** Any of the following work out of the box and are auto-detected by VoxShunt:
  - [VB-Audio Virtual Cable](https://vb-audio.com/Cable/) *(Free, code-signed)*
  - [VirtualDrivers / Virtual-Audio-Driver](https://github.com/VirtualDrivers/Virtual-Audio-Driver) *(MIT open-source, SignPath-signed)*
  - **Steam Streaming Speakers** *(Already present if Steam is installed)*

---

## Building & Running Locally

### Prerequisites
- Rust toolchain (`stable-x86_64-pc-windows-msvc` — auto-selected via [`rust-toolchain.toml`](rust-toolchain.toml))
- Visual Studio C++ Build Tools (MSVC)
- Node.js 20+ & npm
- Microsoft Edge WebView2 Runtime *(preinstalled on Windows 11)*

### Commands

```powershell
# 1. Install frontend dependencies
npm install

# 2. Run all Rust unit tests (DSP sine-wave verification + audio utilities)
cargo test --workspace

# 3. Run strict lint & format checks
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# 4. Launch the live desktop app in dev mode
npm run tauri dev

# 5. Build a production release binary / installer
npm run tauri build
```

### Hardware Diagnostic Probes

Two standalone Rust examples are included in `voxshunt-audio` for testing Windows audio plumbing without launching the UI:

```powershell
# Lists playback endpoints, active audio apps, and verifies per-app policy roundtrip on its own PID
cargo run -p voxshunt-audio --example audio_probe

# Verifies WASAPI Process Loopback activation and shared-mode physical output rendering
cargo run -p voxshunt-audio --example engine_smoke
```

---

## Project Layout

```text
├── .github/workflows/ci.yml   # Automated Windows CI (fmt, clippy, cargo test, tsc + vite build)
├── crates/
│   ├── voxshunt-dsp/          # Pure-Rust parametric EQ, soft limiter, VU meter, presets, unit tests
│   └── voxshunt-audio/        # Windows WASAPI loopback, render streams, policy router, mixer engine
├── src-tauri/                 # Tauri v2 shell, typed IPC commands, JSON persistence, system tray
├── src/                       # React 19 + TypeScript dark-industrial mixer & HTML5 Canvas EQ UI
└── docs/assets/               # Vector emblem and documentation assets
```

---

## License

MIT — see [LICENSE](LICENSE).

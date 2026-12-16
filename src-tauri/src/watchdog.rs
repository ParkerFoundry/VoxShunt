//! Out-of-process crash/termination watchdog.
//!
//! Spawns a lightweight detached helper (`voxshunt.exe --watchdog <parent_pid>`) that
//! blocks in the OS kernel on the parent process handle with 0% CPU. If VoxShunt exits
//! uncleanly (Ctrl+C in terminal, Task Manager kill, `TerminateProcess`, or crash), the
//! watchdog immediately restores every application parked on VoxShunt's virtual sink.

use crate::config::{load_config, load_recovery_pids, save_recovery_pids};
use voxshunt_audio::{wait_for_process_exit, AudioEngine};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// `CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS` — detaches from any parent terminal so
/// Ctrl+C or closing the dev terminal does not terminate the watchdog before it restores audio.
#[cfg(windows)]
const WATCHDOG_CREATION_FLAGS: u32 = 0x0000_0200 | 0x0000_0008;

/// If invoked as `voxshunt --watchdog <parent_pid>`, runs the watchdog loop and returns `true`.
pub fn maybe_run_watchdog_mode() -> bool {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--watchdog") {
        return false;
    }

    let Some(pid_str) = args.next() else {
        return true;
    };
    let Ok(parent_pid) = pid_str.parse::<u32>() else {
        return true;
    };

    wait_for_process_exit(parent_pid);

    let orphaned = load_recovery_pids();
    if !orphaned.is_empty() {
        let cfg = load_config();
        AudioEngine::recover_orphaned_routes(&orphaned, cfg.virtual_sink_id.as_deref());
        save_recovery_pids(&[]);
    }

    true
}

/// Spawn the detached out-of-process watchdog for the current VoxShunt process.
pub fn spawn_watchdog() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let pid = std::process::id().to_string();
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["--watchdog", &pid])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    #[cfg(windows)]
    cmd.creation_flags(WATCHDOG_CREATION_FLAGS);

    if let Err(e) = cmd.spawn() {
        tracing::warn!("Failed to spawn audio recovery watchdog: {e}");
    }
}

#[cfg(windows)]
use windows::Win32::Foundation::CloseHandle;
#[cfg(windows)]
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
};

/// RAII guard for COM initialization on the current thread.
/// Tolerates `RPC_E_CHANGED_MODE` (e.g. when called on a UI/STA thread).
pub struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    #[cfg(windows)]
    pub fn init_mta() -> Self {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            Self {
                should_uninit: hr.is_ok(),
            }
        }
    }

    #[cfg(not(windows))]
    pub fn init_mta() -> Self {
        Self {
            should_uninit: false,
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.should_uninit {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

/// Block the current thread with zero CPU usage until the Windows process `pid` exits.
/// Returns immediately if `pid` has already exited or cannot be opened.
#[cfg(windows)]
pub fn wait_for_process_exit(pid: u32) {
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
pub fn wait_for_process_exit(_pid: u32) {}

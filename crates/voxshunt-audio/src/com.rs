#[cfg(windows)]
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
#[cfg(windows)]
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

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
            if hr.is_ok() {
                Self {
                    should_uninit: true,
                }
            } else if hr == RPC_E_CHANGED_MODE {
                Self {
                    should_uninit: false,
                }
            } else {
                Self {
                    should_uninit: false,
                }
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

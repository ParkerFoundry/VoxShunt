use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("Windows COM/WASAPI error: {0}")]
    Windows(String),
    #[error("Audio device not found: {0}")]
    DeviceNotFound(String),
    #[error("No virtual audio sink configured")]
    NoVirtualSink,
    #[error("Audio policy routing error: {0}")]
    Policy(String),
    #[error("Engine error: {0}")]
    Engine(String),
}

pub type AudioResult<T> = Result<T, AudioError>;

#[cfg(windows)]
impl From<windows::core::Error> for AudioError {
    fn from(err: windows::core::Error) -> Self {
        Self::Windows(format!("{} (0x{:08X})", err.message(), err.code().0 as u32))
    }
}

//! Platform boundary for Windows integration.

use voltra_core::Device;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisplayMode {
    Taskbar,
    Tray,
    FloatingWidget,
}

pub trait DeviceSource {
    fn refresh(&mut self) -> Result<Vec<Device>, PlatformError>;
}

#[derive(Debug, Eq, PartialEq)]
pub enum PlatformError {
    NotAvailable,
    AccessDenied,
    Io(String),
}

pub struct UnavailableDeviceSource;

impl DeviceSource for UnavailableDeviceSource {
    fn refresh(&mut self) -> Result<Vec<Device>, PlatformError> {
        Err(PlatformError::NotAvailable)
    }
}

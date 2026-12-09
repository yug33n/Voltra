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

#[cfg(windows)]
#[allow(unsafe_code, unsafe_op_in_unsafe_fn)]
mod windows_battery {
    use super::{Device, DeviceSource, PlatformError};
    use std::time::SystemTime;
    use voltra_core::{
        BatteryLevel, BatteryState, ConnectionState, ConnectionType, DeviceId, DeviceKind,
    };

    const AC_OFFLINE: u8 = 0;
    const AC_ONLINE: u8 = 1;
    const BATTERY_FLAG_CHARGING: u8 = 8;
    const BATTERY_FLAG_NO_BATTERY: u8 = 128;
    const BATTERY_PERCENT_UNKNOWN: u8 = 255;

    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        reserved: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }

    #[derive(Default)]
    pub struct WindowsBatterySource;

    impl DeviceSource for WindowsBatterySource {
        fn refresh(&mut self) -> Result<Vec<Device>, PlatformError> {
            let mut status = SystemPowerStatus {
                ac_line_status: 0,
                battery_flag: 0,
                battery_life_percent: BATTERY_PERCENT_UNKNOWN,
                reserved: 0,
                battery_life_time: 0,
                battery_full_life_time: 0,
            };
            // SAFETY: Windows fills the valid, writable status structure.
            if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
                return Err(PlatformError::Io("GetSystemPowerStatus failed".into()));
            }
            if status.battery_flag == BATTERY_FLAG_NO_BATTERY {
                return Ok(Vec::new());
            }

            let level = match status.battery_life_percent {
                0..=100 => BatteryLevel::Percentage(status.battery_life_percent),
                _ => BatteryLevel::Unknown,
            };
            let charging = status.battery_flag & BATTERY_FLAG_CHARGING != 0;
            let full = matches!(level, BatteryLevel::Percentage(100)) && !charging;
            let connection = if charging
                || status.ac_line_status == AC_ONLINE
                || status.ac_line_status == AC_OFFLINE
            {
                ConnectionState::Connected
            } else {
                ConnectionState::Unknown
            };

            Ok(vec![Device {
                id: DeviceId("system:battery".into()),
                name: "System Battery".into(),
                custom_name: None,
                manufacturer: None,
                model: None,
                kind: DeviceKind::Laptop,
                connection: ConnectionType::SystemBattery,
                battery: BatteryState {
                    level,
                    charging,
                    full,
                    connection,
                    last_updated: Some(SystemTime::now()),
                },
            }])
        }
    }
}

#[cfg(windows)]
pub use windows_battery::WindowsBatterySource;

//! Platform boundary for Windows integration.

use voltra_core::{Device, DeviceEvent, DeviceManager};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisplayMode {
    Taskbar,
    Tray,
    FloatingWidget,
}

pub trait DeviceSource {
    fn refresh(&mut self) -> Result<Vec<Device>, PlatformError>;
}

pub struct DeviceMonitor<S> {
    source: S,
    manager: DeviceManager,
}

impl<S: DeviceSource> DeviceMonitor<S> {
    pub fn new(source: S) -> Self {
        Self {
            source,
            manager: DeviceManager::new(),
        }
    }

    pub fn refresh(&mut self) -> Result<Vec<DeviceEvent>, PlatformError> {
        let snapshot = self.source.refresh()?;
        Ok(self.manager.replace_snapshot(snapshot))
    }

    pub fn devices(&self) -> impl Iterator<Item = &Device> {
        self.manager.devices()
    }

    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use voltra_core::{
        BatteryLevel, BatteryState, ConnectionState, ConnectionType, DeviceId, DeviceKind,
    };

    struct SequenceSource {
        snapshots: std::collections::VecDeque<Result<Vec<Device>, PlatformError>>,
    }

    impl DeviceSource for SequenceSource {
        fn refresh(&mut self) -> Result<Vec<Device>, PlatformError> {
            self.snapshots
                .pop_front()
                .unwrap_or(Err(PlatformError::NotAvailable))
        }
    }

    fn device(level: u8) -> Device {
        Device {
            id: DeviceId("system:battery".into()),
            name: "System Battery".into(),
            custom_name: None,
            manufacturer: None,
            model: None,
            kind: DeviceKind::Laptop,
            connection: ConnectionType::SystemBattery,
            battery: BatteryState {
                level: BatteryLevel::Percentage(level),
                charging: false,
                full: level == 100,
                connection: ConnectionState::Connected,
                last_updated: None,
            },
        }
    }

    #[test]
    fn monitor_reports_snapshot_changes() {
        let source = SequenceSource {
            snapshots: [Ok(vec![device(70)]), Ok(vec![device(69)]), Ok(Vec::new())].into(),
        };
        let mut monitor = DeviceMonitor::new(source);

        assert_eq!(
            monitor.refresh(),
            Ok(vec![DeviceEvent::Added(DeviceId("system:battery".into()))])
        );
        assert_eq!(
            monitor.refresh(),
            Ok(vec![DeviceEvent::Updated(DeviceId(
                "system:battery".into()
            ))])
        );
        assert_eq!(
            monitor.refresh(),
            Ok(vec![DeviceEvent::Removed(DeviceId(
                "system:battery".into()
            ))])
        );
    }

    #[test]
    fn failed_refresh_keeps_last_valid_snapshot() {
        let source = SequenceSource {
            snapshots: [Ok(vec![device(42)]), Err(PlatformError::AccessDenied)].into(),
        };
        let mut monitor = DeviceMonitor::new(source);

        assert!(monitor.refresh().is_ok());
        assert_eq!(monitor.refresh(), Err(PlatformError::AccessDenied));
        assert_eq!(monitor.devices().count(), 1);
        assert_eq!(
            monitor
                .devices()
                .next()
                .and_then(|item| item.battery.level.percentage()),
            Some(42)
        );
    }
}

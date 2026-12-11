//! Platform boundary for Windows integration.

use std::time::{Duration, Instant};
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

pub struct CompositeDeviceSource<A, B> {
    first: A,
    second: B,
}

impl<A, B> CompositeDeviceSource<A, B> {
    pub fn new(first: A, second: B) -> Self {
        Self { first, second }
    }
}

impl<A: DeviceSource, B: DeviceSource> DeviceSource for CompositeDeviceSource<A, B> {
    fn refresh(&mut self) -> Result<Vec<Device>, PlatformError> {
        let mut devices = self.first.refresh()?;
        for candidate in self.second.refresh()? {
            let duplicate = devices.iter().any(|existing| {
                existing.id == candidate.id
                    || (existing.kind == candidate.kind
                        && existing.model.is_some()
                        && existing.model == candidate.model)
            });
            if !duplicate {
                devices.push(candidate);
            }
        }
        Ok(devices)
    }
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PollingPolicy {
    pub interval: Duration,
    pub retry_initial: Duration,
    pub retry_max: Duration,
}

impl PollingPolicy {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval: interval.max(Duration::from_secs(1)),
            retry_initial: Duration::from_secs(5),
            retry_max: Duration::from_secs(60),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum PollOutcome {
    NotDue,
    Refreshed(Vec<DeviceEvent>),
    Failed(PlatformError),
}

pub struct DevicePoller<S> {
    monitor: DeviceMonitor<S>,
    policy: PollingPolicy,
    current_retry: Duration,
    next_poll: Instant,
}

impl<S: DeviceSource> DevicePoller<S> {
    pub fn new(source: S, policy: PollingPolicy, now: Instant) -> Self {
        let current_retry = policy.retry_initial.min(policy.retry_max);
        Self {
            monitor: DeviceMonitor::new(source),
            policy,
            current_retry,
            next_poll: now,
        }
    }

    pub fn poll(&mut self, now: Instant) -> PollOutcome {
        if now < self.next_poll {
            return PollOutcome::NotDue;
        }

        self.refresh_now(now)
    }

    pub fn refresh_now(&mut self, now: Instant) -> PollOutcome {
        match self.monitor.refresh() {
            Ok(events) => {
                self.current_retry = self.policy.retry_initial.min(self.policy.retry_max);
                self.next_poll = now + self.policy.interval;
                PollOutcome::Refreshed(events)
            }
            Err(error) => {
                self.next_poll = now + self.current_retry;
                self.current_retry = self
                    .current_retry
                    .saturating_mul(2)
                    .min(self.policy.retry_max);
                PollOutcome::Failed(error)
            }
        }
    }

    pub fn devices(&self) -> impl Iterator<Item = &Device> {
        self.monitor.devices()
    }

    pub fn next_poll_in(&self, now: Instant) -> Duration {
        self.next_poll.saturating_duration_since(now)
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

    #[test]
    fn composite_source_combines_snapshots() {
        let first = SequenceSource {
            snapshots: [Ok(vec![device(70)])].into(),
        };
        let mut second_device = device(30);
        second_device.id = DeviceId("bluetooth:mouse".into());
        let second = SequenceSource {
            snapshots: [Ok(vec![second_device])].into(),
        };
        let mut source = CompositeDeviceSource::new(first, second);

        assert_eq!(source.refresh().map(|devices| devices.len()), Ok(2));
    }

    #[test]
    fn composite_source_removes_physical_duplicates() {
        let mut bluetooth = device(70);
        bluetooth.id = DeviceId("bluetooth:3151:402c".into());
        bluetooth.kind = DeviceKind::Mouse;
        bluetooth.model = Some("3151:402C".into());
        let mut hid = bluetooth.clone();
        hid.id = DeviceId("hid:3151:402c".into());
        hid.connection = ConnectionType::Usb;
        let first = SequenceSource {
            snapshots: [Ok(vec![bluetooth])].into(),
        };
        let second = SequenceSource {
            snapshots: [Ok(vec![hid])].into(),
        };
        let mut source = CompositeDeviceSource::new(first, second);

        assert_eq!(source.refresh().map(|devices| devices.len()), Ok(1));
    }

    #[test]
    fn composite_source_keeps_mouse_and_headphones_together() {
        let mut mouse = device(70);
        mouse.id = DeviceId("bluetooth:mouse".into());
        mouse.kind = DeviceKind::Mouse;
        mouse.model = Some("3151:402C".into());
        let mut headphones = device(80);
        headphones.id = DeviceId("bluetooth:headphones".into());
        headphones.kind = DeviceKind::Headphones;
        headphones.model = Some("headset-model".into());
        let first = SequenceSource {
            snapshots: [Ok(vec![mouse])].into(),
        };
        let second = SequenceSource {
            snapshots: [Ok(vec![headphones])].into(),
        };
        let mut source = CompositeDeviceSource::new(first, second);

        let devices = source.refresh().expect("both devices should be retained");
        assert_eq!(devices.len(), 2);
        assert!(devices.iter().any(|item| item.kind == DeviceKind::Mouse));
        assert!(
            devices
                .iter()
                .any(|item| item.kind == DeviceKind::Headphones)
        );
    }

    #[test]
    fn poller_respects_interval_after_success() {
        let start = Instant::now();
        let source = SequenceSource {
            snapshots: [Ok(vec![device(80)]), Ok(vec![device(79)])].into(),
        };
        let policy = PollingPolicy::new(Duration::from_secs(30));
        let mut poller = DevicePoller::new(source, policy, start);

        assert!(matches!(poller.poll(start), PollOutcome::Refreshed(_)));
        assert_eq!(
            poller.poll(start + Duration::from_secs(29)),
            PollOutcome::NotDue
        );
        assert!(matches!(
            poller.poll(start + Duration::from_secs(30)),
            PollOutcome::Refreshed(_)
        ));
    }

    #[test]
    fn poller_backs_off_after_temporary_errors() {
        let start = Instant::now();
        let source = SequenceSource {
            snapshots: [
                Err(PlatformError::AccessDenied),
                Err(PlatformError::NotAvailable),
                Ok(vec![device(50)]),
            ]
            .into(),
        };
        let policy = PollingPolicy::new(Duration::from_secs(60));
        let mut poller = DevicePoller::new(source, policy, start);

        assert_eq!(
            poller.poll(start),
            PollOutcome::Failed(PlatformError::AccessDenied)
        );
        assert_eq!(poller.next_poll_in(start), Duration::from_secs(5));
        assert_eq!(
            poller.poll(start + Duration::from_secs(4)),
            PollOutcome::NotDue
        );
        assert_eq!(
            poller.poll(start + Duration::from_secs(5)),
            PollOutcome::Failed(PlatformError::NotAvailable)
        );
        assert_eq!(
            poller.next_poll_in(start + Duration::from_secs(5)),
            Duration::from_secs(10)
        );
        assert!(matches!(
            poller.poll(start + Duration::from_secs(15)),
            PollOutcome::Refreshed(_)
        ));
        assert_eq!(poller.devices().count(), 1);
    }
}

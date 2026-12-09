#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod windows_tray;

#[cfg(windows)]
use std::{
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
#[cfg(windows)]
use voltra_bluetooth::WindowsBluetoothBatterySource;
#[cfg(windows)]
use voltra_core::{ConnectionType, DeviceKind};
#[cfg(windows)]
use voltra_hid::WindowsHidBatterySource;
#[cfg(windows)]
use voltra_platform::{
    CompositeDeviceSource, DevicePoller, PollOutcome, PollingPolicy, WindowsBatterySource,
};
#[cfg(windows)]
use voltra_storage::AppSettings;

#[cfg(windows)]
type WindowsSource = CompositeDeviceSource<
    CompositeDeviceSource<WindowsBatterySource, WindowsBluetoothBatterySource>,
    WindowsHidBatterySource,
>;
#[cfg(windows)]
type WindowsPoller = DevicePoller<WindowsSource>;

#[cfg(windows)]
static POLLER: OnceLock<Mutex<WindowsPoller>> = OnceLock::new();

#[cfg(windows)]
fn main() {
    let settings = AppSettings::default();
    let interval = Duration::from_secs(u64::from(settings.poll_interval_seconds));
    let source = CompositeDeviceSource::new(
        CompositeDeviceSource::new(WindowsBatterySource, WindowsBluetoothBatterySource),
        WindowsHidBatterySource,
    );
    let policy = PollingPolicy::new(interval);
    let now = Instant::now();
    if POLLER
        .set(Mutex::new(DevicePoller::new(source, policy, now)))
        .is_err()
    {
        return;
    }

    if let Err(error) = windows_tray::run(refresh_snapshot, interval) {
        eprintln!("Voltra tray failed: {error}");
    }
}

#[cfg(windows)]
fn refresh_snapshot() -> windows_tray::AppSnapshot {
    let Some(poller) = POLLER.get() else {
        return windows_tray::AppSnapshot::new("No battery data available.", "Voltra");
    };
    let mut poller = poller.lock().unwrap_or_else(|error| error.into_inner());
    let status = match poller.refresh_now(Instant::now()) {
        PollOutcome::Failed(error) => Some(format!("Refresh failed: {error:?}")),
        PollOutcome::NotDue | PollOutcome::Refreshed(_) => None,
    };
    let mut lines: Vec<String> = poller
        .devices()
        .map(|device| {
            let level = device
                .battery
                .level
                .percentage()
                .map_or_else(|| "unknown".into(), |value| format!("{value}%"));
            format!("{}: {level}", device.display_name())
        })
        .collect();
    if lines.is_empty() {
        lines.push(status.unwrap_or_else(|| "No battery devices found.".into()));
    }
    let taskbar_devices: Vec<_> = poller
        .devices()
        .filter(|device| device.connection != ConnectionType::SystemBattery)
        .map(|device| {
            let level = device
                .battery
                .level
                .percentage()
                .map_or_else(|| "?".into(), |value| format!("{value}%"));
            (
                windows_tray::TaskbarItem {
                    kind: device.kind,
                    percentage: device.battery.level.percentage(),
                    charging: device.battery.charging,
                    full: device.battery.full,
                },
                format!("{} {level}", device_icon(device.kind)),
            )
        })
        .collect();
    let taskbar = if taskbar_devices.is_empty() {
        "Voltra".into()
    } else {
        taskbar_devices
            .iter()
            .map(|(_, label)| label.as_str())
            .collect::<Vec<_>>()
            .join("   ")
    };
    let taskbar_items = taskbar_devices.into_iter().map(|(item, _)| item).collect();
    windows_tray::AppSnapshot::with_items(lines.join("\n"), taskbar, taskbar_items)
}

#[cfg(windows)]
fn device_icon(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Headphones | DeviceKind::Earbuds => "\u{1f3a7}",
        DeviceKind::Mouse => "\u{1f5b1}",
        DeviceKind::Keyboard => "\u{2328}",
        DeviceKind::Gamepad => "\u{1f3ae}",
        DeviceKind::Speaker => "\u{1f50a}",
        DeviceKind::Laptop => "\u{1f50b}",
        DeviceKind::Smartphone => "\u{1f4f1}",
        DeviceKind::Smartwatch => "\u{231a}",
        DeviceKind::Other => "\u{1f50b}",
    }
}

#[cfg(not(windows))]
fn main() {
    println!("Voltra currently supports Windows only.");
}

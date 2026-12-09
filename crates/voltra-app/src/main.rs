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

    if let Err(error) = windows_tray::run(refresh_summary, interval) {
        eprintln!("Voltra tray failed: {error}");
    }
}

#[cfg(windows)]
fn refresh_summary() -> String {
    let Some(poller) = POLLER.get() else {
        return "No battery data available.".into();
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
    lines.join("\n")
}

#[cfg(not(windows))]
fn main() {
    println!("Voltra currently supports Windows only.");
}

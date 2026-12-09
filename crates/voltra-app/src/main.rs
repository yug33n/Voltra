use std::time::{Duration, Instant};
use voltra_platform::{DevicePoller, PollOutcome, PollingPolicy};
use voltra_storage::AppSettings;

#[cfg(not(windows))]
use voltra_platform::UnavailableDeviceSource;
#[cfg(windows)]
use voltra_platform::{CompositeDeviceSource, WindowsBatterySource};

#[cfg(windows)]
use voltra_bluetooth::WindowsBluetoothBatterySource;

#[cfg(not(windows))]
use voltra_hid::{HidProvider, UnavailableHidProvider};
#[cfg(windows)]
use voltra_hid::{HidProvider, WindowsHidBatterySource, WindowsHidProvider};

fn main() {
    let settings = AppSettings::default();
    #[cfg(windows)]
    let source = CompositeDeviceSource::new(
        CompositeDeviceSource::new(WindowsBatterySource, WindowsBluetoothBatterySource),
        WindowsHidBatterySource,
    );
    #[cfg(not(windows))]
    let source = UnavailableDeviceSource;

    let now = Instant::now();
    let policy = PollingPolicy::new(Duration::from_secs(u64::from(
        settings.poll_interval_seconds,
    )));
    let mut poller = DevicePoller::new(source, policy, now);
    match poller.poll(now) {
        PollOutcome::Refreshed(events) => println!("device events: {events:?}"),
        PollOutcome::Failed(error) => {
            eprintln!("device source is not available: {error:?}");
        }
        PollOutcome::NotDue => {}
    }

    println!("Voltra {} foundation started", env!("CARGO_PKG_VERSION"));
    println!("display mode: {}", settings.display_mode);
    println!("system devices found: {}", poller.devices().count());
    println!(
        "next battery poll in: {}s",
        poller.next_poll_in(now).as_secs()
    );
    for device in poller.devices() {
        println!(
            "  {}: {}% charging={} full={}",
            device.display_name(),
            device
                .battery
                .level
                .percentage()
                .map_or("unknown".into(), |value| value.to_string()),
            device.battery.charging,
            device.battery.full
        );
    }

    #[cfg(windows)]
    let hid_provider = WindowsHidProvider;
    #[cfg(not(windows))]
    let hid_provider = UnavailableHidProvider::default();

    match hid_provider.enumerate() {
        Ok(collections) => {
            println!("HID collections found: {}", collections.len());
            for collection in collections.iter().take(10) {
                println!(
                    "  {} interface={:?} usage={:04X}:{:04X}",
                    collection.hardware_id(),
                    collection.interface_number,
                    collection.usage_page,
                    collection.usage
                );
            }
        }
        Err(error) => eprintln!("HID enumeration unavailable: {error:?}"),
    }
}

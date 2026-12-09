use voltra_platform::DeviceSource;
use voltra_storage::AppSettings;

#[cfg(not(windows))]
use voltra_platform::UnavailableDeviceSource;
#[cfg(windows)]
use voltra_platform::WindowsBatterySource;

#[cfg(not(windows))]
use voltra_hid::{HidProvider, UnavailableHidProvider};
#[cfg(windows)]
use voltra_hid::{HidProvider, WindowsHidProvider};

fn main() {
    let settings = AppSettings::default();
    #[cfg(windows)]
    let mut source = WindowsBatterySource;
    #[cfg(not(windows))]
    let mut source = UnavailableDeviceSource;

    let devices = match source.refresh() {
        Ok(devices) => devices,
        Err(error) => {
            eprintln!("device source is not available: {error:?}");
            Vec::new()
        }
    };

    println!("Voltra {} foundation started", env!("CARGO_PKG_VERSION"));
    println!("display mode: {}", settings.display_mode);
    println!("system devices found: {}", devices.len());
    for device in &devices {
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

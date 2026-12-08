use voltra_platform::{DeviceSource, UnavailableDeviceSource};
use voltra_storage::AppSettings;

fn main() {
    let settings = AppSettings::default();
    let mut source = UnavailableDeviceSource;

    if let Err(error) = source.refresh() {
        eprintln!("device source is not available yet: {error:?}");
    }

    println!("Voltra {} foundation started", env!("CARGO_PKG_VERSION"));
    println!("display mode: {}", settings.display_mode);
}

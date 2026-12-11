use super::*;
type Emit =
    unsafe extern "C" fn(*mut c_void, *const u16, *const u16, *const u16, i32, i32, bool, bool);
unsafe extern "C" {
    fn poll_accessories(out: *mut c_void, emit: Emit) -> i32;
}

unsafe fn string(p: *const u16) -> String {
    // Bridge passes live std::wstring::c_str() pointers for this callback only.
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

unsafe extern "C" fn emit(
    out: *mut c_void,
    key: *const u16,
    name: *const u16,
    via: *const u16,
    keyboard: i32,
    percent: i32,
    charging: bool,
    full: bool,
) {
    let name = string(name);
    let key = string(key);
    let via = string(via).to_lowercase();
    let kind = if keyboard != 0 {
        DeviceKind::Keyboard
    } else {
        DeviceKind::Headphones
    };
    let connection = if via.contains("bluetooth") || key.starts_with("airpods:") {
        ConnectionType::BluetoothClassic
    } else if via.contains("cable") {
        ConnectionType::Usb
    } else {
        ConnectionType::Wireless24Ghz
    };
    let level = if (0..=100).contains(&percent) {
        BatteryLevel::Percentage(percent as u8)
    } else {
        BatteryLevel::Unknown
    };
    (*out.cast::<Vec<Device>>()).push(Device {
        id: DeviceId(format!("bh:{key}")),
        name,
        kind,
        connection,
        model: None,
        manufacturer: None,
        custom_name: None,
        battery: BatteryState {
            level,
            charging,
            full,
            connection: ConnectionState::Connected,
            last_updated: level.percentage().map(|_| SystemTime::now()),
        },
    });
}

pub(super) fn append(devices: &mut Vec<Device>) {
    let mut found = Vec::<Device>::new();
    if unsafe { poll_accessories((&raw mut found).cast(), emit) } != 0 {
        return;
    }
    for d in found {
        let matches = |x: &&mut Device| {
            x.id == d.id
                || (x.id.0.starts_with("bluetooth:")
                    && x.name.eq_ignore_ascii_case(&d.name)
                    && matches!(
                        x.kind,
                        DeviceKind::Other
                            | DeviceKind::Keyboard
                            | DeviceKind::Earbuds
                            | DeviceKind::Headphones
                    ))
        };
        if let Some(old) = devices.iter_mut().find(matches) {
            old.kind = d.kind;
            if d.battery.level != BatteryLevel::Unknown {
                old.battery = d.battery;
            }
        } else if d.battery.level != BatteryLevel::Unknown {
            devices.push(d);
        }
    }
}

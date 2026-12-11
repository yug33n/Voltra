//! Bluetooth Low Energy battery discovery for Windows.

pub fn parse_bluetooth_vid_pid(path: &str) -> Option<(u16, u16)> {
    let lower = path.to_ascii_lowercase();
    let vid_start = lower.find("vid&")? + 4;
    let vid_end = lower[vid_start..].find('_')? + vid_start;
    let vid_text = lower.get(vid_start..vid_end)?;
    let vid_text = vid_text.get(vid_text.len().checked_sub(4)?..)?;
    let pid_start = lower.find("pid&")? + 4;
    let pid_text = lower.get(pid_start..pid_start + 4)?;
    Some((
        u16::from_str_radix(vid_text, 16).ok()?,
        u16::from_str_radix(pid_text, 16).ok()?,
    ))
}

#[cfg(windows)]
#[allow(unsafe_code, unsafe_op_in_unsafe_fn)]
mod windows_backend {
    use super::parse_bluetooth_vid_pid;
    use std::{
        ffi::c_void,
        mem::{size_of, zeroed},
        ptr::{null, null_mut},
        time::SystemTime,
    };
    use voltra_core::{
        BatteryLevel, BatteryState, ConnectionState, ConnectionType, Device, DeviceId, DeviceKind,
    };
    use voltra_platform::{DeviceSource, PlatformError};

    type Bool = i32;
    type Handle = isize;
    type HResult = i32;

    const INVALID_HANDLE_VALUE: Handle = -1;
    const DIGCF_PRESENT: u32 = 0x2;
    const DIGCF_ALLCLASSES: u32 = 0x4;
    const DIGCF_DEVICEINTERFACE: u32 = 0x10;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;
    const BLUETOOTH_GATT_FLAG_NONE: u32 = 0;
    const BLUETOOTH_GATT_FLAG_FORCE_READ_FROM_DEVICE: u32 = 4;
    const BATTERY_LEVEL_UUID: u16 = 0x2a19;
    const BATTERY_SERVICE_MARKER: &str = "0000180f-0000-1000-8000-00805f9b34fb";
    const VT_BOOL: u16 = 11;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        a: u32,
        b: u16,
        c: u16,
        d: [u8; 8],
    }

    const GATT_SERVICE_INTERFACE: Guid = Guid {
        a: 0x6e3bb679,
        b: 0x4372,
        c: 0x40c8,
        d: [0x9e, 0xaa, 0x45, 0x09, 0xdf, 0x26, 0x0c, 0xd8],
    };

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct DevPropKey {
        format_id: Guid,
        property_id: u32,
    }

    const DEVPKEY_DEVICE_BATTERY_LEVEL: DevPropKey = DevPropKey {
        format_id: Guid {
            a: 0x104ea319,
            b: 0x6ee2,
            c: 0x4701,
            d: [0xbd, 0x47, 0x8d, 0xdb, 0xf4, 0x25, 0xbb, 0xe5],
        },
        property_id: 2,
    };

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct WinSystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[repr(C)]
    struct BluetoothFindRadioParams {
        size: u32,
    }

    #[repr(C)]
    struct BluetoothDeviceInfo {
        size: u32,
        address: u64,
        class_of_device: u32,
        connected: i32,
        remembered: i32,
        authenticated: i32,
        last_seen: WinSystemTime,
        last_used: WinSystemTime,
        name: [u16; 248],
    }
    const DEVPKEY_DEVICE_FRIENDLY_NAME: DevPropKey = DevPropKey {
        format_id: Guid {
            a: 0xa45c254e,
            b: 0xdf1c,
            c: 0x4efd,
            d: [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0],
        },
        property_id: 14,
    };
    const DEVPKEY_NAME: DevPropKey = DevPropKey {
        format_id: Guid {
            a: 0xb725f130,
            b: 0x47ef,
            c: 0x101a,
            d: [0xa5, 0xf1, 0x02, 0x60, 0x8c, 0x9e, 0xeb, 0xac],
        },
        property_id: 10,
    };
    const DEVPKEY_DEVICE_CONTAINER_IS_CONNECTED: DevPropKey = DevPropKey {
        format_id: Guid {
            a: 0x78c34fc8,
            b: 0x104a,
            c: 0x4aca,
            d: [0x9e, 0xa4, 0x52, 0x4d, 0x52, 0x99, 0x6e, 0x57],
        },
        property_id: 55,
    };

    // Association Endpoint property used by Windows for the live connection
    // state of BLE devices. The SetupAPI container property above is cached
    // for some BLE peripherals and therefore cannot be used on its own.
    const PKEY_DEVICES_AEP_IS_CONNECTED: DevPropKey = DevPropKey {
        format_id: Guid {
            a: 0xa35996ab,
            b: 0x11cf,
            c: 0x4935,
            d: [0x8b, 0x61, 0xa6, 0x76, 0x10, 0x81, 0xec, 0xdf],
        },
        property_id: 7,
    };

    const IPROPERTY_STORE_IID: Guid = Guid {
        a: 0x886d8eeb,
        b: 0x8cf2,
        c: 0x4446,
        d: [0x8d, 0x02, 0xcd, 0xba, 0x1d, 0xbd, 0xcf, 0x99],
    };

    #[repr(C)]
    struct InterfaceData {
        cb_size: u32,
        guid: Guid,
        flags: u32,
        reserved: usize,
    }

    #[repr(C)]
    struct DeviceInfoData {
        cb_size: u32,
        class_guid: Guid,
        device_instance: u32,
        reserved: usize,
    }

    #[repr(C)]
    struct PropVariant {
        vt: u16,
        reserved: [u16; 3],
        // The union contains DECIMAL, which makes the PROPVARIANT 24 bytes
        // on 64-bit Windows. Only the first two bytes are used for VT_BOOL.
        data: [u8; 16],
    }

    #[repr(C)]
    struct PropertyStore {
        vtable: *const PropertyStoreVtable,
    }

    #[repr(C)]
    struct PropertyStoreVtable {
        query_interface: unsafe extern "system" fn(
            this: *mut PropertyStore,
            iid: *const Guid,
            object: *mut *mut c_void,
        ) -> HResult,
        add_ref: unsafe extern "system" fn(this: *mut PropertyStore) -> u32,
        release: unsafe extern "system" fn(this: *mut PropertyStore) -> u32,
        get_count: unsafe extern "system" fn(this: *mut PropertyStore, count: *mut u32) -> HResult,
        get_at: unsafe extern "system" fn(
            this: *mut PropertyStore,
            index: u32,
            key: *mut DevPropKey,
        ) -> HResult,
        get_value: unsafe extern "system" fn(
            this: *mut PropertyStore,
            key: *const DevPropKey,
            value: *mut PropVariant,
        ) -> HResult,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union UuidValue {
        short_uuid: u16,
        long_uuid: Guid,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct LeUuid {
        is_short_uuid: u8,
        value: UuidValue,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GattCharacteristic {
        service_handle: u16,
        characteristic_uuid: LeUuid,
        attribute_handle: u16,
        value_handle: u16,
        is_broadcastable: u8,
        is_readable: u8,
        is_writable: u8,
        is_writable_without_response: u8,
        is_signed_writable: u8,
        is_notifiable: u8,
        is_indicatable: u8,
        has_extended_properties: u8,
    }

    #[link(name = "setupapi")]
    unsafe extern "system" {
        fn SetupDiGetClassDevsW(
            guid: *const Guid,
            enumerator: *const u16,
            hwnd: Handle,
            flags: u32,
        ) -> Handle;
        fn SetupDiEnumDeviceInterfaces(
            info: Handle,
            data: *const c_void,
            guid: *const Guid,
            index: u32,
            out: *mut InterfaceData,
        ) -> Bool;
        fn SetupDiEnumDeviceInfo(
            info: Handle,
            index: u32,
            device_info: *mut DeviceInfoData,
        ) -> Bool;
        fn SetupDiGetDevicePropertyW(
            info: Handle,
            device_info: *const DeviceInfoData,
            property_key: *const DevPropKey,
            property_type: *mut u32,
            property_buffer: *mut u8,
            property_buffer_size: u32,
            required_size: *mut u32,
            flags: u32,
        ) -> Bool;
        fn SetupDiGetDeviceInstanceIdW(
            info: Handle,
            device_info: *const DeviceInfoData,
            instance_id: *mut u16,
            instance_id_size: u32,
            required_size: *mut u32,
        ) -> Bool;
        fn SetupDiGetDeviceInterfaceDetailW(
            info: Handle,
            data: *const InterfaceData,
            detail: *mut c_void,
            size: u32,
            required: *mut u32,
            devinfo: *mut c_void,
        ) -> Bool;
        fn SetupDiDestroyDeviceInfoList(info: Handle) -> Bool;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            path: *const u16,
            access: u32,
            share: u32,
            security: *const c_void,
            creation: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
        fn CloseHandle(handle: Handle) -> Bool;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetPropertyStoreFromParsingName(
            path: *const u16,
            bind_context: *mut c_void,
            flags: u32,
            iid: *const Guid,
            store: *mut *mut c_void,
        ) -> HResult;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> HResult;
        fn CoUninitialize();
    }

    #[link(name = "BluetoothApis")]
    unsafe extern "system" {
        fn BluetoothFindFirstRadio(
            params: *const BluetoothFindRadioParams,
            radio: *mut Handle,
        ) -> Handle;
        fn BluetoothFindNextRadio(find: Handle, radio: *mut Handle) -> Bool;
        fn BluetoothFindRadioClose(find: Handle) -> Bool;
        fn BluetoothGetDeviceInfo(radio: Handle, device_info: *mut BluetoothDeviceInfo) -> u32;
        fn BluetoothGATTGetCharacteristics(
            device: Handle,
            service: *const c_void,
            count: u16,
            characteristics: *mut GattCharacteristic,
            actual: *mut u16,
            flags: u32,
        ) -> HResult;
        fn BluetoothGATTGetCharacteristicValue(
            device: Handle,
            characteristic: *const GattCharacteristic,
            value_size: u32,
            value: *mut c_void,
            required: *mut u16,
            flags: u32,
        ) -> HResult;
    }

    #[derive(Default)]
    pub struct WindowsBluetoothBatterySource;

    impl DeviceSource for WindowsBluetoothBatterySource {
        fn refresh(&mut self) -> Result<Vec<Device>, PlatformError> {
            // SAFETY: the function owns every native handle and validates buffer sizes.
            unsafe { enumerate_batteries() }
        }
    }

    #[cfg(all(target_arch = "x86_64", target_env = "msvc"))]
    mod accessories {
        include!("accessories.rs");
    }

    unsafe fn enumerate_batteries() -> Result<Vec<Device>, PlatformError> {
        let info = SetupDiGetClassDevsW(
            &GATT_SERVICE_INTERFACE,
            null(),
            0,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if info == INVALID_HANDLE_VALUE {
            return Err(PlatformError::Io(
                "Bluetooth service enumeration failed".into(),
            ));
        }

        let mut devices = Vec::new();
        let mut index = 0;
        loop {
            let mut item = InterfaceData {
                cb_size: size_of::<InterfaceData>() as u32,
                ..zeroed()
            };
            if SetupDiEnumDeviceInterfaces(info, null(), &GATT_SERVICE_INTERFACE, index, &mut item)
                == 0
            {
                break;
            }
            index += 1;

            let Some(path) = interface_path(info, &item) else {
                continue;
            };
            if !path.to_ascii_lowercase().contains(BATTERY_SERVICE_MARKER) {
                continue;
            }
            if let Some(device) = read_battery_device(&path) {
                devices.push(device);
            }
        }
        SetupDiDestroyDeviceInfoList(info);
        append_windows_battery_devices(&mut devices);
        #[cfg(all(target_arch = "x86_64", target_env = "msvc"))]
        accessories::append(&mut devices);
        Ok(devices)
    }

    #[cfg(all(target_arch = "x86_64", target_env = "msvc"))]
    unsafe extern "C" {
        fn apple_sample(model: u32, enable: bool) -> i32;
    }
    #[cfg(not(all(target_arch = "x86_64", target_env = "msvc")))]
    fn apple_sample(_: u32, _: bool) -> i32 {
        -1
    }

    fn buds_level(raw: i32) -> Option<u8> {
        let pair = u8::try_from(raw).ok()?;
        [pair & 15, pair >> 4]
            .into_iter()
            .filter(|v| *v <= 10)
            .min()
            .map(|v| v * 10)
    }

    #[test]
    fn earbud_levels() {
        assert_eq!(buds_level(0x9a), Some(90));
        assert_eq!(buds_level(0xf6), Some(60));
        assert_eq!(buds_level(0xff), None);
        assert_eq!(buds_level(-1), None);
    }

    unsafe fn append_windows_battery_devices(devices: &mut Vec<Device>) {
        let mut apple = std::collections::BTreeMap::new();
        let mut audio = std::collections::BTreeMap::<u64, (bool, Option<u8>)>::new();
        let mut outputs = std::collections::BTreeSet::new();
        const PARENT: DevPropKey = DevPropKey {
            format_id: Guid {
                a: 0x4340a6c5,
                b: 0x93fa,
                c: 0x4706,
                d: [0x97, 0x2c, 0x7b, 0x64, 0x80, 0x08, 0xa5, 0xa7],
            },
            property_id: 8,
        };
        let info = SetupDiGetClassDevsW(null(), null(), 0, DIGCF_PRESENT | DIGCF_ALLCLASSES);
        if info == INVALID_HANDLE_VALUE {
            return;
        }

        let mut index = 0;
        loop {
            let mut item = DeviceInfoData {
                cb_size: size_of::<DeviceInfoData>() as u32,
                class_guid: zeroed(),
                device_instance: 0,
                reserved: 0,
            };
            if SetupDiEnumDeviceInfo(info, index, &mut item) == 0 {
                break;
            }
            index += 1;

            let Some(instance_id) = read_instance_id(info, &item) else {
                continue;
            };
            if instance_id
                .to_ascii_lowercase()
                .starts_with("swd\\mmdevapi\\")
            {
                if let Some((address, true)) = read_string_property(info, &item, &PARENT)
                    .as_deref()
                    .and_then(audio_profile)
                {
                    outputs.insert(address);
                }
                continue;
            }
            let level = read_byte_property(info, &item, &DEVPKEY_DEVICE_BATTERY_LEVEL);
            if let Some((address, stereo)) = audio_profile(&instance_id) {
                if let Some((0x004c, model)) = parse_bluetooth_vid_pid(&instance_id)
                    && model & 0xff00 == 0x2000
                {
                    apple.insert(address, u32::from(model));
                }
                let entry = audio.entry(address).or_default();
                entry.0 |= !stereo;
                entry.1 = level.filter(|v| *v <= 100).or(entry.1);
                continue;
            }
            let Some(level) = level else {
                continue;
            };
            if level > 100 {
                continue;
            }
            if read_byte_property(info, &item, &DEVPKEY_DEVICE_CONTAINER_IS_CONNECTED)
                .is_some_and(|connected| connected == 0)
            {
                continue;
            }
            let name = read_string_property(info, &item, &DEVPKEY_DEVICE_FRIENDLY_NAME)
                .or_else(|| read_string_property(info, &item, &DEVPKEY_NAME))
                .unwrap_or_else(|| "Bluetooth Device".into());
            let instance_id_lower = instance_id.to_ascii_lowercase();
            // BLE SetupAPI battery properties are cached and remain present
            // after disconnect. BLE is read from its live GATT service below.
            if instance_id_lower.starts_with("bthle\\") {
                continue;
            }
            if !instance_id_lower.starts_with("bthenum\\") {
                continue;
            }
            // Classic Bluetooth records are accepted only when the Bluetooth
            // stack confirms that the remote device is currently connected.
            if is_currently_connected(&instance_id) != Some(true) {
                continue;
            }
            let identity = parse_bluetooth_vid_pid(&instance_id);
            let model = identity.map(|(vendor, product)| format!("{vendor:04X}:{product:04X}"));
            let id = bluetooth_device_id(&instance_id);
            // GATT and SetupAPI expose the same physical device through
            // different records. Address-based identity is authoritative, so
            // replace the generic GATT record with the Windows friendly-name
            // record when both are present. Only use VID/PID as a fallback
            // when no stable Bluetooth address is available.
            devices.retain(|existing| existing.id != id);
            if bluetooth_address(&instance_id).is_none()
                && devices.iter().any(|existing| {
                    existing.model.is_some() && model.is_some() && existing.model == model
                })
            {
                continue;
            }
            let device = Device {
                id: id.clone(),
                name: name.clone(),
                custom_name: None,
                manufacturer: None,
                model,
                kind: kind_from_name(&name),
                connection: ConnectionType::BluetoothClassic,
                battery: BatteryState {
                    level: BatteryLevel::Percentage(level),
                    charging: false,
                    full: level == 100,
                    connection: ConnectionState::Connected,
                    last_updated: Some(SystemTime::now()),
                },
            };
            // Prefer the Windows Bluetooth record because it usually has the
            // user's real friendly name (for example AJ159 PRO) over the
            // generic GATT label (Bluetooth Mouse).
            devices.push(device);
        }
        SetupDiDestroyDeviceInfoList(info);
        let mut enabled = false;
        for (address, (headset, mut level)) in audio {
            if !headset
                || !bluetooth_radio_connection(address)
                    .unwrap_or_else(|| outputs.contains(&address))
            {
                continue;
            }
            let parent = format!("BTHENUM\\Dev_{address:012X}");
            let id = bluetooth_device_id(&parent);
            let name =
                bluetooth_friendly_name(&parent).unwrap_or_else(|| "Bluetooth Headset".into());
            let kind = DeviceKind::Headphones;
            if let Some(&model) = apple.get(&address)
                && apple.values().filter(|m| **m == model).count() == 1
            {
                enabled = true;
                let raw = apple_sample(model, true);
                #[cfg(test)]
                eprintln!("Apple model {model:04x}, scan result {raw:#x}");
                level = level.or_else(|| buds_level(raw));
            }
            if let Some(existing) = devices.iter_mut().find(|d| d.id == id) {
                if existing.battery.level == BatteryLevel::Unknown
                    && let Some(v) = level
                {
                    existing.battery.level = BatteryLevel::Percentage(v);
                    existing.battery.last_updated = Some(SystemTime::now());
                    existing.battery.full = v == 100;
                }
                existing.kind = kind;
                existing.name = name;
                continue;
            }
            devices.push(Device {
                id,
                name,
                kind,
                custom_name: None,
                manufacturer: None,
                model: None,
                connection: ConnectionType::BluetoothClassic,
                battery: BatteryState {
                    level: level.map_or(BatteryLevel::Unknown, BatteryLevel::Percentage),
                    connection: ConnectionState::Connected,
                    full: level == Some(100),
                    last_updated: level.map(|_| SystemTime::now()),
                    charging: false,
                },
            });
        }
        if !enabled {
            apple_sample(0, false);
        }
    }

    fn audio_profile(instance: &str) -> Option<(u64, bool)> {
        let path = instance.to_ascii_lowercase();
        let profile = path.strip_prefix("bthenum\\{")?.split_once('-')?.0;
        if !matches!(profile, "0000110b" | "0000111e" | "00001108") {
            return None;
        }
        let addr = path.rsplit_once('&')?.1.split('_').next()?;
        if addr.len() != 12 {
            return None;
        }
        Some((u64::from_str_radix(addr, 16).ok()?, profile == "0000110b"))
    }

    #[test]
    #[ignore]
    fn headset_battery_live() {
        for _ in 0..15 {
            let mut list = Vec::new();
            unsafe { append_windows_battery_devices(&mut list) };
            #[cfg(all(target_arch = "x86_64", target_env = "msvc"))]
            accessories::append(&mut list);
            eprintln!(
                "headset count: {}",
                list.iter()
                    .filter(|d| d.kind == DeviceKind::Headphones)
                    .count()
            );
            for d in list.iter().filter(|d| d.kind == DeviceKind::Headphones) {
                eprintln!("{} {:?}", d.name, d.battery.level);
                if d.battery.level.percentage().is_some() {
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        panic!("No headset battery sample");
    }

    #[test]
    #[ignore]
    fn connected_headsets() {
        let mut devices = Vec::new();
        unsafe { append_windows_battery_devices(&mut devices) };
        assert!(devices.iter().any(|d| d.kind == DeviceKind::Headphones));
    }

    #[test]
    fn audio_profiles_share_one_remote_address() {
        for (service, stereo) in [("110b", true), ("111e", false)] {
            let path = format!(
                r"BTHENUM\{{0000{service}-0000-1000-8000-00805f9b34fb}}\7&abcd&0&AABBCCDDEEFF_C00000000"
            );
            assert_eq!(audio_profile(&path), Some((0xaabbccddeeff, stereo)));
        }
        assert_eq!(audio_profile(r"BTHENUM\Dev_AABBCCDDEEFF"), None);
    }

    unsafe fn read_byte_property(
        info: Handle,
        item: &DeviceInfoData,
        key: &DevPropKey,
    ) -> Option<u8> {
        let mut value = [0u8; 4];
        let mut property_type = 0;
        let mut required = 0;
        (SetupDiGetDevicePropertyW(
            info,
            item,
            key,
            &mut property_type,
            value.as_mut_ptr(),
            value.len() as u32,
            &mut required,
            0,
        ) != 0)
            .then(|| match (property_type, required) {
                (3 | 17, 1) => Some(value[0]),
                (7, 4) => u8::try_from(u32::from_le_bytes(value)).ok(),
                _ => None,
            })
            .flatten()
    }

    unsafe fn read_string_property(
        info: Handle,
        item: &DeviceInfoData,
        key: &DevPropKey,
    ) -> Option<String> {
        let mut buffer = [0u16; 256];
        let mut property_type = 0;
        let mut required = 0;
        if SetupDiGetDevicePropertyW(
            info,
            item,
            key,
            &mut property_type,
            buffer.as_mut_ptr().cast(),
            size_of::<[u16; 256]>() as u32,
            &mut required,
            0,
        ) == 0
        {
            return None;
        }
        let length = buffer.iter().position(|value| *value == 0)?;
        Some(String::from_utf16_lossy(&buffer[..length]))
    }

    unsafe fn read_instance_id(info: Handle, item: &DeviceInfoData) -> Option<String> {
        let mut buffer = [0u16; 512];
        let mut required = 0;
        if SetupDiGetDeviceInstanceIdW(
            info,
            item,
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            &mut required,
        ) == 0
        {
            return None;
        }
        let length = buffer.iter().position(|value| *value == 0)?;
        Some(String::from_utf16_lossy(&buffer[..length]))
    }

    fn kind_from_name(name: &str) -> DeviceKind {
        let name = name.to_ascii_lowercase();
        if name.contains("earbud") || name.contains("buds") || name.contains("airpods") {
            DeviceKind::Earbuds
        } else if name.contains("head") || name.contains("headset") || name.contains("phones") {
            DeviceKind::Headphones
        } else if name.contains("mouse")
            || name.contains("aj159")
            || name.contains("aj179")
            || name.contains("attack shark")
        {
            DeviceKind::Mouse
        } else if name.contains("keyboard") || name.contains("keys") {
            DeviceKind::Keyboard
        } else if name.contains("controller") || name.contains("gamepad") {
            DeviceKind::Gamepad
        } else if name.contains("speaker") || name.contains("sound") {
            DeviceKind::Speaker
        } else {
            DeviceKind::Other
        }
    }

    fn bluetooth_device_id(instance_id: &str) -> DeviceId {
        if let Some(address) = bluetooth_address(instance_id) {
            DeviceId(format!("bluetooth:{address:012x}"))
        } else {
            DeviceId(format!("windows:{}", stable_path_suffix(instance_id)))
        }
    }

    unsafe fn interface_path(info: Handle, item: &InterfaceData) -> Option<String> {
        let mut required = 0;
        SetupDiGetDeviceInterfaceDetailW(info, item, null_mut(), 0, &mut required, null_mut());
        if required == 0 {
            return None;
        }
        let mut buffer = vec![0u8; required as usize];
        *(buffer.as_mut_ptr() as *mut u32) = if size_of::<usize>() == 8 { 8 } else { 6 };
        if SetupDiGetDeviceInterfaceDetailW(
            info,
            item,
            buffer.as_mut_ptr().cast(),
            required,
            null_mut(),
            null_mut(),
        ) == 0
        {
            return None;
        }
        let path_ptr = buffer.as_ptr().add(4) as *const u16;
        let mut len = 0;
        while *path_ptr.add(len) != 0 {
            len += 1;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(
            path_ptr, len,
        )))
    }

    unsafe fn read_battery_device(path: &str) -> Option<Device> {
        let identity = parse_bluetooth_vid_pid(path);
        // An explicit disconnected state wins. If Windows cannot expose the
        // AEP flag for this interface, the GATT read below is still the live
        // check: a disconnected service handle does not return a battery
        // characteristic value. This keeps a connected AJ159 visible on
        // Windows builds where the property store is unavailable.
        let connection_state = is_currently_connected(path);
        if connection_state == Some(false) {
            return None;
        }
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut handle = CreateFileW(
            wide.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            0,
        );
        if handle == INVALID_HANDLE_VALUE {
            handle = CreateFileW(
                wide.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                0,
            );
        }
        if handle == INVALID_HANDLE_VALUE {
            handle = CreateFileW(
                wide.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                0,
            );
        }
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }

        let level = read_battery_level(handle);
        CloseHandle(handle);
        let level = level?;
        let friendly_name = bluetooth_friendly_name(path);
        let (name, kind) = match identity {
            Some((0x3151, 0x402c)) => ("AJ159 PRO".into(), DeviceKind::Mouse),
            _ if friendly_name.is_some() => {
                let name = friendly_name.unwrap_or_default();
                let kind = kind_from_name(&name);
                (name, kind)
            }
            Some((vendor, product)) => (
                format!("Bluetooth Device {vendor:04X}:{product:04X}"),
                DeviceKind::Other,
            ),
            None => ("Bluetooth Device".into(), DeviceKind::Other),
        };
        let device_id = bluetooth_device_id(path);

        Some(Device {
            id: device_id,
            name,
            custom_name: None,
            manufacturer: None,
            model: identity.map(|(vendor, product)| format!("{vendor:04X}:{product:04X}")),
            kind,
            connection: ConnectionType::BluetoothLe,
            battery: BatteryState {
                level: BatteryLevel::Percentage(level),
                charging: false,
                full: level == 100,
                connection: ConnectionState::Connected,
                last_updated: Some(SystemTime::now()),
            },
        })
    }

    unsafe fn bluetooth_friendly_name(path: &str) -> Option<String> {
        let address = bluetooth_address(path)?;
        let needle = format!("dev_{address:012x}");
        let info = SetupDiGetClassDevsW(null(), null(), 0, DIGCF_PRESENT | DIGCF_ALLCLASSES);
        if info == INVALID_HANDLE_VALUE {
            return None;
        }

        let mut fallback = None;
        let mut preferred = None;
        let mut index = 0;
        loop {
            let mut item = DeviceInfoData {
                cb_size: size_of::<DeviceInfoData>() as u32,
                class_guid: zeroed(),
                device_instance: 0,
                reserved: 0,
            };
            if SetupDiEnumDeviceInfo(info, index, &mut item) == 0 {
                break;
            }
            index += 1;
            let Some(instance_id) = read_instance_id(info, &item) else {
                continue;
            };
            if !instance_id.to_ascii_lowercase().contains(&needle) {
                continue;
            }
            let Some(name) = read_string_property(info, &item, &DEVPKEY_DEVICE_FRIENDLY_NAME)
                .or_else(|| read_string_property(info, &item, &DEVPKEY_NAME))
            else {
                continue;
            };
            let lower_name = name.to_ascii_lowercase();
            if lower_name.contains("service") || lower_name == "bluetooth device" {
                fallback.get_or_insert(name);
                continue;
            }
            if instance_id.to_ascii_lowercase().starts_with("bthle\\")
                || instance_id.to_ascii_lowercase().starts_with("bthenum\\")
            {
                preferred = Some(name);
                break;
            }
            fallback = Some(name);
        }
        SetupDiDestroyDeviceInfoList(info);
        preferred.or(fallback)
    }

    pub(super) fn is_currently_connected(instance_id: &str) -> Option<bool> {
        // BLE devices are Association Endpoints. Ask Windows for the live
        // AEP value first; the older SetupAPI/radio APIs either expose a
        // cached value or only support classic Bluetooth.
        if let Some(connected) = unsafe { aep_connection_property(instance_id) } {
            return Some(connected);
        }
        if let Some(connected) = setupapi_container_connection(instance_id) {
            return Some(connected);
        }
        let address = bluetooth_address(instance_id)?;
        unsafe { bluetooth_radio_connection(address) }
    }

    unsafe fn aep_connection_property(path: &str) -> Option<bool> {
        // The tray process does not otherwise need COM. Initialize an
        // apartment for the short property-store query and balance it even
        // when the thread was already initialized in the same mode.
        if CoInitializeEx(null_mut(), 0) < 0 {
            return None;
        }
        let result = aep_connection_property_inner(path);
        CoUninitialize();
        result
    }

    unsafe fn aep_connection_property_inner(path: &str) -> Option<bool> {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut raw_store = null_mut();
        if SHGetPropertyStoreFromParsingName(
            wide.as_ptr(),
            null_mut(),
            0,
            &IPROPERTY_STORE_IID,
            &mut raw_store,
        ) < 0
            || raw_store.is_null()
        {
            return None;
        }

        let store = raw_store.cast::<PropertyStore>();
        let mut value = PropVariant {
            vt: 0,
            reserved: [0; 3],
            data: [0; 16],
        };
        let result =
            ((*(*store).vtable).get_value)(store, &PKEY_DEVICES_AEP_IS_CONNECTED, &mut value);
        let connected = if result >= 0 && value.vt == VT_BOOL {
            Some(i16::from_ne_bytes([value.data[0], value.data[1]]) != 0)
        } else {
            None
        };
        ((*(*store).vtable).release)(store);
        connected
    }

    unsafe fn bluetooth_radio_connection(address: u64) -> Option<bool> {
        let params = BluetoothFindRadioParams {
            size: size_of::<BluetoothFindRadioParams>() as u32,
        };
        let mut radio = 0;
        let find = BluetoothFindFirstRadio(&params, &mut radio);
        if find == 0 {
            return None;
        }

        let mut result = None;
        loop {
            let mut info = BluetoothDeviceInfo {
                size: size_of::<BluetoothDeviceInfo>() as u32,
                address,
                class_of_device: 0,
                connected: 0,
                remembered: 0,
                authenticated: 0,
                last_seen: WinSystemTime::default(),
                last_used: WinSystemTime::default(),
                name: [0; 248],
            };
            if BluetoothGetDeviceInfo(radio, &mut info) == 0 {
                result = Some(info.connected != 0);
                CloseHandle(radio);
                radio = 0;
                break;
            }
            CloseHandle(radio);
            radio = 0;
            if BluetoothFindNextRadio(find, &mut radio) == 0 {
                break;
            }
        }
        if radio != 0 {
            CloseHandle(radio);
        }
        BluetoothFindRadioClose(find);
        result
    }

    pub fn is_bluetooth_device_connected(path: &str) -> Option<bool> {
        is_currently_connected(path)
    }

    fn setupapi_container_connection(instance_id: &str) -> Option<bool> {
        let address = bluetooth_address(instance_id)?;
        let address = format!("dev_{address:012x}");
        let info =
            unsafe { SetupDiGetClassDevsW(null(), null(), 0, DIGCF_PRESENT | DIGCF_ALLCLASSES) };
        if info == INVALID_HANDLE_VALUE {
            return None;
        }

        let mut index = 0;
        let mut result = None;
        loop {
            let mut item = DeviceInfoData {
                cb_size: size_of::<DeviceInfoData>() as u32,
                class_guid: unsafe { zeroed() },
                device_instance: 0,
                reserved: 0,
            };
            if unsafe { SetupDiEnumDeviceInfo(info, index, &mut item) } == 0 {
                break;
            }
            index += 1;
            let Some(candidate) = (unsafe { read_instance_id(info, &item) }) else {
                continue;
            };
            if !candidate.to_ascii_lowercase().contains(&address) {
                continue;
            }
            result = unsafe {
                read_byte_property(info, &item, &DEVPKEY_DEVICE_CONTAINER_IS_CONNECTED)
                    .map(|value| value != 0)
            };
            if result.is_some() {
                break;
            }
        }
        unsafe { SetupDiDestroyDeviceInfoList(info) };
        result
    }

    pub(super) fn bluetooth_address(value: &str) -> Option<u64> {
        let lower = value.to_ascii_lowercase();
        let marker = lower
            .find("dev_")
            .map(|index| index + 4)
            .or_else(|| lower.find("bluetoothdevice_").map(|index| index + 16))?;
        let tail = &lower[marker..];
        let mut offset = 0;
        while offset < tail.len() {
            let Some(character) = tail[offset..].chars().next() else {
                break;
            };
            if !character.is_ascii_hexdigit() {
                offset += character.len_utf8();
                continue;
            }
            let end = tail[offset..]
                .char_indices()
                .find_map(|(relative, value)| {
                    (!value.is_ascii_hexdigit()).then_some(offset + relative)
                })
                .unwrap_or(tail.len());
            if end - offset >= 12 {
                return u64::from_str_radix(&tail[offset..offset + 12], 16).ok();
            }
            offset = end;
        }
        None
    }

    unsafe fn read_battery_level(handle: Handle) -> Option<u8> {
        let mut count = 0;
        BluetoothGATTGetCharacteristics(
            handle,
            null(),
            0,
            null_mut(),
            &mut count,
            BLUETOOTH_GATT_FLAG_NONE,
        );
        if count == 0 {
            return None;
        }
        let mut characteristics: Vec<GattCharacteristic> = Vec::with_capacity(count as usize);
        let mut actual = count;
        if BluetoothGATTGetCharacteristics(
            handle,
            null(),
            count,
            characteristics.as_mut_ptr(),
            &mut actual,
            BLUETOOTH_GATT_FLAG_NONE,
        ) != 0
            || actual > count
        {
            return None;
        }
        characteristics.set_len(actual as usize);
        let characteristic = characteristics.iter().find(|characteristic| {
            characteristic.characteristic_uuid.is_short_uuid != 0
                && characteristic.characteristic_uuid.value.short_uuid == BATTERY_LEVEL_UUID
        })?;

        let mut required = 0;
        BluetoothGATTGetCharacteristicValue(
            handle,
            characteristic,
            0,
            null_mut(),
            &mut required,
            BLUETOOTH_GATT_FLAG_FORCE_READ_FROM_DEVICE,
        );
        if required < 5 {
            return None;
        }
        let mut buffer = vec![0u8; required as usize];
        if BluetoothGATTGetCharacteristicValue(
            handle,
            characteristic,
            u32::from(required),
            buffer.as_mut_ptr().cast(),
            null_mut(),
            BLUETOOTH_GATT_FLAG_FORCE_READ_FROM_DEVICE,
        ) != 0
        {
            return None;
        }
        let data_size = u32::from_ne_bytes(buffer.get(0..4)?.try_into().ok()?);
        if data_size == 0 {
            return None;
        }
        buffer.get(4).copied().filter(|level| *level <= 100)
    }

    fn stable_path_suffix(path: &str) -> String {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in path.bytes() {
            hash ^= u64::from(byte.to_ascii_lowercase());
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{hash:016x}")
    }
}

#[cfg(windows)]
pub use windows_backend::{WindowsBluetoothBatterySource, is_bluetooth_device_connected};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bluetooth_hid_identity() {
        let path = "BTHLEDevice\\{service}_Dev_VID&023151_PID&402c_REV&0300";
        assert_eq!(parse_bluetooth_vid_pid(path), Some((0x3151, 0x402c)));
    }

    #[test]
    fn rejects_path_without_complete_identity() {
        assert_eq!(parse_bluetooth_vid_pid("BTHLEDevice\\VID&023151"), None);
    }

    #[cfg(windows)]
    #[test]
    fn parses_bluetooth_address_from_instance_id() {
        assert_eq!(
            windows_backend::bluetooth_address("BTHLE\\Dev_f4ee253fb08f\\7&2b2e0f6e"),
            Some(0xf4ee253fb08f)
        );
    }

    #[cfg(windows)]
    #[test]
    fn parses_bluetooth_address_from_gatt_path() {
        assert_eq!(
            windows_backend::bluetooth_address(
                r#"BTHLEDevice#{service}_Dev_VID&023151_PID&402c_REV&0300_f4ee253fb08f"#
            ),
            Some(0xf4ee253fb08f)
        );
    }
}

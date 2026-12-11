//! HID discovery and descriptor normalization.

mod drivers;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HidCollection {
    pub path: String,
    /// SetupAPI parent instance. Bluetooth HID interface paths often omit
    /// the address, while the parent `BTHLE`/`BTHENUM` instance still carries
    /// it and exposes the live connection state.
    pub instance_id: Option<String>,
    pub vendor_id: u16,
    pub product_id: u16,
    pub interface_number: Option<u8>,
    pub usage_page: u16,
    pub usage: u16,
    pub input_report_length: u16,
    pub output_report_length: u16,
    pub feature_report_length: u16,
}

impl HidCollection {
    pub fn is_vendor_defined(&self) -> bool {
        self.usage_page >= 0xff00
    }
    pub fn hardware_id(&self) -> String {
        format!("{:04X}:{:04X}", self.vendor_id, self.product_id)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HidError {
    UnsupportedPlatform,
    EnumerationFailed(String),
}

pub trait HidProvider {
    fn enumerate(&self) -> Result<Vec<HidCollection>, HidError>;
}

#[derive(Default)]
pub struct UnavailableHidProvider;
impl HidProvider for UnavailableHidProvider {
    fn enumerate(&self) -> Result<Vec<HidCollection>, HidError> {
        Err(HidError::UnsupportedPlatform)
    }
}

pub fn parse_vid_pid(path: &str) -> Option<(u16, u16)> {
    fn field(path: &str, usb_name: &str, bluetooth_name: &str) -> Option<u16> {
        let lower = path.to_ascii_lowercase();
        if let Some(index) = lower.find(usb_name) {
            let start = index + usb_name.len();
            return u16::from_str_radix(lower.get(start..start + 4)?, 16).ok();
        }

        let start = lower.find(bluetooth_name)? + bluetooth_name.len();
        let end = lower[start..]
            .find(['_', '#'])
            .map(|offset| start + offset)
            .unwrap_or(lower.len());
        let value = lower.get(start..end)?;
        u16::from_str_radix(value.get(value.len().checked_sub(4)?..)?, 16).ok()
    }
    Some((field(path, "vid_", "vid&")?, field(path, "pid_", "pid&")?))
}

pub fn parse_interface_number(path: &str) -> Option<u8> {
    let lower = path.to_ascii_lowercase();
    let start = lower.find("&mi_")? + 4;
    u8::from_str_radix(lower.get(start..start + 2)?, 16).ok()
}

/// Extracts the stable Bluetooth address embedded in Windows HID paths.
///
/// Windows exposes the same Bluetooth peripheral through HID and GATT
/// interfaces. Using the address here lets the platform layer merge those
/// records into one physical device instead of showing two battery cards.
pub fn parse_bluetooth_address(path: &str) -> Option<u64> {
    let lower = path.to_ascii_lowercase();
    let start = lower
        .find("dev_")
        .map(|index| index + 4)
        .or_else(|| lower.find("bluetoothdevice_").map(|index| index + 16))?;
    let tail = &lower[start..];
    let mut offset = 0;
    while offset < tail.len() {
        let character = tail[offset..].chars().next()?;
        if !character.is_ascii_hexdigit() {
            offset += character.len_utf8();
            continue;
        }
        let end = tail[offset..]
            .char_indices()
            .find_map(|(relative, value)| (!value.is_ascii_hexdigit()).then_some(offset + relative))
            .unwrap_or(tail.len());
        if end - offset >= 12 {
            return u64::from_str_radix(&tail[offset..offset + 12], 16).ok();
        }
        offset = end;
    }
    None
}

#[cfg(windows)]
#[allow(unsafe_code, unsafe_op_in_unsafe_fn)]
mod windows_backend {
    use super::{
        HidCollection, HidError, HidProvider, drivers, parse_bluetooth_address,
        parse_interface_number, parse_vid_pid,
    };
    use std::{
        collections::BTreeSet,
        ffi::c_void,
        mem::{size_of, zeroed},
        ptr::{null, null_mut},
        thread,
        time::{Duration, SystemTime},
    };
    use voltra_bluetooth::is_bluetooth_device_connected;
    use voltra_core::{
        BatteryLevel, BatteryState, ConnectionState, ConnectionType, Device, DeviceId, DeviceKind,
    };
    use voltra_platform::{DeviceSource, PlatformError};

    type Bool = i32;
    type Handle = isize;
    const INVALID_HANDLE_VALUE: Handle = -1;
    const DIGCF_PRESENT: u32 = 0x2;
    const DIGCF_DEVICEINTERFACE: u32 = 0x10;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const OPEN_EXISTING: u32 = 3;
    const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
    const HID_REPORT_TYPE_FEATURE: i32 = 2;
    const BATTERY_USAGE_PAGE: u16 = 0x85;
    const REMAINING_CAPACITY_USAGE: u16 = 0x66;
    const FULL_CHARGE_CAPACITY_USAGE: u16 = 0x67;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        a: u32,
        b: u16,
        c: u16,
        d: [u8; 8],
    }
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
    struct Attributes {
        size: u32,
        vendor: u16,
        product: u16,
        version: u16,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Caps {
        usage: u16,
        usage_page: u16,
        input_len: u16,
        output_len: u16,
        feature_len: u16,
        reserved: [u16; 17],
        link_nodes: u16,
        input_buttons: u16,
        input_values: u16,
        input_indices: u16,
        output_buttons: u16,
        output_values: u16,
        output_indices: u16,
        feature_buttons: u16,
        feature_values: u16,
        feature_indices: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union ValueCapsUsage {
        range: [u16; 8],
        not_range: [u16; 8],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ValueCaps {
        usage_page: u16,
        report_id: u8,
        is_alias: u8,
        bit_field: u16,
        link_collection: u16,
        link_usage: u16,
        link_usage_page: u16,
        is_range: u8,
        is_string_range: u8,
        is_designator_range: u8,
        is_absolute: u8,
        has_null: u8,
        reserved: u8,
        bit_size: u16,
        report_count: u16,
        reserved2: [u16; 5],
        units_exp: u32,
        units: u32,
        logical_min: i32,
        logical_max: i32,
        physical_min: i32,
        physical_max: i32,
        usage: ValueCapsUsage,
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
        fn SetupDiGetDeviceInterfaceDetailW(
            info: Handle,
            data: *const InterfaceData,
            detail: *mut c_void,
            size: u32,
            required: *mut u32,
            devinfo: *mut DeviceInfoData,
        ) -> Bool;
        fn SetupDiGetDeviceInstanceIdW(
            info: Handle,
            device_info: *const DeviceInfoData,
            instance_id: *mut u16,
            instance_id_size: u32,
            required_size: *mut u32,
        ) -> Bool;
        fn SetupDiDestroyDeviceInfoList(info: Handle) -> Bool;
    }
    #[link(name = "hid")]
    unsafe extern "system" {
        fn HidD_GetHidGuid(guid: *mut Guid);
        fn HidD_GetAttributes(handle: Handle, attributes: *mut Attributes) -> Bool;
        fn HidD_GetPreparsedData(handle: Handle, data: *mut *mut c_void) -> Bool;
        fn HidD_FreePreparsedData(data: *mut c_void) -> Bool;
        fn HidD_GetFeature(handle: Handle, report: *mut c_void, report_len: u32) -> Bool;
        fn HidD_SetFeature(handle: Handle, report: *const c_void, report_len: u32) -> Bool;
        fn HidP_GetCaps(data: *mut c_void, caps: *mut Caps) -> i32;
        fn HidP_GetSpecificValueCaps(
            report_type: i32,
            usage_page: u16,
            link_collection: u16,
            usage: u16,
            value_caps: *mut ValueCaps,
            value_caps_len: *mut u16,
            preparsed: *mut c_void,
        ) -> i32;
        fn HidP_GetUsageValue(
            report_type: i32,
            usage_page: u16,
            link_collection: u16,
            usage: u16,
            value: *mut u32,
            preparsed: *mut c_void,
            report: *mut u8,
            report_len: u32,
        ) -> i32;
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

    #[derive(Default)]
    pub struct WindowsHidProvider;
    impl HidProvider for WindowsHidProvider {
        fn enumerate(&self) -> Result<Vec<HidCollection>, HidError> {
            // SAFETY: all handles and SetupAPI lists are released in this function.
            unsafe { enumerate_windows() }
        }
    }

    #[derive(Default)]
    pub struct WindowsHidBatterySource;

    impl DeviceSource for WindowsHidBatterySource {
        fn refresh(&mut self) -> Result<Vec<Device>, PlatformError> {
            let collections = unsafe { enumerate_windows() }
                .map_err(|error| PlatformError::Io(format!("{error:?}")))?;
            let mut devices = Vec::new();
            let mut claimed = BTreeSet::new();

            for collection in &collections {
                if !is_live_collection(collection) {
                    continue;
                }
                let identity = (collection.vendor_id, collection.product_id);
                if claimed.contains(&identity) {
                    continue;
                }
                if let Some(found) = unsafe { read_vendor_devices(collection) } {
                    claimed.insert(identity);
                    devices.extend(found);
                }
            }

            for collection in &collections {
                if !is_live_collection(collection) {
                    continue;
                }
                if claimed.contains(&(collection.vendor_id, collection.product_id)) {
                    continue;
                }
                if let Some(device) = unsafe { read_battery_device(collection) } {
                    devices.push(device);
                }
            }

            Ok(devices)
        }
    }

    fn is_live_collection(collection: &HidCollection) -> bool {
        let lower = collection.path.to_ascii_lowercase();
        // HID interface paths do not always contain the Bluetooth address.
        // The SetupAPI parent instance is authoritative when available.
        let instance = collection.instance_id.as_deref();
        let instance_lower = instance.unwrap_or_default().to_ascii_lowercase();
        let bluetooth_path = lower.contains("bthle")
            || lower.contains("bthenum")
            || lower.contains("bluetoothdevice")
            || instance_lower.starts_with("bthle\\")
            || instance_lower.starts_with("bthenum\\")
            || instance_lower.contains("bluetooth");
        if bluetooth_path
            || parse_bluetooth_address(&collection.path).is_some()
            || parse_bluetooth_address(instance.unwrap_or_default()).is_some()
        {
            let state_path = instance.unwrap_or(&collection.path);
            return is_bluetooth_device_connected(state_path) == Some(true);
        }
        true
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

    unsafe fn enumerate_windows() -> Result<Vec<HidCollection>, HidError> {
        let mut guid = zeroed();
        HidD_GetHidGuid(&mut guid);
        let info = SetupDiGetClassDevsW(&guid, null(), 0, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if info == INVALID_HANDLE_VALUE {
            return Err(HidError::EnumerationFailed(
                "SetupAPI enumeration failed".into(),
            ));
        }
        let mut result = Vec::new();
        let mut index = 0;
        loop {
            let mut item = InterfaceData {
                cb_size: size_of::<InterfaceData>() as u32,
                ..zeroed()
            };
            if SetupDiEnumDeviceInterfaces(info, null(), &guid, index, &mut item) == 0 {
                break;
            }
            index += 1;
            let mut required = 0;
            SetupDiGetDeviceInterfaceDetailW(info, &item, null_mut(), 0, &mut required, null_mut());
            if required == 0 {
                continue;
            }
            let mut buffer = vec![0u8; required as usize];
            let detail = buffer.as_mut_ptr() as *mut c_void;
            let mut device_info = DeviceInfoData {
                cb_size: size_of::<DeviceInfoData>() as u32,
                class_guid: zeroed(),
                device_instance: 0,
                reserved: 0,
            };
            // SetupAPI expects the structure size used by the native ABI.
            *(buffer.as_mut_ptr() as *mut u32) = if size_of::<usize>() == 8 { 8 } else { 6 };
            if SetupDiGetDeviceInterfaceDetailW(
                info,
                &item,
                detail,
                required,
                null_mut(),
                &mut device_info,
            ) == 0
            {
                continue;
            }
            let path_ptr = buffer.as_ptr().add(4) as *const u16;
            let mut len = 0;
            while *path_ptr.add(len) != 0 {
                len += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
            let instance_id = read_instance_id(info, &device_info);
            let interface_number = parse_interface_number(&path);
            let parsed_identity = parse_vid_pid(&path);
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let handle = CreateFileW(
                wide.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                0,
            );
            if handle == INVALID_HANDLE_VALUE {
                // Some HID interfaces deny user-mode report access. Keep the
                // discoverable identity and leave report sizes unknown instead
                // of dropping the device from the inventory.
                if let Some((vendor_id, product_id)) = parsed_identity {
                    result.push(HidCollection {
                        path,
                        instance_id,
                        vendor_id,
                        product_id,
                        interface_number,
                        usage_page: 0,
                        usage: 0,
                        input_report_length: 0,
                        output_report_length: 0,
                        feature_report_length: 0,
                    });
                }
                continue;
            }
            let mut attrs = Attributes {
                size: size_of::<Attributes>() as u32,
                ..zeroed()
            };
            let mut caps = Caps::default();
            let mut preparsed = null_mut();
            let attrs_ok = HidD_GetAttributes(handle, &mut attrs) != 0;
            let caps_ok = HidD_GetPreparsedData(handle, &mut preparsed) != 0
                && HidP_GetCaps(preparsed, &mut caps) == HIDP_STATUS_SUCCESS;
            if !preparsed.is_null() {
                HidD_FreePreparsedData(preparsed);
            }
            CloseHandle(handle);
            if !attrs_ok || !caps_ok {
                continue;
            }
            let (vendor_id, product_id) =
                parse_vid_pid(&path).unwrap_or((attrs.vendor, attrs.product));
            result.push(HidCollection {
                path,
                instance_id,
                vendor_id,
                product_id,
                interface_number,
                usage_page: caps.usage_page,
                usage: caps.usage,
                input_report_length: caps.input_len,
                output_report_length: caps.output_len,
                feature_report_length: caps.feature_len,
            });
        }
        SetupDiDestroyDeviceInfoList(info);
        Ok(result)
    }

    unsafe fn read_vendor_devices(collection: &HidCollection) -> Option<Vec<Device>> {
        match drivers::protocol_for(collection)? {
            drivers::HidProtocol::Rongyuan => read_rongyuan_receiver(collection),
            drivers::HidProtocol::AjazzAjSeries => {
                read_ajazz_mouse(collection).map(|device| vec![device])
            }
        }
    }

    unsafe fn read_ajazz_mouse(collection: &HidCollection) -> Option<Device> {
        if collection.vendor_id != 0x3151
            || collection.usage_page != 0xffff
            || collection.usage != 0x0002
            || collection.feature_report_length < 65
        {
            return None;
        }

        let wide: Vec<u16> = collection
            .path
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let handle = CreateFileW(
            wide.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            0,
        );
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }

        let report_len = usize::from(collection.feature_report_length);
        let mut request = vec![0u8; report_len];
        request[1] = 0xf7;
        if HidD_SetFeature(handle, request.as_ptr().cast(), report_len as u32) == 0 {
            CloseHandle(handle);
            return None;
        }
        thread::sleep(Duration::from_millis(30));

        let mut response = vec![0u8; report_len];
        response[0] = 0x05;
        let read_ok = HidD_GetFeature(handle, response.as_mut_ptr().cast(), report_len as u32) != 0;
        CloseHandle(handle);
        if !read_ok {
            return None;
        }
        let percentage = drivers::parse_ajazz_report(&response)?;
        let name = if collection.product_id == 0x402d {
            "Attack Shark R3"
        } else {
            "AJAZZ Wireless Mouse"
        };
        let bluetooth_address = collection
            .instance_id
            .as_deref()
            .and_then(parse_bluetooth_address)
            .or_else(|| parse_bluetooth_address(&collection.path));
        let (id, connection) = bluetooth_address
            .map(|address| {
                (
                    DeviceId(format!("bluetooth:{address:012x}")),
                    ConnectionType::BluetoothLe,
                )
            })
            .unwrap_or_else(|| {
                (
                    DeviceId(format!(
                        "ajazz:{:04x}:{:04x}",
                        collection.vendor_id, collection.product_id
                    )),
                    ConnectionType::Wireless24Ghz,
                )
            });

        Some(Device {
            id,
            name: name.into(),
            custom_name: None,
            manufacturer: Some("AJAZZ".into()),
            model: Some(format!(
                "{:04X}:{:04X}",
                collection.vendor_id, collection.product_id
            )),
            kind: DeviceKind::Mouse,
            connection,
            battery: BatteryState {
                level: BatteryLevel::Percentage(percentage),
                charging: false,
                full: percentage == 100,
                connection: ConnectionState::Connected,
                last_updated: Some(SystemTime::now()),
            },
        })
    }

    unsafe fn read_rongyuan_receiver(collection: &HidCollection) -> Option<Vec<Device>> {
        let wide: Vec<u16> = collection
            .path
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let handle = CreateFileW(
            wide.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            0,
        );
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }

        let report_len = usize::from(collection.feature_report_length);
        let mut status = None;
        for attempt in 0..3 {
            if attempt > 0 {
                thread::sleep(Duration::from_millis(100));
            }
            let mut request = vec![0u8; report_len];
            request[1] = 0xf7;
            if HidD_SetFeature(handle, request.as_ptr().cast(), report_len as u32) == 0 {
                break;
            }
            thread::sleep(Duration::from_millis(20));
            let mut response = vec![0u8; report_len];
            if HidD_GetFeature(handle, response.as_mut_ptr().cast(), report_len as u32) != 0 {
                status = drivers::parse_rongyuan_report(&response);
                if status.is_some() {
                    break;
                }
            }
        }
        CloseHandle(handle);

        let status = status?;
        let mut devices = Vec::new();
        if let Some(percentage) = status.keyboard_percentage {
            devices.push(rongyuan_device(
                collection,
                DeviceKind::Keyboard,
                percentage,
            ));
        }
        if let Some(percentage) = status.mouse_percentage {
            devices.push(rongyuan_device(collection, DeviceKind::Mouse, percentage));
        }
        (!devices.is_empty()).then_some(devices)
    }

    fn rongyuan_device(collection: &HidCollection, kind: DeviceKind, percentage: u8) -> Device {
        let suffix = if kind == DeviceKind::Keyboard {
            "keyboard"
        } else {
            "mouse"
        };
        let name = match (collection.vendor_id, collection.product_id, kind) {
            (0x3151, 0x402d, DeviceKind::Mouse) => "Attack Shark R3",
            (0x3151, 0x5038, DeviceKind::Keyboard) => "MonsGeek Keyboard",
            (_, _, DeviceKind::Keyboard) => "Wireless Keyboard",
            _ => "Wireless Mouse",
        };
        Device {
            id: DeviceId(format!(
                "rongyuan:{:04x}:{:04x}:{suffix}",
                collection.vendor_id, collection.product_id
            )),
            name: name.into(),
            custom_name: None,
            manufacturer: None,
            model: Some(format!(
                "{:04X}:{:04X}",
                collection.vendor_id, collection.product_id
            )),
            kind,
            connection: ConnectionType::Wireless24Ghz,
            battery: BatteryState {
                level: BatteryLevel::Percentage(percentage),
                charging: false,
                full: percentage == 100,
                connection: ConnectionState::Connected,
                last_updated: Some(SystemTime::now()),
            },
        }
    }

    unsafe fn read_battery_device(collection: &HidCollection) -> Option<Device> {
        if collection.feature_report_length == 0 {
            return None;
        }
        let wide: Vec<u16> = collection
            .path
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let handle = CreateFileW(
            wide.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            0,
        );
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }

        let mut preparsed = null_mut();
        if HidD_GetPreparsedData(handle, &mut preparsed) == 0 {
            CloseHandle(handle);
            return None;
        }
        let percentage = read_battery_percentage(
            handle,
            preparsed,
            u32::from(collection.feature_report_length),
        );
        HidD_FreePreparsedData(preparsed);
        CloseHandle(handle);
        let percentage = percentage?;
        let interface = collection
            .interface_number
            .map(|value| format!(":{value:02x}"))
            .unwrap_or_default();

        let bluetooth_address = collection
            .instance_id
            .as_deref()
            .and_then(parse_bluetooth_address)
            .or_else(|| parse_bluetooth_address(&collection.path));
        let (id, connection) = bluetooth_address
            .map(|address| {
                (
                    DeviceId(format!("bluetooth:{address:012x}")),
                    ConnectionType::BluetoothLe,
                )
            })
            .unwrap_or_else(|| {
                (
                    DeviceId(format!(
                        "hid:{:04x}:{:04x}{interface}",
                        collection.vendor_id, collection.product_id
                    )),
                    ConnectionType::Usb,
                )
            });

        let kind = if (collection.vendor_id, collection.product_id) == (0x3151, 0x402c) {
            DeviceKind::Mouse
        } else {
            DeviceKind::Other
        };
        Some(Device {
            id,
            name: format!("HID Device {}", collection.hardware_id()),
            custom_name: None,
            manufacturer: None,
            model: Some(collection.hardware_id()),
            kind,
            connection,
            battery: BatteryState {
                level: BatteryLevel::Percentage(percentage),
                charging: false,
                full: percentage == 100,
                connection: ConnectionState::Connected,
                last_updated: Some(SystemTime::now()),
            },
        })
    }

    unsafe fn read_battery_percentage(
        handle: Handle,
        preparsed: *mut c_void,
        report_len: u32,
    ) -> Option<u8> {
        let (remaining, remaining_caps) =
            read_feature_usage(handle, preparsed, report_len, REMAINING_CAPACITY_USAGE)?;
        if remaining_caps.logical_min == 0 && remaining_caps.logical_max == 100 && remaining <= 100
        {
            return Some(remaining as u8);
        }

        let (full, _) =
            read_feature_usage(handle, preparsed, report_len, FULL_CHARGE_CAPACITY_USAGE)?;
        if full == 0 || remaining > full {
            return None;
        }
        u8::try_from((u64::from(remaining) * 100) / u64::from(full)).ok()
    }

    unsafe fn read_feature_usage(
        handle: Handle,
        preparsed: *mut c_void,
        report_len: u32,
        usage: u16,
    ) -> Option<(u32, ValueCaps)> {
        let mut caps: ValueCaps = zeroed();
        let mut caps_len = 1;
        if HidP_GetSpecificValueCaps(
            HID_REPORT_TYPE_FEATURE,
            BATTERY_USAGE_PAGE,
            0,
            usage,
            &mut caps,
            &mut caps_len,
            preparsed,
        ) != HIDP_STATUS_SUCCESS
            || caps_len == 0
            || caps.report_count != 1
        {
            return None;
        }

        let mut report = vec![0u8; report_len as usize];
        *report.first_mut()? = caps.report_id;
        if HidD_GetFeature(handle, report.as_mut_ptr().cast(), report_len) == 0 {
            return None;
        }
        let mut value = 0;
        if HidP_GetUsageValue(
            HID_REPORT_TYPE_FEATURE,
            BATTERY_USAGE_PAGE,
            caps.link_collection,
            usage,
            &mut value,
            preparsed,
            report.as_mut_ptr(),
            report_len,
        ) != HIDP_STATUS_SUCCESS
        {
            return None;
        }
        Some((value, caps))
    }
}

#[cfg(windows)]
pub use windows_backend::{WindowsHidBatterySource, WindowsHidProvider};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_windows_hid_identity() {
        let p = r#"\\?\hid#vid_046d&pid_c548&mi_01#7&1234&0&0000#{guid}"#;
        assert_eq!(parse_vid_pid(p), Some((0x046d, 0xc548)));
        assert_eq!(parse_interface_number(p), Some(1));
    }

    #[test]
    fn parses_bluetooth_hid_identity() {
        let p = r#"\\?\hid#{service}_dev_vid&023151_pid&402c_rev&0300&col06#{guid}"#;
        assert_eq!(parse_vid_pid(p), Some((0x3151, 0x402c)));
    }

    #[test]
    fn parses_bluetooth_address_from_hid_path() {
        let p = r#"\\?\hid#{service}_dev_f4ee253fb08f&col06#{guid}"#;
        assert_eq!(parse_bluetooth_address(p), Some(0xf4ee253fb08f));
    }

    #[test]
    fn parses_bluetooth_address_from_gatt_hid_path() {
        let p = r#"\\?\BTHLEDevice#{service}_Dev_VID&023151_PID&402c_REV&0300_f4ee253fb08f#{guid}"#;
        assert_eq!(parse_bluetooth_address(p), Some(0xf4ee253fb08f));
    }
    #[test]
    fn rejects_incomplete_identity() {
        assert_eq!(parse_vid_pid("hid#vid_1234"), None);
        assert_eq!(parse_interface_number("hid#vid_1234&mi_"), None);
    }

    #[test]
    fn vendor_defined_usage_is_detected() {
        let c = HidCollection {
            path: "test".into(),
            instance_id: None,
            vendor_id: 1,
            product_id: 2,
            interface_number: None,
            usage_page: 0xff00,
            usage: 1,
            input_report_length: 64,
            output_report_length: 64,
            feature_report_length: 0,
        };
        assert!(c.is_vendor_defined());
        assert_eq!(c.hardware_id(), "0001:0002");
    }
}

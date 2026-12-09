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
    const DIGCF_DEVICEINTERFACE: u32 = 0x10;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;
    const BLUETOOTH_GATT_FLAG_NONE: u32 = 0;
    const BATTERY_LEVEL_UUID: u16 = 0x2a19;
    const BATTERY_SERVICE_MARKER: &str = "0000180f-0000-1000-8000-00805f9b34fb";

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
    struct InterfaceData {
        cb_size: u32,
        guid: Guid,
        flags: u32,
        reserved: usize,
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

    #[link(name = "BluetoothApis")]
    unsafe extern "system" {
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
        Ok(devices)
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
        let identity = parse_bluetooth_vid_pid(path);
        let (name, kind) = match identity {
            Some((0x3151, 0x402c)) => ("Bluetooth Mouse 3151:402C".into(), DeviceKind::Mouse),
            Some((vendor, product)) => (
                format!("Bluetooth Device {vendor:04X}:{product:04X}"),
                DeviceKind::Other,
            ),
            None => ("Bluetooth Device".into(), DeviceKind::Other),
        };
        let id_suffix = identity
            .map(|(vendor, product)| format!("{vendor:04x}:{product:04x}"))
            .unwrap_or_else(|| stable_path_suffix(path));

        Some(Device {
            id: DeviceId(format!("bluetooth:{id_suffix}")),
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
            BLUETOOTH_GATT_FLAG_NONE,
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
            BLUETOOTH_GATT_FLAG_NONE,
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
pub use windows_backend::WindowsBluetoothBatterySource;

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
}

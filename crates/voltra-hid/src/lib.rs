//! HID discovery and descriptor normalization.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HidCollection {
    pub path: String,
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
    fn field(path: &str, name: &str) -> Option<u16> {
        let start = path.to_ascii_lowercase().find(name)? + name.len();
        u16::from_str_radix(path.get(start..start + 4)?, 16).ok()
    }
    Some((field(path, "vid_")?, field(path, "pid_")?))
}

pub fn parse_interface_number(path: &str) -> Option<u8> {
    let lower = path.to_ascii_lowercase();
    let start = lower.find("&mi_")? + 4;
    u8::from_str_radix(lower.get(start..start + 2)?, 16).ok()
}

#[cfg(windows)]
#[allow(unsafe_code, unsafe_op_in_unsafe_fn)]
mod windows_backend {
    use super::{HidCollection, HidError, HidProvider, parse_interface_number, parse_vid_pid};
    use std::{
        ffi::c_void,
        mem::{size_of, zeroed},
        ptr::{null, null_mut},
    };

    type Bool = i32;
    type Handle = isize;
    const INVALID_HANDLE_VALUE: Handle = -1;
    const DIGCF_PRESENT: u32 = 0x2;
    const DIGCF_DEVICEINTERFACE: u32 = 0x10;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;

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
    #[link(name = "hid")]
    unsafe extern "system" {
        fn HidD_GetHidGuid(guid: *mut Guid);
        fn HidD_GetAttributes(handle: Handle, attributes: *mut Attributes) -> Bool;
        fn HidD_GetPreparsedData(handle: Handle, data: *mut *mut c_void) -> Bool;
        fn HidD_FreePreparsedData(data: *mut c_void) -> Bool;
        fn HidP_GetCaps(data: *mut c_void, caps: *mut Caps) -> i32;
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
            // SetupAPI expects the structure size used by the native ABI.
            *(buffer.as_mut_ptr() as *mut u32) = if size_of::<usize>() == 8 { 8 } else { 6 };
            if SetupDiGetDeviceInterfaceDetailW(
                info,
                &item,
                detail,
                required,
                null_mut(),
                null_mut(),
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
            let interface_number = parse_interface_number(&path);
            let parsed_identity = parse_vid_pid(&path);
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let mut handle = CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                0,
            );
            if handle == INVALID_HANDLE_VALUE {
                handle = CreateFileW(
                    wide.as_ptr(),
                    GENERIC_READ,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    0,
                );
            }
            if handle == INVALID_HANDLE_VALUE {
                // Some HID interfaces deny user-mode report access. Keep the
                // discoverable identity and leave report sizes unknown instead
                // of dropping the device from the inventory.
                if let Some((vendor_id, product_id)) = parsed_identity {
                    result.push(HidCollection {
                        path,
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
}

#[cfg(windows)]
pub use windows_backend::WindowsHidProvider;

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
    fn rejects_incomplete_identity() {
        assert_eq!(parse_vid_pid("hid#vid_1234"), None);
        assert_eq!(parse_interface_number("hid#vid_1234&mi_"), None);
    }
    #[test]
    fn vendor_defined_usage_is_detected() {
        let c = HidCollection {
            path: "test".into(),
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

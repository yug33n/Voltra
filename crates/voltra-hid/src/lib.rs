//! HID discovery contracts and descriptor normalization.
//!
//! This crate deliberately does not send reports. Vendor-specific reads belong to
//! individual drivers and must be added only with a matching protocol test.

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

/// Placeholder used by the application until the Windows SetupAPI backend is enabled.
/// It fails closed and never substitutes mock devices.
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
        let value = path.get(start..start + 4)?;
        u16::from_str_radix(value, 16).ok()
    }

    Some((field(path, "vid_")?, field(path, "pid_")?))
}

pub fn parse_interface_number(path: &str) -> Option<u8> {
    let lower = path.to_ascii_lowercase();
    let start = lower.find("&mi_")? + 4;
    u8::from_str_radix(lower.get(start..start + 2)?, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_hid_identity() {
        let path = r#"\\?\hid#vid_046d&pid_c548&mi_01#7&1234&0&0000#{guid}"#;
        assert_eq!(parse_vid_pid(path), Some((0x046d, 0xc548)));
        assert_eq!(parse_interface_number(path), Some(1));
    }

    #[test]
    fn rejects_incomplete_identity() {
        assert_eq!(parse_vid_pid("hid#vid_1234"), None);
        assert_eq!(parse_interface_number("hid#vid_1234&mi_"), None);
    }

    #[test]
    fn vendor_defined_usage_is_detected() {
        let collection = HidCollection {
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
        assert!(collection.is_vendor_defined());
        assert_eq!(collection.hardware_id(), "0001:0002");
    }
}

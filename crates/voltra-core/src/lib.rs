//! Domain types shared by the Voltra components.

use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceKind {
    Headphones,
    Earbuds,
    Mouse,
    Keyboard,
    Gamepad,
    Speaker,
    Laptop,
    Smartphone,
    Smartwatch,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionType {
    BluetoothClassic,
    BluetoothLe,
    Usb,
    Wireless24Ghz,
    SystemBattery,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionState {
    Connected,
    Sleeping,
    Disconnected,
    Unavailable,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BatteryLevel {
    Percentage(u8),
    Unknown,
}

impl BatteryLevel {
    pub fn percentage(self) -> Option<u8> {
        match self {
            Self::Percentage(value) => Some(value),
            Self::Unknown => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatteryState {
    pub level: BatteryLevel,
    pub charging: bool,
    pub full: bool,
    pub connection: ConnectionState,
    pub last_updated: Option<SystemTime>,
}

impl Default for BatteryState {
    fn default() -> Self {
        Self {
            level: BatteryLevel::Unknown,
            charging: false,
            full: false,
            connection: ConnectionState::Unknown,
            last_updated: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceId(pub String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Device {
    pub id: DeviceId,
    pub name: String,
    pub custom_name: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub kind: DeviceKind,
    pub connection: ConnectionType,
    pub battery: BatteryState,
}

impl Device {
    pub fn display_name(&self) -> &str {
        self.custom_name.as_deref().unwrap_or(&self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_level_is_not_zero() {
        assert_eq!(BatteryLevel::Unknown.percentage(), None);
    }

    #[test]
    fn custom_name_has_priority() {
        let device = Device {
            id: DeviceId("test:1".into()),
            name: "Original".into(),
            custom_name: Some("My device".into()),
            manufacturer: None,
            model: None,
            kind: DeviceKind::Mouse,
            connection: ConnectionType::Usb,
            battery: BatteryState::default(),
        };
        assert_eq!(device.display_name(), "My device");
    }
}

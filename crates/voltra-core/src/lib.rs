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

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeviceEvent {
    Added(DeviceId),
    Updated(DeviceId),
    Removed(DeviceId),
}

#[derive(Default)]
pub struct DeviceManager {
    devices: std::collections::BTreeMap<DeviceId, Device>,
}

impl DeviceManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn devices(&self) -> impl Iterator<Item = &Device> {
        self.devices.values()
    }

    pub fn get(&self, id: &DeviceId) -> Option<&Device> {
        self.devices.get(id)
    }

    pub fn replace_snapshot(
        &mut self,
        snapshot: impl IntoIterator<Item = Device>,
    ) -> Vec<DeviceEvent> {
        let next: std::collections::BTreeMap<_, _> = snapshot
            .into_iter()
            .map(|device| (device.id.clone(), device))
            .collect();
        let mut events = Vec::new();

        for id in self.devices.keys() {
            if !next.contains_key(id) {
                events.push(DeviceEvent::Removed(id.clone()));
            }
        }
        for (id, device) in &next {
            match self.devices.get(id) {
                None => events.push(DeviceEvent::Added(id.clone())),
                Some(previous) if previous != device => {
                    events.push(DeviceEvent::Updated(id.clone()))
                }
                Some(_) => {}
            }
        }

        self.devices = next;
        events
    }

    pub fn clear(&mut self) -> Vec<DeviceEvent> {
        let events = self
            .devices
            .keys()
            .cloned()
            .map(DeviceEvent::Removed)
            .collect();
        self.devices.clear();
        events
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

    fn test_device(id: &str, level: BatteryLevel) -> Device {
        Device {
            id: DeviceId(id.into()),
            name: id.into(),
            custom_name: None,
            manufacturer: None,
            model: None,
            kind: DeviceKind::Mouse,
            connection: ConnectionType::Usb,
            battery: BatteryState {
                level,
                connection: ConnectionState::Connected,
                ..BatteryState::default()
            },
        }
    }

    #[test]
    fn snapshot_reports_add_update_and_remove() {
        let mut manager = DeviceManager::new();
        assert_eq!(
            manager.replace_snapshot([test_device("mouse", BatteryLevel::Percentage(50))]),
            vec![DeviceEvent::Added(DeviceId("mouse".into()))]
        );
        assert_eq!(
            manager.replace_snapshot([test_device("mouse", BatteryLevel::Percentage(49))]),
            vec![DeviceEvent::Updated(DeviceId("mouse".into()))]
        );
        assert_eq!(
            manager.replace_snapshot(std::iter::empty()),
            vec![DeviceEvent::Removed(DeviceId("mouse".into()))]
        );
        assert_eq!(manager.devices().count(), 0);
    }
}

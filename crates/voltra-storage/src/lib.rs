//! Local configuration boundary.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppSettings {
    pub schema_version: u32,
    pub start_with_windows: bool,
    pub display_mode: String,
    pub poll_interval_seconds: u32,
    pub record_history: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            start_with_windows: false,
            display_mode: "taskbar".into(),
            poll_interval_seconds: 60,
            record_history: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_safe_and_lazy() {
        let settings = AppSettings::default();
        assert_eq!(settings.schema_version, 1);
        assert!(!settings.record_history);
        assert!(!settings.start_with_windows);
    }
}

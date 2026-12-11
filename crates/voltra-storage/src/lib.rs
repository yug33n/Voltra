//! Local configuration boundary.

use std::{fs, io, path::PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppSettings {
    pub schema_version: u32,
    pub start_with_windows: bool,
    pub display_mode: String,
    pub poll_interval_seconds: u32,
    pub record_history: bool,
    pub show_taskbar_widget: bool,
    pub charging_highlight: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 2,
            start_with_windows: false,
            display_mode: "taskbar".into(),
            poll_interval_seconds: 30,
            record_history: false,
            show_taskbar_widget: true,
            charging_highlight: true,
        }
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let path = settings_path();
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut settings = Self::default();
        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "schema_version" => {
                    settings.schema_version = parse_u32(value, settings.schema_version)
                }
                "start_with_windows" => {
                    settings.start_with_windows = parse_bool(value, settings.start_with_windows)
                }
                "display_mode" => settings.display_mode = value.trim().to_owned(),
                "poll_interval_seconds" => {
                    settings.poll_interval_seconds =
                        parse_u32(value, settings.poll_interval_seconds).clamp(5, 3600)
                }
                "record_history" => {
                    settings.record_history = parse_bool(value, settings.record_history)
                }
                "show_taskbar_widget" => {
                    settings.show_taskbar_widget = parse_bool(value, settings.show_taskbar_widget)
                }
                "charging_highlight" => {
                    settings.charging_highlight = parse_bool(value, settings.charging_highlight)
                }
                _ => {}
            }
        }
        if settings.schema_version < 2 {
            settings.schema_version = 2;
            if settings.poll_interval_seconds == 60 {
                settings.poll_interval_seconds = 30;
            }
        }
        settings
    }

    pub fn save(&self) -> io::Result<()> {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let contents = format!(
            "schema_version={}\nstart_with_windows={}\ndisplay_mode={}\npoll_interval_seconds={}\nrecord_history={}\nshow_taskbar_widget={}\ncharging_highlight={}\n",
            self.schema_version,
            self.start_with_windows,
            self.display_mode,
            self.poll_interval_seconds,
            self.record_history,
            self.show_taskbar_widget,
            self.charging_highlight,
        );
        fs::write(path, contents)
    }
}

fn parse_bool(value: &str, fallback: bool) -> bool {
    match value.trim() {
        "true" | "1" | "yes" => true,
        "false" | "0" | "no" => false,
        _ => fallback,
    }
}

fn parse_u32(value: &str, fallback: u32) -> u32 {
    value.trim().parse().unwrap_or(fallback)
}

fn settings_path() -> PathBuf {
    let root = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    root.join("Voltra").join("settings.conf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_safe_and_lazy() {
        let settings = AppSettings::default();
        assert_eq!(settings.schema_version, 2);
        assert_eq!(settings.poll_interval_seconds, 30);
        assert!(!settings.record_history);
        assert!(!settings.start_with_windows);
        assert!(settings.show_taskbar_widget);
        assert!(settings.charging_highlight);
    }
}

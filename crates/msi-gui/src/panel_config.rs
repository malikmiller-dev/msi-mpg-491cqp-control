//! Local scheduling preferences; this configuration cannot enable automation.

use msi_core::panel_schedule::{Schedule, parse_time};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulePreferences {
    pub protected_start: String,
    pub protected_end: String,
    pub scheduled_time: String,
    pub minimum_window_minutes: String,
}

impl Default for SchedulePreferences {
    fn default() -> Self {
        Self {
            protected_start: "06:00".into(),
            protected_end: "22:00".into(),
            scheduled_time: "22:15".into(),
            minimum_window_minutes: "30".into(),
        }
    }
}

impl SchedulePreferences {
    pub fn policy(&self) -> Result<Schedule, String> {
        Schedule::new(
            parse_time(&self.protected_start)?,
            parse_time(&self.protected_end)?,
            parse_time(&self.scheduled_time)?,
            self.minimum_window_minutes
                .parse::<u16>()
                .map_err(|_| "Enter a whole number of minutes for the minimum window")?,
        )
    }

    fn path() -> Result<PathBuf, String> {
        directories::ProjectDirs::from("com", "msi-monitor-control", "msi-gui")
            .map(|dirs| dirs.config_dir().join("panel-schedule.json"))
            .ok_or_else(|| "Could not determine the configuration directory".into())
    }

    pub fn load() -> Result<Self, String> {
        Self::load_from(&Self::path()?)
    }

    fn load_from(path: &Path) -> Result<Self, String> {
        let contents = match std::fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("Could not read saved preferences: {e}")),
        };
        let preferences: Self = serde_json::from_str(&contents)
            .map_err(|e| format!("Invalid saved preferences: {e}"))?;
        preferences.policy()?;
        Ok(preferences)
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::path()?)
    }

    fn save_to(&self, path: &Path) -> Result<(), String> {
        self.policy()?;
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Could not encode preferences: {e}"))?;
        let parent = path.parent().ok_or("Missing configuration directory")?;
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create the configuration directory: {e}"))?;
        // Write beside the destination so a failed write does not truncate the last save.
        let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        let result = std::fs::write(&temp, json).and_then(|()| std::fs::rename(&temp, path));
        if result.is_err() {
            let _ = std::fs::remove_file(temp);
        }
        result.map_err(|e| format!("Could not save schedule preferences: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_reload_and_reject_invalid_preferences() {
        let dir = std::env::temp_dir().join(format!(
            "msi-panel-schedule-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("panel-schedule.json");
        let defaults = SchedulePreferences::default();
        assert_eq!(SchedulePreferences::load_from(&path).unwrap(), defaults);
        defaults.save_to(&path).unwrap();

        let saved = SchedulePreferences {
            scheduled_time: "23:00".into(),
            ..defaults
        };
        saved.save_to(&path).unwrap();
        assert_eq!(SchedulePreferences::load_from(&path).unwrap(), saved);

        let invalid = SchedulePreferences {
            scheduled_time: "12:00".into(),
            ..saved.clone()
        };
        assert!(invalid.save_to(&path).is_err());
        assert_eq!(SchedulePreferences::load_from(&path).unwrap(), saved);

        std::fs::write(&path, "not json").unwrap();
        assert!(SchedulePreferences::load_from(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

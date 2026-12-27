//! Pure daily Panel Protect policy shared by the CLI and GUI.
//! This module never opens a monitor or sends a command.

const DAY: u16 = 24 * 60;

pub fn parse_time(s: &str) -> std::result::Result<u16, String> {
    let (h, m) = s.split_once(':').ok_or("Use HH:MM")?;
    if h.len() != 2 || m.len() != 2 || !s.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return Err("Use HH:MM".into());
    }
    let h: u16 = h.parse().map_err(|_| "Invalid hour")?;
    let m: u16 = m.parse().map_err(|_| "Invalid minute")?;
    if h >= 24 || m >= 60 {
        return Err("Time must be between 00:00 and 23:59".into());
    }
    Ok(h * 60 + m)
}

pub fn format_time(t: u16) -> String {
    format!("{:02}:{:02}", t / 60, t % 60)
}

// Forward wall-clock distance between two times, including midnight.
fn forward(from: u16, to: u16) -> u16 {
    (to + DAY - from) % DAY
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    InvalidTime,
    ProtectedHours,
    BeforeScheduledTime,
    InsufficientTime,
    MaintenanceNotDue,
    UserActive,
    AlreadyAttempted,
    Eligible,
}

impl Decision {
    /// Stable machine-readable preview result.
    pub fn label(&self) -> &'static str {
        match self {
            Self::InvalidTime => "invalid_time",
            Self::ProtectedHours => "protected_hours",
            Self::BeforeScheduledTime => "before_scheduled_time",
            Self::InsufficientTime => "insufficient_time",
            Self::MaintenanceNotDue => "maintenance_not_due",
            Self::UserActive => "user_active",
            Self::AlreadyAttempted => "already_attempted",
            Self::Eligible => "eligible",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schedule {
    protected_start: u16,
    protected_end: u16,
    scheduled_time: u16,
    minimum_window_minutes: u16,
}

impl Schedule {
    /// Build a validated daily policy using minutes since local midnight.
    pub fn new(
        protected_start: u16,
        protected_end: u16,
        scheduled_time: u16,
        minimum_window_minutes: u16,
    ) -> Result<Self, String> {
        Self {
            protected_start,
            protected_end,
            scheduled_time,
            minimum_window_minutes,
        }
        .validate()
    }

    fn validate(self) -> std::result::Result<Self, String> {
        if [self.protected_start, self.protected_end, self.scheduled_time]
            .into_iter()
            .any(|time| time >= DAY)
        {
            return Err("Time must be between 00:00 and 23:59".into());
        }
        let permitted = forward(self.protected_end, self.protected_start);
        if permitted == 0 {
            return Err("Protected start and end must differ".into());
        }
        let scheduled = forward(self.protected_end, self.scheduled_time);
        if scheduled >= permitted {
            return Err("Scheduled time must be outside protected hours".into());
        }
        if self.minimum_window_minutes == 0 || self.minimum_window_minutes > permitted - scheduled {
            return Err("Not enough permitted time after the scheduled start".into());
        }
        Ok(self)
    }

    /// Evaluate locally supplied conditions without any monitor I/O.
    pub fn decision(self, at: u16, due: bool, idle: bool, already_attempted: bool) -> Decision {
        if at >= DAY {
            return Decision::InvalidTime;
        }
        let permitted = forward(self.protected_end, self.protected_start);
        let elapsed = forward(self.protected_end, at);
        if elapsed >= permitted {
            return Decision::ProtectedHours;
        }
        if elapsed < forward(self.protected_end, self.scheduled_time) {
            return Decision::BeforeScheduledTime;
        }
        if permitted - elapsed < self.minimum_window_minutes {
            return Decision::InsufficientTime;
        }
        if already_attempted {
            return Decision::AlreadyAttempted;
        }
        if !due {
            return Decision::MaintenanceNotDue;
        }
        if !idle {
            return Decision::UserActive;
        }
        Decision::Eligible
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_schedule() -> Schedule {
        Schedule {
            protected_start: 6 * 60,
            protected_end: 22 * 60,
            scheduled_time: 22 * 60 + 15,
            minimum_window_minutes: 30,
        }
        .validate()
        .unwrap()
    }

    #[test]
    fn every_protected_minute_is_blocked() {
        let s = default_schedule();
        for at in 6 * 60..22 * 60 {
            assert_eq!(s.decision(at, true, true, false), Decision::ProtectedHours);
        }
    }

    #[test]
    fn fixed_start_and_midnight_catchup() {
        let s = default_schedule();
        assert_eq!(
            s.decision(22 * 60 + 14, true, true, false),
            Decision::BeforeScheduledTime
        );
        assert_eq!(
            s.decision(22 * 60 + 15, true, true, false),
            Decision::Eligible
        );
        assert_eq!(s.decision(0, true, true, false), Decision::Eligible);
        assert_eq!(
            s.decision(5 * 60 + 31, true, true, false),
            Decision::InsufficientTime
        );
    }

    #[test]
    fn unknown_due_or_idle_and_duplicate_attempt_fail_closed() {
        let s = default_schedule();
        let at = 23 * 60;
        assert_eq!(
            s.decision(at, false, true, false),
            Decision::MaintenanceNotDue
        );
        assert_eq!(s.decision(at, true, false, false), Decision::UserActive);
        assert_eq!(
            s.decision(at, true, true, true),
            Decision::AlreadyAttempted
        );
    }

    #[test]
    fn wrapped_protected_hours_and_invalid_schedule() {
        let s = Schedule {
            protected_start: 22 * 60,
            protected_end: 6 * 60,
            scheduled_time: 8 * 60,
            minimum_window_minutes: 30,
        }
        .validate()
        .unwrap();
        assert_eq!(s.decision(0, true, true, false), Decision::ProtectedHours);
        assert_eq!(s.decision(8 * 60, true, true, false), Decision::Eligible);
        assert!(
            Schedule {
                scheduled_time: 0,
                ..s
            }
            .validate()
            .is_err()
        );
        assert!(
            Schedule {
                protected_end: s.protected_start,
                ..s
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn invalid_numeric_times_are_rejected() {
        assert!(Schedule::new(DAY, 22 * 60, 22 * 60 + 15, 30).is_err());
        assert_eq!(
            default_schedule().decision(DAY, true, true, false),
            Decision::InvalidTime
        );
    }

    #[test]
    fn strict_time_parser() {
        assert_eq!(parse_time("00:00"), Ok(0));
        assert_eq!(parse_time("23:59"), Ok(DAY - 1));
        for bad in ["24:00", "06:60", "6:00", "0600", "00:00:00", "+1:00"] {
            assert!(parse_time(bad).is_err());
        }
    }
}

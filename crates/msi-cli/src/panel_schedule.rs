//! Offline Panel Protect scheduling policy preview. No HID access or writes.

use clap::Args;
use msi_core::{Error, InputError, Result};
use serde_json::json;

const DAY: u16 = 24 * 60;

#[derive(Args)]
pub struct PanelScheduleArgs {
    /// Local time to evaluate, HH:MM (24-hour format).
    #[arg(long, value_parser = parse_time)]
    at: u16,
    /// Start of protected hours, HH:MM.
    #[arg(long, default_value = "06:00", value_parser = parse_time)]
    protected_start: u16,
    /// End of protected hours, HH:MM.
    #[arg(long, default_value = "22:00", value_parser = parse_time)]
    protected_end: u16,
    /// Fixed maintenance time, HH:MM.
    #[arg(long, default_value = "22:15", value_parser = parse_time)]
    scheduled_time: u16,
    /// Minimum remaining permitted time required for an eligible start.
    #[arg(long, default_value_t = 30)]
    minimum_window_minutes: u16,
    /// Simulate confirmed maintenance due.
    #[arg(long)]
    due: bool,
    /// Simulate confirmed user inactivity.
    #[arg(long)]
    idle: bool,
    /// Simulate an attempt already made in this maintenance window.
    #[arg(long)]
    already_attempted: bool,
}

fn parse_time(s: &str) -> std::result::Result<u16, String> {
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

fn format_time(t: u16) -> String {
    format!("{:02}:{:02}", t / 60, t % 60)
}

// Forward wall-clock distance between two times, including midnight.
fn forward(from: u16, to: u16) -> u16 {
    (to + DAY - from) % DAY
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    ProtectedHours,
    BeforeScheduledTime,
    InsufficientTime,
    MaintenanceNotDue,
    UserActive,
    AlreadyAttempted,
    Eligible,
}

impl Decision {
    fn label(&self) -> &'static str {
        match self {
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

#[derive(Clone, Copy)]
struct Schedule {
    protected_start: u16,
    protected_end: u16,
    scheduled_time: u16,
    minimum_window_minutes: u16,
}

impl Schedule {
    fn validate(self) -> std::result::Result<Self, String> {
        let permitted = forward(self.protected_end, self.protected_start);
        if permitted == 0 {
            return Err("Protected start and end must differ".into());
        }
        let scheduled = forward(self.protected_end, self.scheduled_time);
        if scheduled >= permitted {
            return Err("Scheduled time must be outside protected hours".into());
        }
        if self.minimum_window_minutes == 0 || self.minimum_window_minutes > permitted - scheduled
        {
            return Err("Not enough permitted time after the scheduled start".into());
        }
        Ok(self)
    }

    fn decision(self, at: u16, due: bool, idle: bool, already_attempted: bool) -> Decision {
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

pub fn preview(args: PanelScheduleArgs, as_json: bool) -> Result<()> {
    let schedule = Schedule {
        protected_start: args.protected_start,
        protected_end: args.protected_end,
        scheduled_time: args.scheduled_time,
        minimum_window_minutes: args.minimum_window_minutes,
    }
    .validate()
    .map_err(|e| Error::Input(InputError::InvalidNumber(e)))?;

    let decision = schedule.decision(args.at, args.due, args.idle, args.already_attempted);
    if as_json {
        println!(
            "{}",
            json!({
                "mode": "offline_preview",
                "at": format_time(args.at),
                "protected_start": format_time(args.protected_start),
                "protected_end": format_time(args.protected_end),
                "scheduled_time": format_time(args.scheduled_time),
                "minimum_window_minutes": args.minimum_window_minutes,
                "decision": decision.label(),
                "monitor_command_sent": false
            })
        );
    } else {
        println!("Offline scheduling preview: {}", decision.label());
        println!("No monitor command was sent. Firmware behavior is unchanged.");
    }
    Ok(())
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
    fn strict_time_parser() {
        assert_eq!(parse_time("00:00"), Ok(0));
        assert_eq!(parse_time("23:59"), Ok(DAY - 1));
        for bad in ["24:00", "06:60", "6:00", "0600", "00:00:00", "+1:00"] {
            assert!(parse_time(bad).is_err());
        }
    }
}

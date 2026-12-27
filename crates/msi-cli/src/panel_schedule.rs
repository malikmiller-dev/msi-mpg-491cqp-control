//! Offline Panel Protect scheduling policy preview. No HID access or writes.

use clap::Args;
use msi_core::panel_schedule::{Schedule, format_time, parse_time};
use msi_core::{Error, InputError, Result};
use serde_json::json;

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

pub fn preview(args: PanelScheduleArgs, as_json: bool) -> Result<()> {
    let schedule = Schedule::new(
        args.protected_start,
        args.protected_end,
        args.scheduled_time,
        args.minimum_window_minutes,
    )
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

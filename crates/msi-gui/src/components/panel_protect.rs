//! Offline Panel Protect settings and policy simulation.

use crate::panel_config::SchedulePreferences;
use dioxus::prelude::*;
use msi_core::panel_schedule::{Decision, parse_time};

struct PageState {
    draft: SchedulePreferences,
    message: Option<(bool, String)>,
}

impl PageState {
    fn load() -> Self {
        match SchedulePreferences::load() {
            Ok(draft) => Self {
                draft,
                message: None,
            },
            Err(error) => Self {
                draft: SchedulePreferences::default(),
                message: Some((
                    false,
                    format!("{error}. Showing defaults; review before saving."),
                )),
            },
        }
    }
}

/// Expose the local settings page in feature search as well as in navigation.
pub fn matches_schedule_search(query: &str) -> bool {
    let normalized = query.trim().to_ascii_lowercase();
    !normalized.is_empty()
        && normalized.split_whitespace().all(|word| {
            "panel protect schedule scheduling maintenance refresh protected hours active hours non-interruptible idle oled daily time"
                .contains(word)
        })
}

fn decision_message(decision: &Decision) -> &'static str {
    match decision {
        Decision::InvalidTime => "Enter a valid local time.",
        Decision::ProtectedHours => "Blocked: within protected hours.",
        Decision::BeforeScheduledTime => "Waiting: before the scheduled start.",
        Decision::InsufficientTime => "Blocked: not enough time before protected hours.",
        Decision::MaintenanceNotDue => "Waiting: maintenance is not confirmed due.",
        Decision::UserActive => "Blocked: user is active or inactivity is unknown.",
        Decision::AlreadyAttempted => "Blocked: already attempted in this window.",
        Decision::Eligible => "Eligible in this simulation. No monitor command was sent.",
    }
}

#[component]
pub fn PanelProtect() -> Element {
    let mut page = use_signal(PageState::load);
    let mut preview_time = use_signal(move || page.peek().draft.scheduled_time.clone());
    let mut due = use_signal(|| false);
    let mut idle = use_signal(|| false);
    let mut attempted = use_signal(|| false);

    let draft = page.read().draft.clone();
    let message = page.read().message.clone();
    let policy = draft.policy();
    let can_save = policy.is_ok();
    let at = preview_time();
    let preview = match &policy {
        Ok(schedule) =>
            parse_time(&at).map(|time| schedule.decision(time, due(), idle(), attempted())),
        Err(error) => Err(error.clone()),
    };
    let eligible = matches!(&preview, Ok(Decision::Eligible));
    let result_text = match &preview {
        Ok(decision) => decision_message(decision).to_string(),
        Err(error) => format!("Cannot preview: {error}"),
    };

    rsx! {
        section { class: "feature-list panel-protect",
            div { class: "panel-heading",
                h2 { "Panel Protect" }
                span { class: "panel-status", "Preview only" }
            }
            p { class: "panel-notice",
                "Automatic maintenance is not available yet. These settings are saved locally. "
                "The monitor's firmware may still interrupt protected hours."
            }
            div { class: "panel-card",
                h3 { "Daily schedule" }
                div { class: "panel-fields",
                    div { class: "panel-field",
                        label { r#for: "panel-start", "Protected hours start" }
                        input {
                            id: "panel-start",
                            r#type: "time",
                            value: "{draft.protected_start}",
                            oninput: move |evt| {
                                let mut state = page.write();
                                state.draft.protected_start = evt.value();
                                state.message = None;
                            },
                        }
                    }
                    div { class: "panel-field",
                        label { r#for: "panel-end", "Protected hours end" }
                        input {
                            id: "panel-end",
                            r#type: "time",
                            value: "{draft.protected_end}",
                            oninput: move |evt| {
                                let mut state = page.write();
                                state.draft.protected_end = evt.value();
                                state.message = None;
                            },
                        }
                    }
                    div { class: "panel-field",
                        label { r#for: "panel-time", "Scheduled maintenance time" }
                        input {
                            id: "panel-time",
                            r#type: "time",
                            value: "{draft.scheduled_time}",
                            oninput: move |evt| {
                                let mut state = page.write();
                                state.draft.scheduled_time = evt.value();
                                state.message = None;
                            },
                        }
                    }
                    div { class: "panel-field",
                        label { r#for: "panel-buffer", "Minimum time remaining (minutes)" }
                        input {
                            id: "panel-buffer",
                            r#type: "number",
                            min: "1",
                            max: "1439",
                            step: "1",
                            value: "{draft.minimum_window_minutes}",
                            oninput: move |evt| {
                                let mut state = page.write();
                                state.draft.minimum_window_minutes = evt.value();
                                state.message = None;
                            },
                        }
                    }
                }
                p { class: "panel-muted",
                    "Uses local clock times, including overnight windows. "
                    "The minimum window must fit before protected hours; it is not a measured refresh duration."
                }
                if let Err(error) = &policy {
                    p { class: "panel-invalid", role: "alert", "{error}" }
                }
                div { class: "panel-actions",
                    button {
                        class: "panel-primary",
                        disabled: !can_save,
                        onclick: move |_| {
                            let result = page.peek().draft.save();
                            page.write().message = Some(match result {
                                Ok(()) => (true, "Schedule preferences saved locally.".into()),
                                Err(error) => (false, error),
                            });
                        },
                        "Save schedule"
                    }
                    button {
                        class: "panel-secondary",
                        onclick: move |_| {
                            let mut state = page.write();
                            state.draft = SchedulePreferences::default();
                            state.message = Some((true, "Defaults restored. Save to keep them.".into()));
                        },
                        "Restore defaults"
                    }
                }
                if let Some((success, text)) = &message {
                    p {
                        class: if *success { "panel-muted" } else { "panel-invalid" },
                        role: "status",
                        "{text}"
                    }
                }
            }
            div { class: "panel-card",
                h3 { "Test scheduling policy" }
                p { class: "panel-muted",
                    "Simulated conditions, not actual monitor or Windows activity. "
                    "The preview requires confirmed maintenance due, inactivity, and no prior attempt."
                }
                div { class: "panel-field panel-preview-time",
                    label { r#for: "panel-preview-time", "Simulated local time" }
                    input {
                        id: "panel-preview-time",
                        r#type: "time",
                        value: "{at}",
                        oninput: move |evt| preview_time.set(evt.value()),
                    }
                }
                div { class: "panel-checks",
                    label {
                        input {
                            r#type: "checkbox",
                            checked: due(),
                            onchange: move |evt| due.set(evt.checked()),
                        }
                        "Maintenance due"
                    }
                    label {
                        input {
                            r#type: "checkbox",
                            checked: idle(),
                            onchange: move |evt| idle.set(evt.checked()),
                        }
                        "User idle"
                    }
                    label {
                        input {
                            r#type: "checkbox",
                            checked: attempted(),
                            onchange: move |evt| attempted.set(evt.checked()),
                        }
                        "Already attempted in this window"
                    }
                }
                p {
                    class: if eligible { "panel-result eligible" } else { "panel-result" },
                    role: "status",
                    aria_live: "polite",
                    "{result_text}"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_can_be_found_in_search() {
        for query in ["schedule", "Panel Protect", "protected hours", "maintenance"] {
            assert!(matches_schedule_search(query));
        }
        for query in ["", "brightness", "contrast", "panel brightness"] {
            assert!(!matches_schedule_search(query));
        }
    }
}

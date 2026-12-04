pub mod apply_auto_freezes;
pub mod send_reminders;

use std::collections::HashMap;

use serde_json::Value;

pub use apply_auto_freezes::ApplyAutoFreezes;
pub use send_reminders::{HabitReminderEmail, SendReminders};

#[derive(Debug, Default)]
pub(crate) struct AutomationSettings {
    pub auto_freeze_enabled: bool,
    pub email_reminders_enabled: bool,
    pub webhook_url: Option<String>,
}

pub(crate) fn read_automation_settings(settings: &HashMap<String, String>) -> AutomationSettings {
    let app_json = settings
        .get("app")
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok());

    let auto_freeze_enabled = app_json
        .as_ref()
        .and_then(|v| v.get("autoFreezeEnabled").and_then(Value::as_bool))
        .unwrap_or_else(|| read_bool_setting(settings, &["auto_freeze_enabled", "autoFreezeEnabled"]));

    let email_reminders_enabled = app_json
        .as_ref()
        .and_then(|v| {
            v.get("emailRemindersEnabled")
                .or_else(|| v.get("remindersEnabled"))
                .and_then(Value::as_bool)
        })
        .unwrap_or_else(|| {
            read_bool_setting(
                settings,
                &[
                    "email_reminders_enabled",
                    "emailRemindersEnabled",
                    "reminders_enabled",
                    "remindersEnabled",
                ],
            )
        });

    let raw_webhook = app_json
        .as_ref()
        .and_then(|v| v.get("webhookUrl").and_then(Value::as_str))
        .map(str::to_owned)
        .or_else(|| {
            settings
                .get("webhook_url")
                .or_else(|| settings.get("webhookUrl"))
                .cloned()
        });

    let webhook_url = raw_webhook
        .map(|s| s.trim().trim_matches('"').to_owned())
        .filter(|s| s.starts_with("http://") || s.starts_with("https://"));

    AutomationSettings {
        auto_freeze_enabled,
        email_reminders_enabled,
        webhook_url,
    }
}

fn read_bool_setting(settings: &HashMap<String, String>, keys: &[&str]) -> bool {
    keys.iter().any(|key| {
        settings
            .get(*key)
            .is_some_and(|raw| raw.trim().trim_matches('"').eq_ignore_ascii_case("true"))
    })
}

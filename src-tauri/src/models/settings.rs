use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderSettings {
    pub missed_day_reminder_enabled: bool,
    pub autostart_enabled: bool,
    pub last_missed_reminder_date: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReminderSettingsInput {
    pub missed_day_reminder_enabled: Option<bool>,
    pub autostart_enabled: Option<bool>,
}

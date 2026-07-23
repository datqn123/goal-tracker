use serde::{Deserialize, Serialize};

use crate::models::goal::parse_date;

/// Default clock for newly created items with reminders enabled.
pub const DEFAULT_REMINDER_TIME: &str = "09:00";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReminderOwnerKind {
    Todo,
    Goal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReminderOccurrenceState {
    Scheduled,
    Active,
    Snoozed,
    Dismissed,
    Suppressed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderSetting {
    pub owner_kind: ReminderOwnerKind,
    pub owner_id: i64,
    pub enabled: bool,
    pub reminder_time: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderOccurrence {
    pub id: i64,
    pub owner_kind: ReminderOwnerKind,
    pub owner_id: i64,
    pub reminder_date: String,
    pub next_fire_at: String,
    pub state: ReminderOccurrenceState,
    pub snoozed_until: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Command/API alias for [`ReminderSetting`].
pub type ReminderSettingDto = ReminderSetting;

/// Command/API alias for [`ReminderOccurrence`].
pub type ReminderOccurrenceDto = ReminderOccurrence;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetReminderInput {
    pub enabled: bool,
    pub reminder_time: String,
}

/// Payload for `reminder-fired` and `reminder-updated` events.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderEventPayload {
    pub occurrence_id: i64,
    pub owner_kind: ReminderOwnerKind,
    pub owner_id: i64,
    pub reminder_date: String,
    pub next_fire_at: String,
    pub state: ReminderOccurrenceState,
    pub snoozed_until: Option<String>,
    pub item_title: String,
}

impl ReminderEventPayload {
    pub fn from_occurrence(occ: &ReminderOccurrence, item_title: impl Into<String>) -> Self {
        Self {
            occurrence_id: occ.id,
            owner_kind: occ.owner_kind,
            owner_id: occ.owner_id,
            reminder_date: occ.reminder_date.clone(),
            next_fire_at: occ.next_fire_at.clone(),
            state: occ.state,
            snoozed_until: occ.snoozed_until.clone(),
            item_title: item_title.into(),
        }
    }
}

/// Accepts only zero-padded 24-hour `HH:MM` values from `00:00` through `23:59`.
pub fn validate_time(value: &str) -> Result<(), String> {
    let bytes = value.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return Err("Giờ nhắc không hợp lệ".to_string());
    }
    let hour = parse_two_digits(&bytes[0..2]).ok_or_else(|| "Giờ nhắc không hợp lệ".to_string())?;
    let minute =
        parse_two_digits(&bytes[3..5]).ok_or_else(|| "Giờ nhắc không hợp lệ".to_string())?;
    if hour > 23 || minute > 59 {
        return Err("Giờ nhắc không hợp lệ".to_string());
    }
    Ok(())
}

fn parse_two_digits(bytes: &[u8]) -> Option<u8> {
    if bytes.len() != 2 {
        return None;
    }
    let tens = bytes[0].checked_sub(b'0')?;
    let ones = bytes[1].checked_sub(b'0')?;
    if tens > 9 || ones > 9 {
        return None;
    }
    Some(tens * 10 + ones)
}

pub fn validate_todo_reminder(
    enabled: bool,
    reminder_time: &str,
    schedule_date: Option<&str>,
) -> Result<(), String> {
    if !enabled {
        return Ok(());
    }
    validate_time(reminder_time)?;
    let Some(date) = schedule_date.filter(|d| !d.trim().is_empty()) else {
        return Err("Todo chưa có ngày xếp lịch không thể bật nhắc".to_string());
    };
    if parse_date(date).is_none() {
        return Err("Ngày xếp lịch không hợp lệ".to_string());
    }
    Ok(())
}

pub fn validate_goal_reminder(
    enabled: bool,
    reminder_time: &str,
    start_date: &str,
    end_date: &str,
) -> Result<(), String> {
    if !enabled {
        return Ok(());
    }
    validate_time(reminder_time)?;
    let start = parse_date(start_date).ok_or_else(|| "Ngày bắt đầu không hợp lệ".to_string())?;
    let end = parse_date(end_date).ok_or_else(|| "Ngày kết thúc không hợp lệ".to_string())?;
    if end < start {
        return Err("Ngày kết thúc phải sau ngày bắt đầu".to_string());
    }
    Ok(())
}

/// Create semantics: omitted enabled → on; omitted time → [`DEFAULT_REMINDER_TIME`].
pub fn resolve_create_reminder(
    enabled: Option<bool>,
    reminder_time: Option<&str>,
) -> (bool, String) {
    (
        enabled.unwrap_or(true),
        reminder_time
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(DEFAULT_REMINDER_TIME)
            .to_string(),
    )
}

/// Whether an update payload includes any reminder field (omission = no change).
pub fn reminder_update_requested(enabled: Option<bool>, reminder_time: &Option<String>) -> bool {
    enabled.is_some() || reminder_time.is_some()
}

/// Merge update fields onto an existing setting (or create defaults when no row yet).
pub fn resolve_update_reminder(
    existing_enabled: Option<bool>,
    existing_time: Option<&str>,
    enabled: Option<bool>,
    reminder_time: Option<&str>,
) -> (bool, String) {
    let resolved_enabled = enabled.unwrap_or_else(|| existing_enabled.unwrap_or(false));
    let resolved_time = reminder_time
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.to_string())
        .or_else(|| existing_time.map(|t| t.to_string()))
        .unwrap_or_else(|| DEFAULT_REMINDER_TIME.to_string());
    (resolved_enabled, resolved_time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_time_accepts_zero_padded_range() {
        assert!(validate_time("00:00").is_ok());
        assert!(validate_time("09:00").is_ok());
        assert!(validate_time("23:59").is_ok());
        assert_eq!(DEFAULT_REMINDER_TIME, "09:00");
    }

    #[test]
    fn validate_time_rejects_malformed_values() {
        for bad in [
            "", "9:00", "09:0", "09:00:00", "24:00", "12:60", "ab:cd", "9:0", " 09:00", "09:00 ",
        ] {
            assert!(validate_time(bad).is_err(), "expected reject for {bad:?}");
        }
    }

    #[test]
    fn validate_todo_reminder_rejects_enabled_without_schedule_date() {
        assert!(validate_todo_reminder(true, "09:00", None).is_err());
        assert!(validate_todo_reminder(true, "09:00", Some("")).is_err());
        assert!(validate_todo_reminder(true, "09:00", Some("not-a-date")).is_err());
        assert!(validate_todo_reminder(true, "9:00", Some("2026-07-18")).is_err());
        assert!(validate_todo_reminder(false, "bad", None).is_ok());
        assert!(validate_todo_reminder(true, "09:00", Some("2026-07-18")).is_ok());
    }

    #[test]
    fn validate_goal_reminder_rejects_reversed_or_invalid_range() {
        assert!(validate_goal_reminder(true, "09:00", "2026-07-20", "2026-07-18").is_err());
        assert!(validate_goal_reminder(true, "09:00", "bad", "2026-07-18").is_err());
        assert!(validate_goal_reminder(true, "09:00", "2026-07-18", "bad").is_err());
        assert!(validate_goal_reminder(true, "9:00", "2026-07-18", "2026-07-20").is_err());
        assert!(validate_goal_reminder(false, "bad", "2026-07-20", "2026-07-18").is_ok());
        assert!(validate_goal_reminder(true, "09:00", "2026-07-18", "2026-07-18").is_ok());
        assert!(validate_goal_reminder(true, "09:00", "2026-07-18", "2026-07-20").is_ok());
    }

    #[test]
    fn resolve_create_reminder_defaults_enabled_and_time() {
        let (on, time) = resolve_create_reminder(None, None);
        assert!(on);
        assert_eq!(time, DEFAULT_REMINDER_TIME);

        let (off, custom) = resolve_create_reminder(Some(false), Some("18:30"));
        assert!(!off);
        assert_eq!(custom, "18:30");
    }

    #[test]
    fn resolve_update_reminder_omission_keeps_existing() {
        let (enabled, time) = resolve_update_reminder(Some(true), Some("11:00"), None, None);
        assert!(enabled);
        assert_eq!(time, "11:00");

        let (enabled2, time2) =
            resolve_update_reminder(Some(true), Some("11:00"), Some(false), None);
        assert!(!enabled2);
        assert_eq!(time2, "11:00");
    }

    #[test]
    fn owner_kind_and_state_serialize_as_expected_values() {
        assert_eq!(
            serde_json::to_string(&ReminderOwnerKind::Todo).unwrap(),
            "\"todo\""
        );
        assert_eq!(
            serde_json::to_string(&ReminderOwnerKind::Goal).unwrap(),
            "\"goal\""
        );
        assert_eq!(
            serde_json::to_string(&ReminderOccurrenceState::Scheduled).unwrap(),
            "\"scheduled\""
        );
        assert_eq!(
            serde_json::to_string(&ReminderOccurrenceState::Active).unwrap(),
            "\"active\""
        );
        assert_eq!(
            serde_json::to_string(&ReminderOccurrenceState::Snoozed).unwrap(),
            "\"snoozed\""
        );
        assert_eq!(
            serde_json::to_string(&ReminderOccurrenceState::Dismissed).unwrap(),
            "\"dismissed\""
        );
        assert_eq!(
            serde_json::to_string(&ReminderOccurrenceState::Suppressed).unwrap(),
            "\"suppressed\""
        );
    }
}

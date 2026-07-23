use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub start_date: String,
    pub end_date: String,
    pub created_at: String,
    pub status: String,
    pub category: String,
    pub target_minutes_total: Option<i64>,
    /// False when no `goal_reminders` row (legacy items).
    pub reminder_enabled: bool,
    pub reminder_time: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGoalInput {
    pub title: String,
    pub description: Option<String>,
    pub start_date: String,
    pub end_date: String,
    pub category: Option<String>,
    pub target_minutes_total: Option<i64>,
    /// Omitted → enabled with [`crate::models::reminder::DEFAULT_REMINDER_TIME`].
    #[serde(default)]
    pub reminder_enabled: Option<bool>,
    #[serde(default)]
    pub reminder_time: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGoalInput {
    pub title: String,
    pub description: Option<String>,
    pub start_date: String,
    pub end_date: String,
    pub category: Option<String>,
    pub target_minutes_total: Option<i64>,
    /// Absent = no reminder change.
    #[serde(default)]
    pub reminder_enabled: Option<bool>,
    #[serde(default)]
    pub reminder_time: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GoalRecord {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub start_date: String,
    pub end_date: String,
    pub created_at: String,
    pub category: String,
    pub target_minutes_total: Option<i64>,
    pub reminder_enabled: bool,
    pub reminder_time: Option<String>,
}

pub fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

pub fn compute_status(start_date: &str, end_date: &str, today: NaiveDate) -> String {
    let Some(start) = parse_date(start_date) else {
        return "active".to_string();
    };
    let Some(end) = parse_date(end_date) else {
        return "active".to_string();
    };

    if today < start {
        "upcoming".to_string()
    } else if today > end {
        "completed".to_string()
    } else {
        "active".to_string()
    }
}

pub fn to_goal(record: GoalRecord, today: NaiveDate) -> Goal {
    Goal {
        id: record.id,
        title: record.title,
        description: record.description,
        start_date: record.start_date.clone(),
        end_date: record.end_date.clone(),
        created_at: record.created_at,
        status: compute_status(&record.start_date, &record.end_date, today),
        category: record.category,
        target_minutes_total: record.target_minutes_total,
        reminder_enabled: record.reminder_enabled,
        reminder_time: record.reminder_time,
    }
}

fn validate_dates(title: &str, start_date: &str, end_date: &str) -> Result<(), String> {
    if title.trim().is_empty() {
        return Err("Tiêu đề không được để trống".to_string());
    }
    let start = parse_date(start_date).ok_or_else(|| "Ngày bắt đầu không hợp lệ".to_string())?;
    let end = parse_date(end_date).ok_or_else(|| "Ngày kết thúc không hợp lệ".to_string())?;
    if end < start {
        return Err("Ngày kết thúc phải sau ngày bắt đầu".to_string());
    }
    Ok(())
}

pub fn validate_create_input(input: &CreateGoalInput) -> Result<(), String> {
    validate_dates(&input.title, &input.start_date, &input.end_date)?;
    let (enabled, time) = crate::models::reminder::resolve_create_reminder(
        input.reminder_enabled,
        input.reminder_time.as_deref(),
    );
    crate::models::reminder::validate_goal_reminder(
        enabled,
        &time,
        &input.start_date,
        &input.end_date,
    )
}

pub fn validate_update_input(input: &UpdateGoalInput) -> Result<(), String> {
    validate_dates(&input.title, &input.start_date, &input.end_date)?;
    // Reminder field merge + validation happens in db::goals::update (needs existing row).
    Ok(())
}

pub fn days_in_range(start: NaiveDate, end: NaiveDate) -> u32 {
    (end - start).num_days().max(0) as u32 + 1
}

pub fn days_remaining(end_date: &str, today: NaiveDate) -> i32 {
    parse_date(end_date)
        .map(|end| (end - today).num_days())
        .unwrap_or(0) as i32
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyLog {
    pub id: i64,
    pub goal_id: i64,
    pub log_date: String,
    pub status: String,
    pub note: Option<String>,
    pub duration_minutes: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertDailyLogInput {
    pub goal_id: i64,
    pub log_date: String,
    pub status: String,
    pub note: Option<String>,
    #[serde(default)]
    pub duration_minutes: Option<i32>,
}

pub fn validate_upsert_input(input: &UpsertDailyLogInput) -> Result<(), String> {
    if input.status != "done" && input.status != "skipped" {
        return Err("Trạng thái phải là done hoặc skipped".to_string());
    }

    if chrono::NaiveDate::parse_from_str(&input.log_date, "%Y-%m-%d").is_err() {
        return Err("Ngày không hợp lệ".to_string());
    }

    Ok(())
}

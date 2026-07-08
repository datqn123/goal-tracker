use serde::Serialize;

use crate::models::report::StreakInfo;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingDailyMinutes {
    pub date: String,
    pub minutes: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingOverviewReport {
    pub books_completed: u32,
    pub books_in_progress: u32,
    pub minutes_this_week: i64,
    pub minutes_this_month: i64,
    pub streak: StreakInfo,
    pub daily_minutes_week: Vec<ReadingDailyMinutes>,
}


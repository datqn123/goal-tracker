use serde::Serialize;

use crate::models::report::{DayCell, StreakInfo, WeekStat};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalSummary {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub category: String,
    pub current_streak: u32,
    pub longest_streak: u32,
    pub progress_percent: u32,
    pub days_remaining: i32,
    pub done_days: u32,
    pub total_days: u32,
    pub missed_days: u32,
    pub future_days: u32,
    pub target_minutes_total: Option<i64>,
    pub minutes_read: i64,
    pub minutes_this_week: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalOverviewCard {
    pub goal_id: i64,
    pub title: String,
    pub status: String,
    pub progress_percent: u32,
    pub done_days: u32,
    pub total_days: u32,
    pub current_streak: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewReport {
    pub total_goals: u32,
    pub active_goals: u32,
    pub overall_percent: u32,
    pub overall_done_days: u32,
    pub overall_total_days: u32,
    pub today_done: u32,
    pub today_total: u32,
    pub best_streak: StreakInfo,
    pub goal_cards: Vec<GoalOverviewCard>,
    pub weekly_completion: Vec<WeekStat>,
    pub year_heatmap: Vec<DayCell>,
}

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreakInfo {
    pub current: u32,
    pub longest: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekStat {
    pub week_label: String,
    pub done: u32,
    pub total: u32,
    pub percent: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCell {
    pub date: String,
    pub status: Option<String>,
    #[serde(default)]
    pub done_count: u32,
    #[serde(default)]
    pub active_count: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalReport {
    pub streak: StreakInfo,
    pub weekly_completion: Vec<WeekStat>,
    pub month_heatmap: Vec<DayCell>,
}

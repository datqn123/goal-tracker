use serde::{Deserialize, Serialize};

use crate::models::report::StreakInfo;

/// Largest target that remains exactly representable when the frontend turns
/// minutes into seconds with JavaScript's Number type.
pub const MAX_ESTIMATED_DURATION_MINUTES: i64 = 150_119_987_579_016;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: i64,
    pub title: String,
    pub notes: Option<String>,
    pub status: String,
    pub priority: String,
    pub estimated_duration_minutes: Option<i64>,
    pub board_sort_order: i64,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub updated_at: String,
    pub schedule_date: Option<String>,
    pub sort_order: Option<i64>,
    pub assignment_state: Option<String>,
    pub is_current: Option<bool>,
    /// Seconds logged for local today; populated for overlay list only.
    pub today_seconds: Option<i64>,
    /// False when no `todo_reminders` row (legacy items).
    pub reminder_enabled: bool,
    pub reminder_time: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoBoardSnapshot {
    pub today: String,
    pub todos: Vec<Todo>,
}

/// Payload for the `todos-changed` app event (FE dedupes board echoes via `requestId`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodosChangedPayload {
    pub source: String,
    pub request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTodoInput {
    pub title: String,
    pub notes: Option<String>,
    #[serde(default)]
    pub priority: Option<String>,
    /// Optional kanban status for create-in-lane (`todo` | `in_progress` | `done`).
    #[serde(default)]
    pub status: Option<String>,
    /// Omitted on create → enabled with [`crate::models::reminder::DEFAULT_REMINDER_TIME`]
    /// when the Todo is scheduled in the same create flow.
    #[serde(default)]
    pub reminder_enabled: Option<bool>,
    #[serde(default)]
    pub reminder_time: Option<String>,
    /// Optional estimated duration, canonicalized to positive minutes.
    #[serde(default)]
    pub estimated_duration_minutes: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTodoInput {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub priority: Option<String>,
    /// Absent = no schedule change; `null` = unschedule; ISO date = schedule/reschedule.
    #[serde(default)]
    pub schedule_date: Option<Option<String>>,
    /// Absent = no reminder change.
    #[serde(default)]
    pub reminder_enabled: Option<bool>,
    #[serde(default)]
    pub reminder_time: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveTodoInput {
    pub todo_id: i64,
    pub status: String,
    pub ordered_todo_ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleTodoInput {
    pub todo_id: i64,
    pub schedule_date: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddTodoTimeInput {
    pub todo_id: i64,
    pub duration_seconds: i64,
    #[serde(default)]
    pub operation_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TodoCompletionDay {
    pub date: String,
    pub completed: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoCompletionReport {
    pub completed_this_week: u32,
    pub range_start: String,
    pub range_end: String,
    pub daily_completions: Vec<TodoCompletionDay>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoDayStat {
    pub date: String,
    pub scheduled: u32,
    pub completed: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoStatusCounts {
    pub todo: u32,
    pub in_progress: u32,
    pub done: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoOverviewReport {
    pub completed_today: u32,
    pub scheduled_today: u32,
    pub completed_this_week: u32,
    pub completed_this_month: u32,
    pub completed_this_year: u32,
    pub minutes_this_week: i64,
    pub minutes_this_month: i64,
    pub streak: StreakInfo,
    pub daily_completion_week: Vec<TodoDayStat>,
    pub daily_completion_month: Vec<TodoDayStat>,
    pub open_total: u32,
    pub in_progress_total: u32,
    pub high_priority_open: u32,
    pub status_counts: TodoStatusCounts,
}

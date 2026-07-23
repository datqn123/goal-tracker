use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::db::dates;
use crate::db::reminders;
use crate::db::{DbError, DbResult};
use crate::models::goal::{CreateGoalInput, GoalRecord, UpdateGoalInput};
use crate::models::reminder::{
    reminder_update_requested, resolve_create_reminder, resolve_update_reminder,
    validate_goal_reminder,
};

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GoalRecord> {
    let enabled: Option<i64> = row.get(8)?;
    let reminder_time: Option<String> = row.get(9)?;
    Ok(GoalRecord {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        start_date: row.get(3)?,
        end_date: row.get(4)?,
        created_at: row.get(5)?,
        category: row.get(6)?,
        target_minutes_total: row.get(7)?,
        reminder_enabled: enabled.unwrap_or(0) == 1,
        reminder_time: if enabled.is_some() {
            reminder_time
        } else {
            None
        },
    })
}

const GOAL_SELECT: &str = "g.id, g.title, g.description, g.start_date, g.end_date, g.created_at,
     g.category, g.target_minutes_total, r.enabled, r.reminder_time";

pub fn list(conn: &Connection) -> DbResult<Vec<GoalRecord>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {GOAL_SELECT}
         FROM goals g
         LEFT JOIN goal_reminders r ON r.goal_id = g.id
         ORDER BY g.created_at DESC"
    ))?;

    let goals = stmt
        .query_map([], map_row)?
        .filter_map(|row| row.ok())
        .collect();

    Ok(goals)
}

pub fn get_by_id(conn: &Connection, id: i64) -> DbResult<GoalRecord> {
    conn.query_row(
        &format!(
            "SELECT {GOAL_SELECT}
             FROM goals g
             LEFT JOIN goal_reminders r ON r.goal_id = g.id
             WHERE g.id = ?1"
        ),
        [id],
        map_row,
    )
    .optional()?
    .ok_or_else(|| rusqlite::Error::QueryReturnedNoRows.into())
}

pub fn insert(conn: &Connection, input: &CreateGoalInput) -> DbResult<i64> {
    let (enabled, time) =
        resolve_create_reminder(input.reminder_enabled, input.reminder_time.as_deref());
    validate_goal_reminder(enabled, &time, &input.start_date, &input.end_date)
        .map_err(DbError::Logic)?;

    let tx = conn.unchecked_transaction()?;
    let created_at = Utc::now().to_rfc3339();
    let category = input
        .category
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or("general");
    tx.execute(
        "INSERT INTO goals (title, description, start_date, end_date, created_at, category, target_minutes_total)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            input.title.trim(),
            input.description,
            input.start_date,
            input.end_date,
            created_at,
            category,
            input.target_minutes_total,
        ],
    )?;
    let id = tx.last_insert_rowid();
    reminders::upsert_goal_reminder(&tx, id, enabled, &time)?;
    let today = dates::local_today();
    reminders::sync_goal_occurrence_for_day(
        &tx,
        id,
        enabled,
        &time,
        &input.start_date,
        &input.end_date,
        today,
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn update(conn: &Connection, id: i64, input: &UpdateGoalInput) -> DbResult<()> {
    let existing = get_by_id(conn, id)?;
    let category = input
        .category
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or(existing.category.clone());
    let target_minutes_total = input.target_minutes_total.or(existing.target_minutes_total);

    let existing_setting = reminders::get_goal_reminder(conn, id)?;
    let reminder_change = reminder_update_requested(input.reminder_enabled, &input.reminder_time);
    let (enabled, time) = if reminder_change {
        resolve_update_reminder(
            existing_setting.as_ref().map(|s| s.enabled),
            existing_setting.as_ref().map(|s| s.reminder_time.as_str()),
            input.reminder_enabled,
            input.reminder_time.as_deref(),
        )
    } else {
        (
            existing_setting
                .as_ref()
                .map(|s| s.enabled)
                .unwrap_or(false),
            existing_setting
                .as_ref()
                .map(|s| s.reminder_time.clone())
                .unwrap_or_else(|| crate::models::reminder::DEFAULT_REMINDER_TIME.to_string()),
        )
    };

    // Validate before mutating when reminder is (or stays) enabled.
    if enabled {
        validate_goal_reminder(true, &time, &input.start_date, &input.end_date)
            .map_err(DbError::Logic)?;
    } else if reminder_change {
        validate_goal_reminder(false, &time, &input.start_date, &input.end_date)
            .map_err(DbError::Logic)?;
    }

    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE goals SET title = ?1, description = ?2, start_date = ?3, end_date = ?4, category = ?5, target_minutes_total = ?6
         WHERE id = ?7",
        params![
            input.title.trim(),
            input.description,
            input.start_date,
            input.end_date,
            category,
            target_minutes_total,
            id,
        ],
    )?;

    if reminder_change {
        reminders::upsert_goal_reminder(&tx, id, enabled, &time)?;
    }

    if reminder_change || existing_setting.as_ref().is_some_and(|s| s.enabled) {
        let setting = reminders::get_goal_reminder(&tx, id)?;
        if let Some(setting) = setting {
            reminders::sync_goal_occurrence_for_day(
                &tx,
                id,
                setting.enabled,
                &setting.reminder_time,
                &input.start_date,
                &input.end_date,
                dates::local_today(),
            )?;
        }
    }

    tx.commit()?;
    Ok(())
}

pub fn delete(conn: &Connection, id: i64) -> DbResult<()> {
    conn.execute("DELETE FROM goals WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema};
    use crate::models::reminder::{
        ReminderOccurrenceState, ReminderOwnerKind, DEFAULT_REMINDER_TIME,
    };

    fn sample_input() -> CreateGoalInput {
        CreateGoalInput {
            title: "JLPT N4".to_string(),
            description: Some("Học tiếng Nhật".to_string()),
            start_date: "2026-01-01".to_string(),
            end_date: "2026-06-30".to_string(),
            category: None,
            target_minutes_total: None,
            reminder_enabled: None,
            reminder_time: None,
        }
    }

    #[test]
    fn insert_and_list_goals() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        let id = insert(&conn, &sample_input()).unwrap();
        assert_eq!(id, 1);

        let goals = list(&conn).unwrap();
        assert_eq!(goals.len(), 1);
        assert_eq!(goals[0].title, "JLPT N4");
        assert!(goals[0].reminder_enabled);
        assert_eq!(
            goals[0].reminder_time.as_deref(),
            Some(DEFAULT_REMINDER_TIME)
        );
    }

    #[test]
    fn get_by_id_returns_not_found_for_missing_goal() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        assert!(get_by_id(&conn, 99).is_err());
    }

    #[test]
    fn legacy_goal_without_reminder_row_maps_disabled() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let created_at = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO goals (title, description, start_date, end_date, created_at, category, target_minutes_total)
             VALUES ('Legacy', NULL, '2026-01-01', '2026-12-31', ?1, 'general', NULL)",
            params![created_at],
        )
        .unwrap();

        let g = get_by_id(&conn, 1).unwrap();
        assert!(!g.reminder_enabled);
        assert!(g.reminder_time.is_none());
    }

    #[test]
    fn update_omission_keeps_reminder_setting() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateGoalInput {
                title: "G".into(),
                description: None,
                start_date: "2026-07-01".into(),
                end_date: "2026-07-31".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("10:30".into()),
            },
        )
        .unwrap();

        update(
            &conn,
            id,
            &UpdateGoalInput {
                title: "G2".into(),
                description: None,
                start_date: "2026-07-01".into(),
                end_date: "2026-07-31".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: None,
                reminder_time: None,
            },
        )
        .unwrap();

        let g = get_by_id(&conn, id).unwrap();
        assert_eq!(g.title, "G2");
        assert!(g.reminder_enabled);
        assert_eq!(g.reminder_time.as_deref(), Some("10:30"));
    }

    #[test]
    fn invalid_reminder_on_update_does_not_change_goal() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let id = insert(
            &conn,
            &CreateGoalInput {
                title: "G".into(),
                description: None,
                start_date: "2026-07-01".into(),
                end_date: "2026-07-31".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("09:00".into()),
            },
        )
        .unwrap();

        let err = update(
            &conn,
            id,
            &UpdateGoalInput {
                title: "Changed".into(),
                description: None,
                start_date: "2026-07-01".into(),
                end_date: "2026-07-31".into(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                reminder_time: Some("9:00".into()),
            },
        )
        .unwrap_err();
        assert!(matches!(err, DbError::Logic(_)));

        let g = get_by_id(&conn, id).unwrap();
        assert_eq!(g.title, "G");
        assert_eq!(g.reminder_time.as_deref(), Some("09:00"));
    }

    #[test]
    fn create_default_on_schedules_occurrence_when_today_in_range() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let today = dates::local_today();
        let today_s = dates::iso(today);
        let id = insert(
            &conn,
            &CreateGoalInput {
                title: "Today".into(),
                description: None,
                start_date: today_s.clone(),
                end_date: today_s.clone(),
                category: None,
                target_minutes_total: None,
                reminder_enabled: Some(true),
                // Late clock so create still schedules when the suite runs after 09:00.
                reminder_time: Some("23:59".into()),
            },
        )
        .unwrap();

        let occ = reminders::find_occurrence(&conn, ReminderOwnerKind::Goal, id, &today_s)
            .unwrap()
            .expect("occurrence");
        assert_eq!(occ.state, ReminderOccurrenceState::Scheduled);
    }
}

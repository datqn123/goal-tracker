use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::db::DbResult;
use crate::models::goal::{CreateGoalInput, GoalRecord};

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GoalRecord> {
    Ok(GoalRecord {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        start_date: row.get(3)?,
        end_date: row.get(4)?,
        created_at: row.get(5)?,
        category: row.get(6)?,
        target_minutes_total: row.get(7)?,
    })
}

pub fn list(conn: &Connection) -> DbResult<Vec<GoalRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, description, start_date, end_date, created_at, category, target_minutes_total
         FROM goals ORDER BY created_at DESC",
    )?;

    let goals = stmt
        .query_map([], map_row)?
        .filter_map(|row| row.ok())
        .collect();

    Ok(goals)
}

pub fn get_by_id(conn: &Connection, id: i64) -> DbResult<GoalRecord> {
    conn.query_row(
        "SELECT id, title, description, start_date, end_date, created_at, category, target_minutes_total
         FROM goals WHERE id = ?1",
        [id],
        map_row,
    )
    .optional()?
    .ok_or_else(|| {
        rusqlite::Error::QueryReturnedNoRows.into()
    })
}

pub fn insert(conn: &Connection, input: &CreateGoalInput) -> DbResult<i64> {
    let created_at = Utc::now().to_rfc3339();
    let category = input
        .category
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or("general");
    conn.execute(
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
    Ok(conn.last_insert_rowid())
}

pub fn update(
    conn: &Connection,
    id: i64,
    input: &crate::models::goal::UpdateGoalInput,
) -> DbResult<()> {
    let existing = get_by_id(conn, id)?;
    let category = input
        .category
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or(existing.category);
    let target_minutes_total = input.target_minutes_total.or(existing.target_minutes_total);
    conn.execute(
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

    fn sample_input() -> CreateGoalInput {
        CreateGoalInput {
            title: "JLPT N4".to_string(),
            description: Some("Học tiếng Nhật".to_string()),
            start_date: "2026-01-01".to_string(),
            end_date: "2026-06-30".to_string(),
            category: None,
            target_minutes_total: None,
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
    }

    #[test]
    fn get_by_id_returns_not_found_for_missing_goal() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        assert!(get_by_id(&conn, 99).is_err());
    }
}

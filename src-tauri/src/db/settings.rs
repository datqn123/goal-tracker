use rusqlite::{params, Connection, OptionalExtension};

use crate::db::DbResult;
use crate::models::settings::ReminderSettings;

pub const KEY_REMINDER: &str = "missed_day_reminder_enabled";
pub const KEY_AUTOSTART: &str = "autostart_enabled";
pub const KEY_LAST_DATE: &str = "last_missed_reminder_date";
pub const KEY_OVERLAY_PINNED: &str = "overlay_pinned";

pub fn ensure_defaults(conn: &Connection) -> DbResult<()> {
    for (k, v) in [
        (KEY_REMINDER, "true"),
        (KEY_AUTOSTART, "true"),
        (KEY_OVERLAY_PINNED, "false"),
    ] {
        conn.execute(
            "INSERT OR IGNORE INTO app_settings (key, value) VALUES (?1, ?2)",
            params![k, v],
        )?;
    }
    Ok(())
}

fn get_raw(conn: &Connection, key: &str) -> DbResult<Option<String>> {
    conn.query_row(
        "SELECT value FROM app_settings WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

fn parse_bool(value: Option<String>, default: bool) -> bool {
    match value.as_deref() {
        Some("true") | Some("1") => true,
        Some("false") | Some("0") => false,
        _ => default,
    }
}

pub fn get_reminder_settings(conn: &Connection) -> DbResult<ReminderSettings> {
    Ok(ReminderSettings {
        missed_day_reminder_enabled: parse_bool(get_raw(conn, KEY_REMINDER)?, true),
        autostart_enabled: parse_bool(get_raw(conn, KEY_AUTOSTART)?, true),
        last_missed_reminder_date: get_raw(conn, KEY_LAST_DATE)?,
    })
}

pub fn set_bool(conn: &Connection, key: &str, value: bool) -> DbResult<()> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, if value { "true" } else { "false" }],
    )?;
    Ok(())
}

pub fn set_last_reminder_date(conn: &Connection, iso_date: &str) -> DbResult<()> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![KEY_LAST_DATE, iso_date],
    )?;
    Ok(())
}

pub fn get_overlay_pinned(conn: &Connection) -> DbResult<bool> {
    Ok(parse_bool(get_raw(conn, KEY_OVERLAY_PINNED)?, false))
}

pub fn set_overlay_pinned(conn: &Connection, pinned: bool) -> DbResult<()> {
    set_bool(conn, KEY_OVERLAY_PINNED, pinned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open, schema};

    #[test]
    fn settings_seed_defaults_and_roundtrip() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let s = get_reminder_settings(&conn).unwrap();
        assert!(s.missed_day_reminder_enabled);
        assert!(s.autostart_enabled);
        assert!(s.last_missed_reminder_date.is_none());

        set_bool(&conn, KEY_REMINDER, false).unwrap();
        set_last_reminder_date(&conn, "2026-07-09").unwrap();
        let s2 = get_reminder_settings(&conn).unwrap();
        assert!(!s2.missed_day_reminder_enabled);
        assert_eq!(s2.last_missed_reminder_date.as_deref(), Some("2026-07-09"));
    }

    #[test]
    fn overlay_pinned_defaults_false_and_roundtrips() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        assert!(!get_overlay_pinned(&conn).unwrap());
        set_overlay_pinned(&conn, true).unwrap();
        assert!(get_overlay_pinned(&conn).unwrap());
    }
}

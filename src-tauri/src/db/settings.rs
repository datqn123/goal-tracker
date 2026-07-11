use rusqlite::{params, Connection, OptionalExtension};

use crate::db::DbResult;
use crate::models::settings::ReminderSettings;

pub const KEY_REMINDER: &str = "missed_day_reminder_enabled";
pub const KEY_AUTOSTART: &str = "autostart_enabled";
pub const KEY_LAST_DATE: &str = "last_missed_reminder_date";
pub const KEY_OVERLAY_PINNED: &str = "overlay_pinned";
pub const KEY_OVERLAY_COLLAPSED: &str = "overlay_collapsed";
pub const KEY_OVERLAY_X: &str = "overlay_x";
pub const KEY_OVERLAY_Y: &str = "overlay_y";
pub const KEY_OVERLAY_MONITOR_NAME: &str = "overlay_monitor_name";
pub const KEY_OVERLAY_SCALE_FACTOR: &str = "overlay_scale_factor";

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayPosition {
    pub x: i32,
    pub y: i32,
    pub monitor_name: Option<String>,
    pub scale_factor: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayPreferences {
    pub pinned: bool,
    pub collapsed: bool,
    pub position: Option<OverlayPosition>,
}

pub fn ensure_defaults(conn: &Connection) -> DbResult<()> {
    for (k, v) in [
        (KEY_REMINDER, "true"),
        (KEY_AUTOSTART, "true"),
        (KEY_OVERLAY_PINNED, "false"),
        (KEY_OVERLAY_COLLAPSED, "false"),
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

fn set_raw(conn: &Connection, key: &str, value: &str) -> DbResult<()> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn delete_key(conn: &Connection, key: &str) -> DbResult<()> {
    conn.execute("DELETE FROM app_settings WHERE key = ?1", params![key])?;
    Ok(())
}

fn parse_i32(value: Option<String>) -> Option<i32> {
    value.and_then(|v| v.parse().ok())
}

fn parse_f64(value: Option<String>, default: f64) -> f64 {
    value
        .and_then(|v| v.parse().ok())
        .filter(|n: &f64| n.is_finite() && *n > 0.0)
        .unwrap_or(default)
}

pub fn get_overlay_preferences(conn: &Connection) -> DbResult<OverlayPreferences> {
    let pinned = parse_bool(get_raw(conn, KEY_OVERLAY_PINNED)?, false);
    let collapsed = parse_bool(get_raw(conn, KEY_OVERLAY_COLLAPSED)?, false);
    let x = parse_i32(get_raw(conn, KEY_OVERLAY_X)?);
    let y = parse_i32(get_raw(conn, KEY_OVERLAY_Y)?);
    let position = match (x, y) {
        (Some(x), Some(y)) => Some(OverlayPosition {
            x,
            y,
            monitor_name: get_raw(conn, KEY_OVERLAY_MONITOR_NAME)?,
            scale_factor: parse_f64(get_raw(conn, KEY_OVERLAY_SCALE_FACTOR)?, 1.0),
        }),
        _ => None,
    };
    Ok(OverlayPreferences {
        pinned,
        collapsed,
        position,
    })
}

pub fn set_overlay_collapsed(conn: &Connection, collapsed: bool) -> DbResult<()> {
    set_bool(conn, KEY_OVERLAY_COLLAPSED, collapsed)
}

pub fn set_overlay_position(conn: &Connection, position: Option<&OverlayPosition>) -> DbResult<()> {
    match position {
        Some(pos) => {
            set_raw(conn, KEY_OVERLAY_X, &pos.x.to_string())?;
            set_raw(conn, KEY_OVERLAY_Y, &pos.y.to_string())?;
            match &pos.monitor_name {
                Some(name) => set_raw(conn, KEY_OVERLAY_MONITOR_NAME, name)?,
                None => delete_key(conn, KEY_OVERLAY_MONITOR_NAME)?,
            }
            set_raw(
                conn,
                KEY_OVERLAY_SCALE_FACTOR,
                &pos.scale_factor.to_string(),
            )?;
        }
        None => {
            delete_key(conn, KEY_OVERLAY_X)?;
            delete_key(conn, KEY_OVERLAY_Y)?;
            delete_key(conn, KEY_OVERLAY_MONITOR_NAME)?;
            delete_key(conn, KEY_OVERLAY_SCALE_FACTOR)?;
        }
    }
    Ok(())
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

    #[test]
    fn overlay_preferences_default_to_expanded_without_position() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();

        let prefs = get_overlay_preferences(&conn).unwrap();
        assert!(!prefs.pinned);
        assert!(!prefs.collapsed);
        assert!(prefs.position.is_none());
    }

    #[test]
    fn overlay_preferences_roundtrip_physical_position_and_monitor() {
        let conn = open(std::path::Path::new(":memory:")).unwrap();
        schema::init(&conn).unwrap();
        let position = OverlayPosition {
            x: 1920,
            y: 120,
            monitor_name: Some("DISPLAY2".into()),
            scale_factor: 1.25,
        };

        set_overlay_collapsed(&conn, true).unwrap();
        set_overlay_position(&conn, Some(&position)).unwrap();

        let prefs = get_overlay_preferences(&conn).unwrap();
        assert!(prefs.collapsed);
        assert_eq!(prefs.position, Some(position));
    }
}

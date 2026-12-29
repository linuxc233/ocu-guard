use std::collections::HashMap;
use std::path::Path;

use chrono::{Local, TimeZone};
use rusqlite::{params, Connection, OptionalExtension};

use crate::models::{Config, DayStats};

pub struct Db {
    conn: Connection,
}

#[cfg(unix)]
fn restrict_permissions(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(mode);
        let _ = std::fs::set_permissions(path, perms);
    }
}

impl Db {
    pub fn open(dir: &Path) -> anyhow_lite::Result<Self> {
        std::fs::create_dir_all(dir)?;
        #[cfg(unix)]
        restrict_permissions(dir, 0o700);
        let db_path = dir.join("ocu-guard.db");
        let conn = Connection::open(&db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.busy_timeout(std::time::Duration::from_millis(1500))?;
        let db = Self { conn };
        db.init()?;
        #[cfg(unix)]
        {
            restrict_permissions(&db_path, 0o600);
            restrict_permissions(&dir.join("ocu-guard.db-wal"), 0o600);
            restrict_permissions(&dir.join("ocu-guard.db-shm"), 0o600);
        }
        Ok(db)
    }

    fn init(&self) -> anyhow_lite::Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
              key TEXT PRIMARY KEY,
              value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sessions (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              started_at INTEGER NOT NULL,
              ended_at INTEGER NOT NULL,
              kind TEXT NOT NULL,
              seconds INTEGER NOT NULL,
              completed INTEGER NOT NULL DEFAULT 1,
              meta TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_sessions_started ON sessions(started_at);
            CREATE TABLE IF NOT EXISTS events (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              ts INTEGER NOT NULL,
              kind TEXT NOT NULL,
              meta TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_events_ts ON events(ts);
            CREATE TABLE IF NOT EXISTS app_meeting_memory (
              bundle_id TEXT PRIMARY KEY,
              decision INTEGER NOT NULL,
              updated_at INTEGER NOT NULL
            );
            "#,
        )?;
        Ok(())
    }

    pub fn load_config(&self) -> Option<Config> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'config'",
                [],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();
        value.and_then(|v| serde_json::from_str(&v).ok())
    }

    pub fn save_config(&self, config: &Config) {
        if let Ok(value) = serde_json::to_string(config) {
            let _ = self.conn.execute(
                "INSERT INTO settings(key, value) VALUES('config', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![value],
            );
        }
    }

    pub fn insert_session(
        &self,
        started_at: i64,
        ended_at: i64,
        kind: &str,
        seconds: i64,
        completed: bool,
        meta: Option<String>,
    ) {
        let _ = self.conn.execute(
            "INSERT INTO sessions(started_at, ended_at, kind, seconds, completed, meta)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                started_at,
                ended_at,
                kind,
                seconds,
                if completed { 1 } else { 0 },
                meta
            ],
        );
    }

    pub fn insert_event(&self, kind: &str, meta: Option<String>) {
        let _ = self.conn.execute(
            "INSERT INTO events(ts, kind, meta) VALUES(?1, ?2, ?3)",
            params![now_ts(), kind, meta],
        );
    }

    pub fn app_decision(&self, bundle: &str) -> Option<bool> {
        let decision: Option<i64> = self
            .conn
            .query_row(
                "SELECT decision FROM app_meeting_memory WHERE bundle_id = ?1",
                params![bundle],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();
        decision.map(|d| d != 0)
    }

    pub fn set_app_decision(&self, bundle: &str, meeting: bool) {
        let _ = self.conn.execute(
            "INSERT INTO app_meeting_memory(bundle_id, decision, updated_at)
             VALUES(?1, ?2, ?3)
             ON CONFLICT(bundle_id) DO UPDATE SET decision = excluded.decision,
             updated_at = excluded.updated_at",
            params![bundle, if meeting { 1 } else { 0 }, now_ts()],
        );
    }

    pub fn day_stats(&self, date: chrono::NaiveDate) -> DayStats {
        let start = date
            .and_hms_opt(0, 0, 0)
            .and_then(|dt| Local.from_local_datetime(&dt).earliest())
            .map(|d| d.timestamp())
            .unwrap_or(0);
        let end = start + 24 * 3600;
        let focus: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(seconds),0) FROM sessions
                 WHERE kind='focus' AND started_at >= ?1 AND started_at < ?2",
                params![start, end],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let (break_seconds, break_count): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(seconds),0), COUNT(*) FROM sessions
                 WHERE kind='break' AND completed=1 AND started_at >= ?1 AND started_at < ?2",
                params![start, end],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap_or((0, 0));
        let meeting: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(CAST(json_extract(meta, '$.seconds') AS INTEGER)),0)
                 FROM events WHERE kind='meeting' AND ts >= ?1 AND ts < ?2",
                params![start, end],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let delays: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE kind='delay' AND ts >= ?1 AND ts < ?2",
                params![start, end],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let sedentary: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE kind='sedentary' AND ts >= ?1 AND ts < ?2",
                params![start, end],
                |row| row.get(0),
            )
            .unwrap_or(0);

        DayStats {
            date: date.format("%Y-%m-%d").to_string(),
            focus_seconds: focus,
            break_seconds,
            break_count,
            meeting_seconds: meeting,
            delay_count: delays,
            sedentary_count: sedentary,
        }
    }

    /// Batched multi-day aggregation using 2 indexed SQL queries instead of 5*N queries.
    pub fn range_stats(&self, today: chrono::NaiveDate, days: i64) -> Vec<DayStats> {
        let days = days.clamp(1, 400);
        let start_date = today - chrono::Duration::days(days - 1);
        let start_ts = start_date
            .and_hms_opt(0, 0, 0)
            .and_then(|dt| Local.from_local_datetime(&dt).earliest())
            .map(|d| d.timestamp())
            .unwrap_or(0);
        let end_ts = today
            .and_hms_opt(0, 0, 0)
            .and_then(|dt| Local.from_local_datetime(&dt).earliest())
            .map(|d| d.timestamp() + 24 * 3600)
            .unwrap_or(i64::MAX);

        let mut map: HashMap<String, DayStats> = HashMap::with_capacity(days as usize);
        for i in (0..days).rev() {
            let d = today - chrono::Duration::days(i);
            let key = d.format("%Y-%m-%d").to_string();
            map.insert(
                key.clone(),
                DayStats {
                    date: key,
                    focus_seconds: 0,
                    break_seconds: 0,
                    break_count: 0,
                    meeting_seconds: 0,
                    delay_count: 0,
                    sedentary_count: 0,
                },
            );
        }

        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT date(started_at, 'unixepoch', 'localtime') AS d,
                    COALESCE(SUM(CASE WHEN kind='focus' THEN seconds ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind='break' AND completed=1 THEN seconds ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind='break' AND completed=1 THEN 1 ELSE 0 END), 0)
             FROM sessions
             WHERE started_at >= ?1 AND started_at < ?2
             GROUP BY d",
        ) {
            if let Ok(rows) = stmt.query_map(params![start_ts, end_ts], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            }) {
                for row in rows.flatten() {
                    if let Some(entry) = map.get_mut(&row.0) {
                        entry.focus_seconds = row.1;
                        entry.break_seconds = row.2;
                        entry.break_count = row.3;
                    }
                }
            }
        }

        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT date(ts, 'unixepoch', 'localtime') AS d,
                    COALESCE(SUM(CASE WHEN kind='meeting' THEN CAST(json_extract(meta, '$.seconds') AS INTEGER) ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind='delay' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN kind='sedentary' THEN 1 ELSE 0 END), 0)
             FROM events
             WHERE ts >= ?1 AND ts < ?2
             GROUP BY d",
        ) {
            if let Ok(rows) = stmt.query_map(params![start_ts, end_ts], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            }) {
                for row in rows.flatten() {
                    if let Some(entry) = map.get_mut(&row.0) {
                        entry.meeting_seconds = row.1;
                        entry.delay_count = row.2;
                        entry.sedentary_count = row.3;
                    }
                }
            }
        }

        let mut list = Vec::with_capacity(days as usize);
        for i in (0..days).rev() {
            let key = (today - chrono::Duration::days(i))
                .format("%Y-%m-%d")
                .to_string();
            if let Some(ds) = map.remove(&key) {
                list.push(ds);
            }
        }
        list
    }

    pub fn clear_all(&self) {
        let _ = self.conn.execute_batch(
            "DELETE FROM sessions; DELETE FROM events; DELETE FROM app_meeting_memory;",
        );
    }
}

pub fn now_ts() -> i64 {
    Local::now().timestamp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_db() -> (Db, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "ocu-guard-test-{}-{}",
            std::process::id(),
            Local::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let db = Db::open(&dir).expect("open temp db");
        (db, dir)
    }

    #[test]
    fn config_roundtrip_and_stats() {
        let (db, dir) = temp_db();
        let cfg = Config {
            work_minutes: 42,
            unlock_release_count: 7,
            meeting_apps: vec!["us.zoom.xos".into()],
            ..Config::default()
        };
        db.save_config(&cfg);
        let loaded = db.load_config().expect("config");
        assert_eq!(loaded.work_minutes, 42);
        assert_eq!(loaded.meeting_apps, vec!["us.zoom.xos".to_string()]);
        assert_eq!(loaded.unlock_release_count, 7);

        let legacy: Config = serde_json::from_str(
            r#"{
                "work_minutes": 40, "break_minutes": 3, "delay_minutes": 5,
                "delay_quota": 1, "idle_pause_seconds": 60, "idle_reset_seconds": 300,
                "sedentary_minutes": 60, "meeting_apps": [], "detect_camera": true,
                "launch_at_login": false, "show_menu_bar_time": true,
                "notifications_enabled": true
            }"#,
        )
        .expect("legacy json");
        assert_eq!(legacy.unlock_release_count, 3);

        let now = now_ts();
        db.insert_session(now - 100, now, "focus", 100, true, None);
        db.insert_session(now - 20, now, "break", 600, true, None);
        db.insert_session(now - 10, now, "break", 30, false, None);
        db.insert_event("meeting", Some(json!({ "seconds": 300 }).to_string()));
        db.insert_event("delay", None);
        db.insert_event("sedentary", None);

        let stats = db.day_stats(Local::now().date_naive());
        assert_eq!(stats.focus_seconds, 100);
        assert_eq!(stats.break_seconds, 600);
        assert_eq!(stats.break_count, 1);
        assert_eq!(stats.meeting_seconds, 300);
        assert_eq!(stats.delay_count, 1);
        assert_eq!(stats.sedentary_count, 1);

        let range = db.range_stats(Local::now().date_naive(), 7);
        assert_eq!(range.len(), 7);
        let last = range.last().expect("today entry");
        assert_eq!(last.focus_seconds, stats.focus_seconds);
        assert_eq!(last.break_seconds, stats.break_seconds);
        assert_eq!(last.break_count, stats.break_count);
        assert_eq!(last.meeting_seconds, stats.meeting_seconds);
        assert_eq!(last.delay_count, stats.delay_count);
        assert_eq!(last.sedentary_count, stats.sedentary_count);

        assert_eq!(db.app_decision("us.zoom.xos"), None);
        db.set_app_decision("us.zoom.xos", true);
        assert_eq!(db.app_decision("us.zoom.xos"), Some(true));
        db.set_app_decision("us.zoom.xos", false);
        assert_eq!(db.app_decision("us.zoom.xos"), Some(false));

        let _ = std::fs::remove_dir_all(dir);
    }
}

pub mod anyhow_lite {
    use std::fmt;

    #[derive(Debug)]
    pub struct Error(String);

    impl fmt::Display for Error {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    impl std::error::Error for Error {}

    impl From<std::io::Error> for Error {
        fn from(value: std::io::Error) -> Self {
            Error(value.to_string())
        }
    }

    impl From<rusqlite::Error> for Error {
        fn from(value: rusqlite::Error) -> Self {
            Error(value.to_string())
        }
    }

    pub type Result<T> = std::result::Result<T, Error>;
}

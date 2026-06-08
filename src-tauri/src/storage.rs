use std::{fs::create_dir_all, path::Path, sync::Mutex};

use chrono::Utc;
use rusqlite::{params, Connection};
use tauri::{App, Manager, State};

use crate::domain::{
    seed_followups, FollowUpContextCapsule, FollowUpState, FollowUpViewModel, ManualFollowUpInput,
    PrivacyMode,
};

pub struct StorageState {
    conn: Mutex<Connection>,
}

pub fn setup_storage(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let app_dir = app.path().app_config_dir()?;
    create_dir_all(&app_dir)?;
    let db_path = app_dir.join("agentrail.sqlite3");
    let conn = open_database(&db_path)?;
    app.manage(StorageState {
        conn: Mutex::new(conn),
    });
    Ok(())
}

#[tauri::command]
pub fn list_followups(
    state: State<'_, StorageState>,
    privacy_mode: Option<PrivacyMode>,
) -> Result<Vec<FollowUpViewModel>, String> {
    let conn = state.conn.lock().map_err(|error| error.to_string())?;
    load_followup_view_models(&conn, privacy_mode)
}

#[tauri::command]
pub fn create_manual_followup(
    state: State<'_, StorageState>,
    input: ManualFollowUpInput,
    privacy_mode: Option<PrivacyMode>,
) -> Result<Vec<FollowUpViewModel>, String> {
    let conn = state.conn.lock().map_err(|error| error.to_string())?;
    let followup = FollowUpContextCapsule::manual(input);
    upsert_followup(&conn, &followup)?;
    load_followup_view_models(&conn, privacy_mode)
}

#[tauri::command]
pub fn toggle_checklist_item(
    state: State<'_, StorageState>,
    followup_id: String,
    item_id: String,
    privacy_mode: Option<PrivacyMode>,
) -> Result<Vec<FollowUpViewModel>, String> {
    let conn = state.conn.lock().map_err(|error| error.to_string())?;
    let mut followup = load_followup(&conn, &followup_id)?;
    let mut changed = false;

    for item in &mut followup.items {
        if item.id == item_id {
            item.completed = !item.completed;
            changed = true;
            break;
        }
    }

    if !changed {
        return Err(format!("Checklist item not found: {item_id}"));
    }

    followup.updated_at = Utc::now().to_rfc3339();
    upsert_followup(&conn, &followup)?;
    load_followup_view_models(&conn, privacy_mode)
}

#[tauri::command]
pub fn set_followup_status(
    state: State<'_, StorageState>,
    followup_id: String,
    status: FollowUpState,
    privacy_mode: Option<PrivacyMode>,
) -> Result<Vec<FollowUpViewModel>, String> {
    let conn = state.conn.lock().map_err(|error| error.to_string())?;
    let mut followup = load_followup(&conn, &followup_id)?;
    followup.status = status;
    followup.updated_at = Utc::now().to_rfc3339();
    upsert_followup(&conn, &followup)?;
    load_followup_view_models(&conn, privacy_mode)
}

fn open_database(path: &Path) -> Result<Connection, String> {
    let conn = Connection::open(path).map_err(|error| error.to_string())?;
    migrate(&conn)?;
    seed_if_empty(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS followups (
            id TEXT PRIMARY KEY NOT NULL,
            status TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            payload_json TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_followups_status ON followups(status);
        CREATE INDEX IF NOT EXISTS idx_followups_updated_at ON followups(updated_at);
        ",
    )
    .map_err(|error| error.to_string())
}

fn seed_if_empty(conn: &Connection) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM followups", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;

    if count == 0 {
        for followup in seed_followups() {
            upsert_followup(conn, &followup)?;
        }
    }

    Ok(())
}

fn load_followups(conn: &Connection) -> Result<Vec<FollowUpContextCapsule>, String> {
    let mut statement = conn
        .prepare(
            "
            SELECT payload_json
            FROM followups
            WHERE status NOT IN ('done', 'archived')
            ORDER BY
                CASE status WHEN 'pinned' THEN 0 WHEN 'inbox' THEN 1 ELSE 2 END,
                updated_at DESC
            ",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?;

    let mut followups = Vec::new();
    for row in rows {
        let payload = row.map_err(|error| error.to_string())?;
        followups.push(serde_json::from_str(&payload).map_err(|error| error.to_string())?);
    }

    Ok(followups)
}

fn load_followup_view_models(
    conn: &Connection,
    privacy_mode: Option<PrivacyMode>,
) -> Result<Vec<FollowUpViewModel>, String> {
    let mode = privacy_mode.unwrap_or_default();
    load_followups(conn).map(|followups| {
        followups
            .iter()
            .map(|followup| FollowUpViewModel::from_capsule(followup, mode))
            .collect()
    })
}

fn load_followup(conn: &Connection, id: &str) -> Result<FollowUpContextCapsule, String> {
    let payload: String = conn
        .query_row(
            "SELECT payload_json FROM followups WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;

    serde_json::from_str(&payload).map_err(|error| error.to_string())
}

fn upsert_followup(conn: &Connection, followup: &FollowUpContextCapsule) -> Result<(), String> {
    let payload = serde_json::to_string(followup).map_err(|error| error.to_string())?;
    let status = serde_json::to_value(&followup.status)
        .map_err(|error| error.to_string())?
        .as_str()
        .ok_or_else(|| "status did not serialize to a string".to_string())?
        .to_string();

    conn.execute(
        "
        INSERT INTO followups (id, status, created_at, updated_at, payload_json)
        VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(id) DO UPDATE SET
            status = excluded.status,
            updated_at = excluded.updated_at,
            payload_json = excluded.payload_json
        ",
        params![
            followup.id,
            status,
            followup.created_at,
            followup.updated_at,
            payload
        ],
    )
    .map_err(|error| error.to_string())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_should_seed_and_toggle_checklist_items() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        migrate(&conn).expect("migration");
        seed_if_empty(&conn).expect("seed");

        let first = load_followups(&conn).expect("followups").remove(0);
        let item_id = first.items[0].id.clone();
        let before = first.items[0].completed;
        let mut changed = first;
        changed.items[0].completed = !before;
        upsert_followup(&conn, &changed).expect("update");

        let reloaded = load_followup(&conn, &changed.id).expect("reloaded");
        assert_eq!(reloaded.items[0].completed, !before);
        assert!(!load_followups(&conn).expect("followups").is_empty());
        assert!(!item_id.is_empty());
    }

    #[test]
    fn database_should_return_privacy_safe_view_models() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        migrate(&conn).expect("migration");
        seed_if_empty(&conn).expect("seed");

        let followups = load_followup_view_models(&conn, Some(PrivacyMode::PrivateSummary))
            .expect("view model");

        assert_eq!(followups[0].title, "AgenTrail follow-up");
        assert_eq!(followups[0].project_path, None);
    }
}

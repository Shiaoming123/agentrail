use std::{
    fs::{self, create_dir_all},
    path::{Path, PathBuf},
    sync::Mutex,
};

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::{App, AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::domain::{
    seed_followups, ArtifactKind, FollowUpContextCapsule, FollowUpState, FollowUpViewModel,
    IngestionDropPayload, ManualFollowUpInput, PrivacyMode,
};
use crate::system_shell;

const MAX_INGESTION_FILE_BYTES: u64 = 64 * 1024;
const SCHEMA_VERSION_FOLLOWUP_INDEXES: i64 = 1;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestionImportResult {
    pub imported_count: usize,
    pub deduped_count: usize,
    pub invalid_count: usize,
    pub inbox_dir: String,
    pub processed_dir: String,
    pub invalid_dir: String,
    pub followups: Vec<FollowUpViewModel>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestionWriteResult {
    pub outcome: String,
    pub followup_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestionHealth {
    pub source: String,
    pub status: String,
    pub paused: bool,
    pub pending_drop_count: usize,
    pub last_import_at: Option<String>,
    pub last_imported_count: usize,
    pub last_deduped_count: usize,
    pub last_invalid_count: usize,
    pub last_error: Option<String>,
    pub inbox_dir: String,
    pub processed_dir: String,
    pub invalid_dir: String,
    pub max_file_bytes: u64,
}

#[derive(Clone, Debug, Default)]
struct IngestionImportCounts {
    imported_count: usize,
    deduped_count: usize,
    invalid_count: usize,
}

#[derive(Clone, Debug, Default)]
struct IngestionHealthSnapshot {
    last_import_at: Option<String>,
    last_imported_count: usize,
    last_deduped_count: usize,
    last_invalid_count: usize,
    last_error: Option<String>,
}

struct IngestionDirs {
    inbox: PathBuf,
    processed: PathBuf,
    invalid: PathBuf,
}

pub struct StorageState {
    conn: Mutex<Connection>,
    ingestion_health: Mutex<IngestionHealthSnapshot>,
}

pub fn setup_storage(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let app_dir = app.path().app_config_dir()?;
    create_dir_all(&app_dir)?;
    let db_path = app_dir.join("agentrail.sqlite3");
    let conn = open_database(&db_path)?;
    app.manage(StorageState {
        conn: Mutex::new(conn),
        ingestion_health: Mutex::new(IngestionHealthSnapshot::default()),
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
    validate_status_transition(&followup.status, &status)?;
    followup.status = status;
    followup.updated_at = Utc::now().to_rfc3339();
    upsert_followup(&conn, &followup)?;
    load_followup_view_models(&conn, privacy_mode)
}

#[tauri::command]
pub fn import_ingestion_drops(
    app: AppHandle,
    state: State<'_, StorageState>,
    privacy_mode: Option<PrivacyMode>,
) -> Result<IngestionImportResult, String> {
    if system_shell::ingestion_paused(&app)? {
        return Err("Ingestion is paused".into());
    }

    let dirs = ingestion_dirs(&app)?;
    ensure_ingestion_dirs(&dirs)?;
    let conn = state.conn.lock().map_err(|error| error.to_string())?;
    let counts = match process_ingestion_drops(&conn, &dirs) {
        Ok(counts) => counts,
        Err(error) => {
            record_ingestion_error(&state, error.clone())?;
            return Err(error);
        }
    };
    let followups = load_followup_view_models(&conn, privacy_mode)?;
    record_ingestion_success(&state, &counts)?;

    Ok(IngestionImportResult {
        imported_count: counts.imported_count,
        deduped_count: counts.deduped_count,
        invalid_count: counts.invalid_count,
        inbox_dir: dirs.inbox.to_string_lossy().into_owned(),
        processed_dir: dirs.processed.to_string_lossy().into_owned(),
        invalid_dir: dirs.invalid.to_string_lossy().into_owned(),
        followups,
    })
}

#[tauri::command]
pub fn get_ingestion_health(
    app: AppHandle,
    state: State<'_, StorageState>,
) -> Result<IngestionHealth, String> {
    ingestion_health_for_app(&app, &state)
}

pub fn ingestion_health_for_app(
    app: &AppHandle,
    state: &StorageState,
) -> Result<IngestionHealth, String> {
    let dirs = ingestion_dirs(app)?;
    let paused = system_shell::ingestion_paused(app)?;
    let pending_result =
        ensure_ingestion_dirs(&dirs).and_then(|()| pending_drop_count(&dirs.inbox));

    match pending_result {
        Ok(pending_drop_count) => ingestion_health(state, &dirs, paused, pending_drop_count),
        Err(error) => {
            record_ingestion_error(state, error)?;
            ingestion_health(state, &dirs, paused, 0)
        }
    }
}

pub fn import_ingestion_payload(
    state: &StorageState,
    payload: IngestionDropPayload,
    id_seed: &str,
) -> Result<IngestionWriteResult, String> {
    let conn = state.conn.lock().map_err(|error| error.to_string())?;
    let outcome = match import_ingestion_payload_with_conn(&conn, payload, id_seed) {
        Ok(outcome) => outcome,
        Err(error) => {
            record_ingestion_error(state, error.clone())?;
            return Err(error);
        }
    };

    let mut counts = IngestionImportCounts::default();
    let result = match outcome {
        ImportOutcome::Imported { followup_id } => {
            counts.imported_count = 1;
            IngestionWriteResult {
                outcome: "imported".into(),
                followup_id: Some(followup_id),
            }
        }
        ImportOutcome::Deduped => {
            counts.deduped_count = 1;
            IngestionWriteResult {
                outcome: "deduped".into(),
                followup_id: None,
            }
        }
    };

    record_ingestion_success(state, &counts)?;
    Ok(result)
}

#[tauri::command]
pub fn open_followup_artifact(
    app: AppHandle,
    state: State<'_, StorageState>,
    followup_id: String,
    artifact_id: String,
) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|error| error.to_string())?;
    let followup = load_followup(&conn, &followup_id)?;
    let path = resolve_registered_artifact_path(&followup, &artifact_id)?;
    app.opener()
        .open_path(path.to_string_lossy().to_string(), None::<String>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_followup_url(
    app: AppHandle,
    state: State<'_, StorageState>,
    followup_id: String,
    url_id: String,
) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|error| error.to_string())?;
    let followup = load_followup(&conn, &followup_id)?;
    let url = registered_url(&followup, &url_id)?;
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|error| error.to_string())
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
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            applied_at TEXT NOT NULL
        );
        ",
    )
    .map_err(|error| error.to_string())?;

    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS followups (
            id TEXT PRIMARY KEY NOT NULL,
            source TEXT NOT NULL DEFAULT 'manual',
            source_thread_id TEXT,
            project_path TEXT,
            title TEXT NOT NULL DEFAULT '',
            waiting_on TEXT NOT NULL DEFAULT '',
            sensitivity_level TEXT NOT NULL DEFAULT 'normal',
            ingestion_status TEXT NOT NULL DEFAULT 'received',
            dedupe_key TEXT,
            status TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            payload_json TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_followups_status ON followups(status);
        CREATE INDEX IF NOT EXISTS idx_followups_updated_at ON followups(updated_at);
        ",
    )
    .map_err(|error| error.to_string())?;

    add_column_if_missing(
        conn,
        "followups",
        "source",
        "TEXT NOT NULL DEFAULT 'manual'",
    )?;
    add_column_if_missing(conn, "followups", "source_thread_id", "TEXT")?;
    add_column_if_missing(conn, "followups", "project_path", "TEXT")?;
    add_column_if_missing(conn, "followups", "title", "TEXT NOT NULL DEFAULT ''")?;
    add_column_if_missing(conn, "followups", "waiting_on", "TEXT NOT NULL DEFAULT ''")?;
    add_column_if_missing(
        conn,
        "followups",
        "sensitivity_level",
        "TEXT NOT NULL DEFAULT 'normal'",
    )?;
    add_column_if_missing(
        conn,
        "followups",
        "ingestion_status",
        "TEXT NOT NULL DEFAULT 'received'",
    )?;
    add_column_if_missing(conn, "followups", "dedupe_key", "TEXT")?;

    conn.execute_batch(
        "
        CREATE INDEX IF NOT EXISTS idx_followups_source ON followups(source);
        CREATE INDEX IF NOT EXISTS idx_followups_dedupe_key ON followups(dedupe_key);
        CREATE INDEX IF NOT EXISTS idx_followups_ingestion_status ON followups(ingestion_status);
        ",
    )
    .map_err(|error| error.to_string())?;
    backfill_followup_index_columns(conn)?;
    record_schema_migration(conn, SCHEMA_VERSION_FOLLOWUP_INDEXES)
}

fn add_column_if_missing(
    conn: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<(), String> {
    if column_exists(conn, table, column)? {
        return Ok(());
    }

    conn.execute_batch(&format!(
        "ALTER TABLE {table} ADD COLUMN {column} {definition};"
    ))
    .map_err(|error| error.to_string())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut statement = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| error.to_string())?;

    for row in rows {
        if row.map_err(|error| error.to_string())? == column {
            return Ok(true);
        }
    }

    Ok(false)
}

fn backfill_followup_index_columns(conn: &Connection) -> Result<(), String> {
    let followups = load_all_followups(conn)?;
    for followup in followups {
        update_followup_index_columns(conn, &followup)?;
    }
    Ok(())
}

fn load_all_followups(conn: &Connection) -> Result<Vec<FollowUpContextCapsule>, String> {
    let mut statement = conn
        .prepare("SELECT payload_json FROM followups")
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

fn update_followup_index_columns(
    conn: &Connection,
    followup: &FollowUpContextCapsule,
) -> Result<(), String> {
    conn.execute(
        "
        UPDATE followups
        SET
            source = ?2,
            source_thread_id = ?3,
            project_path = ?4,
            title = ?5,
            waiting_on = ?6,
            sensitivity_level = ?7,
            ingestion_status = ?8,
            dedupe_key = ?9,
            status = ?10,
            created_at = ?11,
            updated_at = ?12
        WHERE id = ?1
        ",
        params![
            followup.id,
            enum_to_db_string(&followup.source)?,
            followup.source_thread_id,
            followup.project_path,
            followup.title,
            followup.waiting_on,
            enum_to_db_string(&followup.sensitivity_level)?,
            enum_to_db_string(&followup.ingestion_status)?,
            followup.dedupe_key,
            enum_to_db_string(&followup.status)?,
            followup.created_at,
            followup.updated_at,
        ],
    )
    .map_err(|error| error.to_string())?;

    Ok(())
}

fn record_schema_migration(conn: &Connection, version: i64) -> Result<(), String> {
    conn.execute(
        "
        INSERT INTO schema_migrations (version, applied_at)
        VALUES (?1, ?2)
        ON CONFLICT(version) DO NOTHING
        ",
        params![version, Utc::now().to_rfc3339()],
    )
    .map_err(|error| error.to_string())?;

    Ok(())
}

fn enum_to_db_string<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_value(value)
        .map_err(|error| error.to_string())?
        .as_str()
        .map(ToString::to_string)
        .ok_or_else(|| "enum did not serialize to a string".to_string())
}

fn validate_status_transition(current: &FollowUpState, next: &FollowUpState) -> Result<(), String> {
    if current == next {
        return Ok(());
    }

    match (current, next) {
        (FollowUpState::Done | FollowUpState::Archived, _) => {
            Err("Closed follow-ups cannot transition to another status".into())
        }
        (_, FollowUpState::Inbox | FollowUpState::Pinned | FollowUpState::Snoozed) => Ok(()),
        (_, FollowUpState::Done | FollowUpState::Archived) => Ok(()),
    }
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
    let status = enum_to_db_string(&followup.status)?;
    let source = enum_to_db_string(&followup.source)?;
    let sensitivity_level = enum_to_db_string(&followup.sensitivity_level)?;
    let ingestion_status = enum_to_db_string(&followup.ingestion_status)?;

    conn.execute(
        "
        INSERT INTO followups (
            id,
            source,
            source_thread_id,
            project_path,
            title,
            waiting_on,
            sensitivity_level,
            ingestion_status,
            dedupe_key,
            status,
            created_at,
            updated_at,
            payload_json
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
        ON CONFLICT(id) DO UPDATE SET
            source = excluded.source,
            source_thread_id = excluded.source_thread_id,
            project_path = excluded.project_path,
            title = excluded.title,
            waiting_on = excluded.waiting_on,
            sensitivity_level = excluded.sensitivity_level,
            ingestion_status = excluded.ingestion_status,
            dedupe_key = excluded.dedupe_key,
            status = excluded.status,
            updated_at = excluded.updated_at,
            payload_json = excluded.payload_json
        ",
        params![
            followup.id,
            source,
            followup.source_thread_id,
            followup.project_path,
            followup.title,
            followup.waiting_on,
            sensitivity_level,
            ingestion_status,
            followup.dedupe_key,
            status,
            followup.created_at,
            followup.updated_at,
            payload
        ],
    )
    .map_err(|error| error.to_string())?;

    Ok(())
}

fn ingestion_dirs(app: &AppHandle) -> Result<IngestionDirs, String> {
    let root = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?
        .join("ingest");

    Ok(IngestionDirs {
        inbox: root.join("inbox"),
        processed: root.join("processed"),
        invalid: root.join("invalid"),
    })
}

fn ensure_ingestion_dirs(dirs: &IngestionDirs) -> Result<(), String> {
    create_dir_all(&dirs.inbox).map_err(|error| error.to_string())?;
    create_dir_all(&dirs.processed).map_err(|error| error.to_string())?;
    create_dir_all(&dirs.invalid).map_err(|error| error.to_string())
}

fn pending_drop_count(inbox: &Path) -> Result<usize, String> {
    let entries = fs::read_dir(inbox)
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;

    Ok(entries
        .iter()
        .filter(|entry| {
            let path = entry.path();
            path.is_file() && path.extension().and_then(|value| value.to_str()) == Some("json")
        })
        .count())
}

fn record_ingestion_success(
    state: &StorageState,
    counts: &IngestionImportCounts,
) -> Result<(), String> {
    let mut health = state
        .ingestion_health
        .lock()
        .map_err(|error| error.to_string())?;
    health.last_import_at = Some(Utc::now().to_rfc3339());
    health.last_imported_count = counts.imported_count;
    health.last_deduped_count = counts.deduped_count;
    health.last_invalid_count = counts.invalid_count;
    health.last_error = None;
    Ok(())
}

fn record_ingestion_error(state: &StorageState, error: String) -> Result<(), String> {
    let mut health = state
        .ingestion_health
        .lock()
        .map_err(|lock_error| lock_error.to_string())?;
    health.last_error = Some(error);
    Ok(())
}

fn ingestion_health(
    state: &StorageState,
    dirs: &IngestionDirs,
    paused: bool,
    pending_drop_count: usize,
) -> Result<IngestionHealth, String> {
    let health = state
        .ingestion_health
        .lock()
        .map_err(|error| error.to_string())?
        .clone();

    Ok(health.into_health(dirs, paused, pending_drop_count))
}

impl IngestionHealthSnapshot {
    fn into_health(
        self,
        dirs: &IngestionDirs,
        paused: bool,
        pending_drop_count: usize,
    ) -> IngestionHealth {
        let status = if paused {
            "paused"
        } else if self.last_error.is_some() {
            "error"
        } else {
            "ready"
        };

        IngestionHealth {
            source: "file_drop".into(),
            status: status.into(),
            paused,
            pending_drop_count,
            last_import_at: self.last_import_at,
            last_imported_count: self.last_imported_count,
            last_deduped_count: self.last_deduped_count,
            last_invalid_count: self.last_invalid_count,
            last_error: self.last_error,
            inbox_dir: dirs.inbox.to_string_lossy().into_owned(),
            processed_dir: dirs.processed.to_string_lossy().into_owned(),
            invalid_dir: dirs.invalid.to_string_lossy().into_owned(),
            max_file_bytes: MAX_INGESTION_FILE_BYTES,
        }
    }
}

fn process_ingestion_drops(
    conn: &Connection,
    dirs: &IngestionDirs,
) -> Result<IngestionImportCounts, String> {
    let mut counts = IngestionImportCounts::default();
    let mut entries = fs::read_dir(&dirs.inbox)
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;

    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }

        if entry.metadata().map_err(|error| error.to_string())?.len() > MAX_INGESTION_FILE_BYTES {
            counts.invalid_count += 1;
            move_drop_file(&path, &dirs.invalid)?;
            continue;
        }

        match import_ingestion_file(conn, &path) {
            Ok(ImportOutcome::Imported { .. }) => {
                counts.imported_count += 1;
                move_drop_file(&path, &dirs.processed)?;
            }
            Ok(ImportOutcome::Deduped) => {
                counts.deduped_count += 1;
                move_drop_file(&path, &dirs.processed)?;
            }
            Err(_) => {
                counts.invalid_count += 1;
                move_drop_file(&path, &dirs.invalid)?;
            }
        }
    }

    Ok(counts)
}

enum ImportOutcome {
    Imported { followup_id: String },
    Deduped,
}

fn import_ingestion_file(conn: &Connection, path: &Path) -> Result<ImportOutcome, String> {
    let content = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let payload: IngestionDropPayload =
        serde_json::from_str(&content).map_err(|error| error.to_string())?;
    let id_seed = payload
        .dedupe_key
        .as_deref()
        .or_else(|| path.file_stem().and_then(|value| value.to_str()))
        .unwrap_or("drop")
        .to_string();
    import_ingestion_payload_with_conn(conn, payload, &id_seed)
}

fn import_ingestion_payload_with_conn(
    conn: &Connection,
    payload: IngestionDropPayload,
    id_seed: &str,
) -> Result<ImportOutcome, String> {
    let followup = FollowUpContextCapsule::from_ingestion_drop(payload, id_seed)?;

    if let Some(dedupe_key) = &followup.dedupe_key {
        if dedupe_key_exists(conn, dedupe_key)? {
            return Ok(ImportOutcome::Deduped);
        }
    }

    let followup_id = followup.id.clone();
    upsert_followup(conn, &followup)?;
    Ok(ImportOutcome::Imported { followup_id })
}

fn dedupe_key_exists(conn: &Connection, dedupe_key: &str) -> Result<bool, String> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM followups WHERE dedupe_key = ?1",
            params![dedupe_key],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;

    Ok(count > 0)
}

fn move_drop_file(path: &Path, target_dir: &Path) -> Result<(), String> {
    create_dir_all(target_dir).map_err(|error| error.to_string())?;
    let file_name = path
        .file_name()
        .ok_or_else(|| "drop file has no file name".to_string())?;
    let target = target_dir.join(format!(
        "{}-{}",
        Utc::now().timestamp_millis(),
        file_name.to_string_lossy()
    ));

    fs::rename(path, target).map_err(|error| error.to_string())
}

fn resolve_registered_artifact_path(
    followup: &FollowUpContextCapsule,
    artifact_id: &str,
) -> Result<PathBuf, String> {
    let artifact = followup
        .artifact_paths
        .iter()
        .find(|artifact| artifact.id == artifact_id)
        .ok_or_else(|| format!("Artifact not registered on follow-up: {artifact_id}"))?;

    let raw_path = Path::new(&artifact.path);
    let path = if raw_path.is_absolute() {
        raw_path.to_path_buf()
    } else {
        let project_path = followup
            .project_path
            .as_ref()
            .ok_or_else(|| "Relative artifact paths require projectPath".to_string())?;
        Path::new(project_path).join(raw_path)
    };

    let canonical = path.canonicalize().map_err(|error| error.to_string())?;

    if let Some(project_path) = &followup.project_path {
        let project_root = Path::new(project_path)
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if !canonical.starts_with(&project_root) {
            return Err("Artifact path escapes projectPath".into());
        }
    }

    match artifact.kind {
        ArtifactKind::File if !canonical.is_file() => {
            Err("Registered artifact is not a file".into())
        }
        ArtifactKind::Directory if !canonical.is_dir() => {
            Err("Registered artifact is not a directory".into())
        }
        _ => Ok(canonical),
    }
}

fn registered_url(followup: &FollowUpContextCapsule, url_id: &str) -> Result<String, String> {
    let url = followup
        .urls
        .iter()
        .find(|url| url.id == url_id)
        .ok_or_else(|| format!("URL not registered on follow-up: {url_id}"))?;

    if !url.url.starts_with("http://") && !url.url.starts_with("https://") {
        return Err("Registered URL must start with http:// or https://".into());
    }

    Ok(url.url.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ArtifactRef, ChecklistItem, SensitivityLevel, SourceKind, UrlRef};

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

    #[test]
    fn migration_should_backfill_index_columns_from_existing_payload_json() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute_batch(
            "
            CREATE TABLE followups (
                id TEXT PRIMARY KEY NOT NULL,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                payload_json TEXT NOT NULL
            );
            ",
        )
        .expect("old schema");

        let mut followup = test_followup_with_artifact(
            &temp_project_dir("migration-backfill"),
            ArtifactRef {
                id: "artifact-empty".into(),
                path: "README.md".into(),
                kind: ArtifactKind::File,
            },
        );
        followup.id = "followup-migration-backfill".into();
        followup.source = SourceKind::Cron;
        followup.title = "Backfill indexed title".into();
        followup.waiting_on = "Backfill indexed waiting reason".into();
        followup.dedupe_key = Some("migration-backfill-key".into());
        let payload = serde_json::to_string(&followup).expect("payload");
        conn.execute(
            "
            INSERT INTO followups (id, status, created_at, updated_at, payload_json)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ",
            params![
                followup.id,
                enum_to_db_string(&followup.status).expect("status"),
                followup.created_at,
                followup.updated_at,
                payload
            ],
        )
        .expect("old row");

        migrate(&conn).expect("migration");

        let indexed: (String, String, String) = conn
            .query_row(
                "
                SELECT source, title, dedupe_key
                FROM followups
                WHERE id = 'followup-migration-backfill'
                ",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("indexed row");
        let migration_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version = ?1",
                params![SCHEMA_VERSION_FOLLOWUP_INDEXES],
                |row| row.get(0),
            )
            .expect("migration record");

        assert_eq!(
            indexed,
            (
                "cron".into(),
                "Backfill indexed title".into(),
                "migration-backfill-key".into()
            )
        );
        assert_eq!(migration_count, 1);
        assert!(dedupe_key_exists(&conn, "migration-backfill-key").expect("dedupe query"));
    }

    #[test]
    fn status_transition_should_reject_reopening_closed_followups() {
        assert!(validate_status_transition(&FollowUpState::Inbox, &FollowUpState::Done).is_ok());
        assert!(validate_status_transition(&FollowUpState::Done, &FollowUpState::Done).is_ok());

        let error = validate_status_transition(&FollowUpState::Done, &FollowUpState::Inbox)
            .expect_err("closed follow-up cannot reopen");

        assert!(error.contains("Closed follow-ups"));
    }

    #[test]
    fn ingestion_drop_should_import_and_dedupe_json_files() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        migrate(&conn).expect("migration");
        let dirs = temp_ingestion_dirs("import-and-dedupe");
        ensure_ingestion_dirs(&dirs).expect("dirs");
        fs::write(
            dirs.inbox.join("one.json"),
            r#"{
              "source": "cron",
              "title": "Read imported summary",
              "waitingOn": "Waiting on you · imported",
              "items": ["Review import"],
              "dedupeKey": "imported-summary"
            }"#,
        )
        .expect("write import");
        fs::write(
            dirs.inbox.join("two.json"),
            r#"{
              "source": "cron",
              "title": "Read imported summary duplicate",
              "waitingOn": "Waiting on you · imported",
              "dedupeKey": "imported-summary"
            }"#,
        )
        .expect("write duplicate");

        let counts = process_ingestion_drops(&conn, &dirs).expect("process");
        let followups = load_followups(&conn).expect("followups");

        assert_eq!(counts.imported_count, 1);
        assert_eq!(counts.deduped_count, 1);
        assert_eq!(followups.len(), 1);
        assert_eq!(followups[0].dedupe_key.as_deref(), Some("imported-summary"));
    }

    #[test]
    fn ingestion_drop_should_move_invalid_files() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        migrate(&conn).expect("migration");
        let dirs = temp_ingestion_dirs("invalid-file");
        ensure_ingestion_dirs(&dirs).expect("dirs");
        fs::write(dirs.inbox.join("bad.json"), r#"{"title": ""}"#).expect("write invalid");

        let counts = process_ingestion_drops(&conn, &dirs).expect("process");

        assert_eq!(counts.invalid_count, 1);
        assert_eq!(
            fs::read_dir(&dirs.invalid)
                .expect("invalid dir")
                .filter_map(Result::ok)
                .count(),
            1
        );
    }

    #[test]
    fn pending_drop_count_should_only_count_json_files() {
        let dirs = temp_ingestion_dirs("pending-count");
        ensure_ingestion_dirs(&dirs).expect("dirs");
        fs::write(dirs.inbox.join("one.json"), "{}").expect("json");
        fs::write(dirs.inbox.join("notes.txt"), "ignore").expect("txt");
        create_dir_all(dirs.inbox.join("nested.json")).expect("directory");

        let count = pending_drop_count(&dirs.inbox).expect("pending count");

        assert_eq!(count, 1);
    }

    #[test]
    fn ingestion_health_should_surface_ready_error_and_paused_states() {
        let dirs = temp_ingestion_dirs("health-state");
        let ready = IngestionHealthSnapshot {
            last_import_at: Some("2026-06-08T10:00:00Z".into()),
            last_imported_count: 2,
            last_deduped_count: 1,
            last_invalid_count: 0,
            last_error: None,
        }
        .into_health(&dirs, false, 3);

        let error = IngestionHealthSnapshot {
            last_error: Some("cannot read inbox".into()),
            ..IngestionHealthSnapshot::default()
        }
        .into_health(&dirs, false, 0);

        let paused = IngestionHealthSnapshot {
            last_error: Some("old error".into()),
            ..IngestionHealthSnapshot::default()
        }
        .into_health(&dirs, true, 0);

        assert_eq!(ready.status, "ready");
        assert_eq!(ready.pending_drop_count, 3);
        assert_eq!(ready.last_imported_count, 2);
        assert_eq!(error.status, "error");
        assert_eq!(error.last_error.as_deref(), Some("cannot read inbox"));
        assert_eq!(paused.status, "paused");
    }

    #[test]
    fn artifact_path_should_resolve_registered_file_inside_project() {
        let project_root = temp_project_dir("artifact-inside");
        let file_path = project_root.join("README.md");
        fs::write(&file_path, "example").expect("artifact file");
        let followup = test_followup_with_artifact(
            &project_root,
            ArtifactRef {
                id: "artifact-readme".into(),
                path: "README.md".into(),
                kind: ArtifactKind::File,
            },
        );

        let resolved =
            resolve_registered_artifact_path(&followup, "artifact-readme").expect("resolved");

        assert_eq!(resolved, file_path.canonicalize().expect("canonical file"));
    }

    #[test]
    fn artifact_path_should_reject_paths_that_escape_project_root() {
        let project_root = temp_project_dir("artifact-escape");
        let outside_root = temp_project_dir("artifact-outside");
        let outside_file = outside_root.join("secret.txt");
        fs::write(&outside_file, "secret").expect("outside file");
        let followup = test_followup_with_artifact(
            &project_root,
            ArtifactRef {
                id: "artifact-secret".into(),
                path: outside_file.to_string_lossy().into_owned(),
                kind: ArtifactKind::File,
            },
        );

        let error = resolve_registered_artifact_path(&followup, "artifact-secret")
            .expect_err("escape rejected");

        assert!(error.contains("escapes"));
    }

    #[test]
    fn registered_url_should_reject_non_http_schemes() {
        let mut followup = test_followup_with_artifact(
            &temp_project_dir("url-scheme"),
            ArtifactRef {
                id: "artifact-empty".into(),
                path: "missing.md".into(),
                kind: ArtifactKind::File,
            },
        );
        followup.urls = vec![UrlRef {
            id: "url-private".into(),
            url: "file:///tmp/private.txt".into(),
            label: None,
        }];

        let error = registered_url(&followup, "url-private").expect_err("url rejected");

        assert!(error.contains("http:// or https://"));
    }

    fn temp_ingestion_dirs(name: &str) -> IngestionDirs {
        let root = std::env::temp_dir().join(format!(
            "agentrail-{name}-{}",
            Utc::now().timestamp_millis()
        ));
        IngestionDirs {
            inbox: root.join("inbox"),
            processed: root.join("processed"),
            invalid: root.join("invalid"),
        }
    }

    fn temp_project_dir(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "agentrail-{name}-{}",
            Utc::now().timestamp_millis()
        ));
        create_dir_all(&root).expect("project dir");
        root
    }

    fn test_followup_with_artifact(
        project_root: &Path,
        artifact: ArtifactRef,
    ) -> FollowUpContextCapsule {
        FollowUpContextCapsule {
            id: "followup-artifact-test".into(),
            source: SourceKind::Manual,
            source_thread_id: None,
            project_path: Some(project_root.to_string_lossy().into_owned()),
            title: "Artifact test".into(),
            summary: "Artifact test".into(),
            last_agent_action: "Created artifact".into(),
            waiting_on: "Open artifact".into(),
            items: vec![ChecklistItem {
                id: "check-artifact".into(),
                text: "Open artifact".into(),
                completed: false,
            }],
            artifact_paths: vec![artifact],
            urls: Vec::new(),
            resume_prompt: "Resume artifact test".into(),
            sensitivity_level: SensitivityLevel::Normal,
            ingestion_status: crate::domain::IngestionStatus::Received,
            dedupe_key: None,
            status: FollowUpState::Inbox,
            created_at: Utc::now().to_rfc3339(),
            updated_at: Utc::now().to_rfc3339(),
        }
    }
}

//! Tasks — kanal kerja Muse AI. Brief dibuat di sini (dan di-mirror ke
//! `worker/inbox/<user>/<task-id>/brief.md`); Muse mengerjakan lalu menandai
//! selesai lewat API (dipakai `worker/scripts/task.py`).

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::store::now;

pub const TASK_STATUSES: &[&str] = &["pending", "in_progress", "done", "failed"];
pub const TASK_KINDS: &[&str] = &["content", "publish", "analytics", "affiliate", "other"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub user_id: String,
    pub kind: String,
    pub title: String,
    pub brief: String,
    pub status: String,
    pub content_id: Option<String>,
    pub result: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub workspace_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TaskInput {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub brief: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub content_id: Option<String>,
    #[serde(default)]
    pub workspace_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TaskCompleteInput {
    pub status: String, // done | failed
    #[serde(default)]
    pub result: String,
}

const TASK_COLS: &str =
    "id, user_id, kind, title, brief, status, content_id, result, created_at, updated_at, workspace_id";

fn row_to_task(row: &Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        user_id: row.get(1)?,
        kind: row.get(2)?,
        title: row.get(3)?,
        brief: row.get(4)?,
        status: row.get(5)?,
        content_id: row.get(6)?,
        result: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        workspace_id: row.get(10)?,
    })
}

pub fn list_tasks(
    conn: &Connection,
    user_id: &str,
    status: Option<&str>,
    kind: Option<&str>,
    workspace_id: Option<&str>,
) -> rusqlite::Result<Vec<Task>> {
    let sql = format!(
        "SELECT {TASK_COLS} FROM tasks
         WHERE user_id = ?1 AND (?2 IS NULL OR status = ?2) AND (?3 IS NULL OR kind = ?3)
           AND (?4 IS NULL OR workspace_id = ?4)
         ORDER BY created_at DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![user_id, status, kind, workspace_id], row_to_task)?;
    rows.collect()
}

pub fn get_task(conn: &Connection, user_id: &str, id: &str) -> rusqlite::Result<Option<Task>> {
    let sql = format!("SELECT {TASK_COLS} FROM tasks WHERE id = ?1 AND user_id = ?2");
    conn.query_row(&sql, params![id, user_id], row_to_task).optional()
}

pub fn create_task(
    conn: &Connection,
    user_id: &str,
    input: &TaskInput,
) -> Result<Task, ApiError> {
    let kind = input.kind.clone().unwrap_or_else(|| "other".to_string());
    if !TASK_KINDS.contains(&kind.as_str()) {
        return Err(ApiError::BadRequest(format!(
            "kind tidak dikenal: {kind} (pilihan: {})",
            TASK_KINDS.join(", ")
        )));
    }
    let ts = now();
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO tasks (id, user_id, workspace_id, kind, title, brief, status, content_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![
            id,
            user_id,
            input.workspace_id.clone().unwrap_or_default(),
            kind,
            input.title.clone().unwrap_or_default(),
            input.brief.clone().unwrap_or_default(),
            input.status.clone().unwrap_or_else(|| "pending".into()),
            input.content_id,
            ts
        ],
    )?;
    get_task(conn, user_id, &id)?.ok_or_else(|| ApiError::Internal("task baru tidak ditemukan".into()))
}

/// Update parsial: field yang `None` tidak diubah.
pub fn update_task(
    conn: &Connection,
    user_id: &str,
    id: &str,
    input: &TaskInput,
) -> rusqlite::Result<Option<Task>> {
    let n = conn.execute(
        "UPDATE tasks SET kind=COALESCE(?3, kind), title=COALESCE(?4, title),
            brief=COALESCE(?5, brief),
            status=COALESCE(?6, status),
            content_id=COALESCE(?7, content_id),
            updated_at=?8
         WHERE id=?1 AND user_id=?2",
        params![
            id,
            user_id,
            input.kind,
            input.title,
            input.brief,
            input.status,
            input.content_id,
            now()
        ],
    )?;
    if n == 0 {
        return Ok(None);
    }
    get_task(conn, user_id, id)
}

/// Tandai task selesai. Untuk task `publish`, status konten terkait ikut berubah
/// menjadi `published` (sukses, dengan external_id dari result JSON) atau `failed`.
pub fn complete_task(
    conn: &Connection,
    user_id: &str,
    id: &str,
    input: &TaskCompleteInput,
) -> Result<Option<Task>, ApiError> {
    if input.status != "done" && input.status != "failed" {
        return Err(ApiError::BadRequest(
            "status penyelesaian harus 'done' atau 'failed'".into(),
        ));
    }
    let task = get_task(conn, user_id, id)?
        .ok_or_else(|| ApiError::NotFound("task tidak ditemukan".into()))?;
    let ts = now();
    conn.execute(
        "UPDATE tasks SET status=?3, result=?4, updated_at=?5 WHERE id=?1 AND user_id=?2",
        params![id, user_id, input.status, input.result, ts],
    )?;

    if task.kind == "publish"
        && let Some(content_id) = &task.content_id {
            if input.status == "done" {
                // external_id opsional dari result JSON {"external_id": "..."}
                let external = serde_json::from_str::<serde_json::Value>(&input.result)
                    .ok()
                    .and_then(|v| v.get("external_id").and_then(|s| s.as_str()).map(str::to_owned));
                conn.execute(
                    "UPDATE content SET status='published', published_at=COALESCE(published_at, ?3),
                        external_id=COALESCE(?4, external_id), updated_at=?3
                     WHERE id=?1 AND user_id=?2",
                    params![content_id, user_id, ts, external],
                )?;
            } else {
                conn.execute(
                    "UPDATE content SET status='failed', updated_at=?3 WHERE id=?1 AND user_id=?2",
                    params![content_id, user_id, ts],
                )?;
            }
        }
    get_task(conn, user_id, id).map_err(ApiError::from)
}

/// Cari task publish yang masih terbuka untuk konten ini (idempotensi scheduler).
pub fn open_publish_task(
    conn: &Connection,
    user_id: &str,
    content_id: &str,
) -> rusqlite::Result<Option<Task>> {
    let sql = format!(
        "SELECT {TASK_COLS} FROM tasks
         WHERE user_id = ?1 AND content_id = ?2 AND kind = 'publish'
           AND status IN ('pending', 'in_progress')
         LIMIT 1"
    );
    conn.query_row(&sql, params![user_id, content_id], row_to_task)
        .optional()
}

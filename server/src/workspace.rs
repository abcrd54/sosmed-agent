//! Workspace = "project" (brand/klien) milik user. 1 user bisa punya banyak.
//! UI menyebutnya "Project"; backend "workspace" (hindari bentrok papan MVO).
//! Menggeneralisasi `profile` (template → role & skill) agar banyak per user.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::profile::{self, Role, Skill, PLATFORMS, TEMPLATES};
use crate::store::now;

#[derive(Debug, Clone, Serialize)]
pub struct Workspace {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub templates: Vec<String>,
    pub platforms: Vec<String>,
    pub roles: Vec<Role>,
    pub skills: Vec<Skill>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkspaceInput {
    pub name: String,
    pub templates: Vec<String>,
    #[serde(default)]
    pub platforms: Vec<String>,
}

const WS_COLS: &str =
    "id, user_id, name, templates, platforms, roles_json, skills_json, created_at, updated_at";

fn row_to_workspace(row: &rusqlite::Row) -> rusqlite::Result<Workspace> {
    let templates: String = row.get(3)?;
    let platforms: String = row.get(4)?;
    let roles: String = row.get(5)?;
    let skills: String = row.get(6)?;
    Ok(Workspace {
        id: row.get(0)?,
        user_id: row.get(1)?,
        name: row.get(2)?,
        templates: serde_json::from_str(&templates).unwrap_or_default(),
        platforms: serde_json::from_str(&platforms).unwrap_or_default(),
        roles: serde_json::from_str(&roles).unwrap_or_default(),
        skills: serde_json::from_str(&skills).unwrap_or_default(),
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

pub fn list_workspaces(conn: &Connection, user_id: &str) -> rusqlite::Result<Vec<Workspace>> {
    let sql = format!(
        "SELECT {WS_COLS} FROM workspaces
         WHERE user_id = ?1 AND archived_at IS NULL ORDER BY created_at"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![user_id], row_to_workspace)?;
    rows.collect()
}

pub fn get_workspace(
    conn: &Connection,
    user_id: &str,
    id: &str,
) -> rusqlite::Result<Option<Workspace>> {
    let sql = format!(
        "SELECT {WS_COLS} FROM workspaces WHERE id = ?1 AND user_id = ?2 AND archived_at IS NULL"
    );
    conn.query_row(&sql, params![id, user_id], row_to_workspace).optional()
}

/// Latest workspace milik user (untuk fallback project aktif).
pub fn latest_workspace_id(conn: &Connection, user_id: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT id FROM workspaces WHERE user_id = ?1 AND archived_at IS NULL
         ORDER BY created_at DESC LIMIT 1",
        params![user_id],
        |r| r.get(0),
    )
    .optional()
}

fn validate(input: &WorkspaceInput) -> Result<(), ApiError> {
    if input.name.trim().is_empty() {
        return Err(ApiError::BadRequest("nama project wajib diisi".into()));
    }
    if input.templates.is_empty() {
        return Err(ApiError::BadRequest("pilih minimal satu template".into()));
    }
    for t in &input.templates {
        if !TEMPLATES.iter().any(|(id, _, _)| id == t) {
            return Err(ApiError::BadRequest(format!(
                "template tidak dikenal: {t} (pilihan: brand, affiliate, creator)"
            )));
        }
    }
    if input.platforms.is_empty() {
        return Err(ApiError::BadRequest("pilih minimal satu platform sosmed".into()));
    }
    for p in &input.platforms {
        if !PLATFORMS.contains(&p.as_str()) {
            return Err(ApiError::BadRequest(format!("platform tidak dikenal: {p}")));
        }
    }
    Ok(())
}

pub fn create_workspace(
    conn: &Connection,
    user_id: &str,
    input: &WorkspaceInput,
) -> Result<Workspace, ApiError> {
    validate(input)?;
    let (roles, skills) = profile::derive_for_templates(&input.templates);
    let ts = now();
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO workspaces (id, user_id, name, templates, platforms, roles_json, skills_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![
            id,
            user_id,
            input.name.trim(),
            serde_json::to_string(&input.templates).unwrap_or_default(),
            serde_json::to_string(&input.platforms).unwrap_or_default(),
            serde_json::to_string(&roles).unwrap_or_default(),
            serde_json::to_string(&skills).unwrap_or_default(),
            ts
        ],
    )?;
    get_workspace(conn, user_id, &id)?
        .ok_or_else(|| ApiError::Internal("workspace baru tidak ditemukan".into()))
}

pub fn update_workspace(
    conn: &Connection,
    user_id: &str,
    id: &str,
    input: &WorkspaceInput,
) -> Result<Option<Workspace>, ApiError> {
    validate(input)?;
    let (roles, skills) = profile::derive_for_templates(&input.templates);
    let n = conn.execute(
        "UPDATE workspaces SET name=?3, templates=?4, platforms=?5, roles_json=?6, skills_json=?7, updated_at=?8
         WHERE id=?1 AND user_id=?2 AND archived_at IS NULL",
        params![
            id,
            user_id,
            input.name.trim(),
            serde_json::to_string(&input.templates).unwrap_or_default(),
            serde_json::to_string(&input.platforms).unwrap_or_default(),
            serde_json::to_string(&roles).unwrap_or_default(),
            serde_json::to_string(&skills).unwrap_or_default(),
            now()
        ],
    )?;
    if n == 0 {
        return Ok(None);
    }
    Ok(get_workspace(conn, user_id, id)?)
}

pub fn archive_workspace(conn: &Connection, user_id: &str, id: &str) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE workspaces SET archived_at=?3 WHERE id=?1 AND user_id=?2 AND archived_at IS NULL",
        params![id, user_id, now()],
    )? > 0)
}

/// Role efektif workspace (dari templates); fallback default bila kosong.
pub fn workspace_roles(conn: &Connection, workspace_id: &str) -> Result<Vec<Role>, ApiError> {
    let roles: Option<String> = conn
        .query_row(
            "SELECT roles_json FROM workspaces WHERE id = ?1",
            params![workspace_id],
            |r| r.get(0),
        )
        .optional()?;
    match roles {
        Some(j) => {
            let v: Vec<Role> = serde_json::from_str(&j).unwrap_or_default();
            if v.is_empty() { Ok(profile::default_roles()) } else { Ok(v) }
        }
        None => Ok(profile::default_roles()),
    }
}

/// Nama workspace (untuk brief Muse / vo-config). Kosong bila tak ada.
pub fn workspace_name(conn: &Connection, workspace_id: &str) -> Option<String> {
    conn.query_row(
        "SELECT name FROM workspaces WHERE id = ?1",
        params![workspace_id],
        |r| r.get(0),
    )
    .optional()
    .ok()
    .flatten()
}

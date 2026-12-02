//! API `/api/workspaces` — "project" (brand/klien) per user. Cookie-only
//! (`AuthUser`): Muse/agent token tidak mengelola project. Project aktif
//! disimpan di sesi browser.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, patch, post};
use axum::{Json, Router};

use super::AppState;
use crate::auth::{self, AuthUser, SESSION_COOKIE};
use crate::error::{ok, ApiError};
use crate::workspace::{self, WorkspaceInput};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/active", get(active))
        .route("/{id}", patch(update).delete(archive))
        .route("/{id}/activate", post(activate))
}

async fn list(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let db = state.db();
    Ok(ok(workspace::list_workspaces(&db, &user.id)?))
}

async fn create(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<WorkspaceInput>,
) -> Result<Response, ApiError> {
    let db = state.db();
    let ws = workspace::create_workspace(&db, &user.id, &input)?;
    // Project baru langsung jadi aktif di sesi ini.
    if let Some(token) = auth::cookie_value(&headers, SESSION_COOKIE) {
        let _ = auth::set_active_workspace(&db, token, &ws.id);
    }
    tracing::info!(user = %user.username, project = %ws.name, "project dibuat");
    Ok(ok(ws))
}

/// Project aktif saat ini (atau yang terbaru sebagai fallback).
async fn active(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let db = state.db();
    let from_session = auth::cookie_value(&headers, SESSION_COOKIE)
        .and_then(|t| auth::session_active_workspace(&db, t))
        .filter(|w| {
            workspace::get_workspace(&db, &user.id, w).ok().flatten().is_some()
        });
    let ws_id = match from_session {
        Some(w) => Some(w),
        None => workspace::latest_workspace_id(&db, &user.id)?,
    };
    match ws_id {
        Some(id) => Ok(ok(workspace::get_workspace(&db, &user.id, &id)?)),
        None => Ok(ok(serde_json::Value::Null)),
    }
}

async fn activate(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let db = state.db();
    if workspace::get_workspace(&db, &user.id, &id)?.is_none() {
        return Err(ApiError::NotFound("project tidak ditemukan".into()));
    }
    if let Some(token) = auth::cookie_value(&headers, SESSION_COOKIE) {
        auth::set_active_workspace(&db, token, &id)?;
    }
    Ok(ok(serde_json::json!({ "active": id })))
}

async fn update(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<WorkspaceInput>,
) -> Result<Response, ApiError> {
    let db = state.db();
    match workspace::update_workspace(&db, &user.id, &id, &input)? {
        Some(w) => Ok(ok(w)),
        None => Err(ApiError::NotFound("project tidak ditemukan".into())),
    }
}

async fn archive(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let db = state.db();
    if workspace::archive_workspace(&db, &user.id, &id)? {
        Ok(ok(serde_json::json!({ "archived": id })))
    } else {
        Err(ApiError::NotFound("project tidak ditemukan".into()))
    }
}

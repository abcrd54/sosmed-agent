use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use super::AppState;
use crate::auth::WorkspaceUser;
use crate::error::{ok, ApiError};
use crate::social;

/// Router `/api/*`. Semua handler (kecuali `/api/auth/*`) memakai extractor
/// `AuthUser` sehingga data selalu ter-scope per user yang login.
pub fn router() -> Router<AppState> {
    Router::new()
        .nest("/auth", super::auth::router())
        .nest("/tasks", super::tasks::router())
        .nest("/assets", super::assets::router())
        .nest("/agent-tokens", super::agent_tokens::router())
        .nest("/workspaces", super::workspaces::router())
        .nest("/profile", super::profile::router())
        .route("/office-config", get(super::office::get_config).post(super::office::save_config))
        .route("/agents", get(super::office::get_roster))
        .route("/license", get(super::office::license))
        .route("/agent-chat/can", get(super::office::agent_chat_can))
        .route("/access/status", get(super::office::access_status))
        .route("/meetings/active", get(super::office::meetings_active))
        .route("/meetings/history", get(super::office::meetings_history))
        .route("/previews", get(super::office::previews))
        .nest("/projects", projects_router())
        .route("/office/chat-sessions", get(super::office::chat_sessions_list))
        .route(
            "/office/chat-sessions/create",
            get(super::office::chat_sessions_noop).post(super::office::chat_sessions_noop),
        )
        .route(
            "/office/chat-sessions/switch",
            get(super::office::chat_sessions_noop).post(super::office::chat_sessions_noop),
        )
        .route(
            "/office/chat-sessions/delete",
            get(super::office::chat_sessions_noop).post(super::office::chat_sessions_noop),
        )
        // Stub dekoratif 204 (tanpa noise 404 di console)
        .route("/openclaw/leftovers", get(super::office::no_content))
        .route("/version/updates", get(super::office::no_content))
        .route("/version/notes", get(super::office::no_content))
        .route("/version", get(super::office::no_content))
        .route("/office-life/state", get(super::office::no_content))
        .route("/office-life/stream", get(super::office::no_content))
        .route("/office/provider-layer", get(super::office::empty_json))
        .route("/agent-providers", get(super::office::no_content))
        .route("/agent-platforms", get(super::office::no_content))
        .route("/session-activity", get(super::office::no_content))
        .route("/hermes/approval/pending", get(super::office::no_content))
        .route("/codex/approval/pending", get(super::office::no_content))
        .route("/claude-code/approval/pending", get(super::office::no_content))
        .route("/accounts", get(list_accounts).post(create_account))
        .route(
            "/accounts/{id}",
            get(get_account).patch(update_account).delete(delete_account),
        )
        .route("/content", get(list_content).post(create_content))
        .route("/content/{id}", get(get_content).patch(update_content))
        .route("/calendar", get(calendar))
        .route("/affiliate/links", get(list_links).post(create_link))
        .route("/affiliate/links/{id}/stats", get(link_stats))
        .route("/conversions", get(list_conversions).post(create_conversion))
        .route("/analytics/summary", get(summary))
}

// ---------- router project (papan board; storage server menyusul) ----------

fn projects_router() -> Router<AppState> {
    Router::new()
        .route("/", get(super::office::projects_empty))
        .route("/scores", get(super::office::project_scores_empty))
        .route("/templates", get(super::office::project_templates_empty))
        .fallback(super::office::project_write_noop)
}

// ---------- accounts ----------

async fn list_accounts(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(social::list_accounts(&db, &workspace_id)?))
}

async fn create_account(
    WorkspaceUser { user, workspace_id }: WorkspaceUser,
    State(state): State<AppState>,
    Json(input): Json<social::AccountInput>,
) -> Result<axum::response::Response, ApiError> {
    if input.platform.is_empty() || input.handle.is_empty() {
        return Err(ApiError::BadRequest("platform dan handle wajib diisi".into()));
    }
    let db = state.db();
    Ok(ok(social::create_account(&db, &user.id, &workspace_id, &input)?))
}

async fn get_account(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    match social::get_account(&db, &workspace_id, &id)? {
        Some(a) => Ok(ok(a)),
        None => Err(ApiError::NotFound("akun tidak ditemukan".into())),
    }
}

async fn update_account(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<social::AccountInput>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    match social::update_account(&db, &workspace_id, &id, &input)? {
        Some(a) => Ok(ok(a)),
        None => Err(ApiError::NotFound("akun tidak ditemukan".into())),
    }
}

async fn delete_account(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    if social::delete_account(&db, &workspace_id, &id)? {
        Ok(ok(serde_json::json!({ "deleted": id })))
    } else {
        Err(ApiError::NotFound("akun tidak ditemukan".into()))
    }
}

// ---------- content ----------

#[derive(Deserialize)]
struct ListContentQuery {
    status: Option<String>,
    account_id: Option<String>,
}

fn validate_content(input: &social::ContentInput) -> Result<(), ApiError> {
    if let Some(status) = &input.status
        && !social::CONTENT_STATUSES.contains(&status.as_str()) {
            return Err(ApiError::BadRequest(format!(
                "status tidak dikenal: {status} (pilihan: {})",
                social::CONTENT_STATUSES.join(", ")
            )));
        }
    if input.account_id.is_empty() {
        return Err(ApiError::BadRequest("account_id wajib diisi".into()));
    }
    Ok(())
}

async fn list_content(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Query(q): Query<ListContentQuery>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(social::list_content(
        &db,
        &workspace_id,
        q.status.as_deref(),
        q.account_id.as_deref(),
    )?))
}

async fn create_content(
    WorkspaceUser { user, workspace_id }: WorkspaceUser,
    State(state): State<AppState>,
    Json(input): Json<social::ContentInput>,
) -> Result<axum::response::Response, ApiError> {
    validate_content(&input)?;
    let db = state.db();
    Ok(ok(social::create_content(&db, &user.id, &workspace_id, &input)?))
}

async fn get_content(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    match social::get_content_ws(&db, &workspace_id, &id)? {
        Some(c) => Ok(ok(c)),
        None => Err(ApiError::NotFound("konten tidak ditemukan".into())),
    }
}

async fn update_content(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<social::ContentInput>,
) -> Result<axum::response::Response, ApiError> {
    validate_content(&input)?;
    let db = state.db();
    match social::update_content(&db, &workspace_id, &id, &input)? {
        Some(c) => Ok(ok(c)),
        None => Err(ApiError::NotFound("konten tidak ditemukan".into())),
    }
}

// ---------- calendar ----------

#[derive(Deserialize)]
struct CalendarQuery {
    from: i64,
    to: i64,
}

async fn calendar(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Query(q): Query<CalendarQuery>,
) -> Result<axum::response::Response, ApiError> {
    if q.from > q.to {
        return Err(ApiError::BadRequest("from harus <= to".into()));
    }
    let db = state.db();
    Ok(ok(social::content_in_range(&db, &workspace_id, q.from, q.to)?))
}

// ---------- affiliate ----------

#[derive(Deserialize)]
struct LinkIdPath {
    id: String,
}

async fn list_links(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(social::list_links(&db, &workspace_id)?))
}

async fn create_link(
    WorkspaceUser { user, workspace_id }: WorkspaceUser,
    State(state): State<AppState>,
    Json(input): Json<social::LinkInput>,
) -> Result<axum::response::Response, ApiError> {
    if input.target_url.is_empty() {
        return Err(ApiError::BadRequest("target_url wajib diisi".into()));
    }
    let db = state.db();
    Ok(ok(social::create_link(&db, &user.id, &workspace_id, &input)?))
}

async fn link_stats(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Path(p): Path<LinkIdPath>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(social::link_stats(&db, &workspace_id, &p.id)?))
}

// ---------- conversions ----------

#[derive(Deserialize)]
struct ListConversionQuery {
    link_id: Option<String>,
}

async fn list_conversions(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    Query(q): Query<ListConversionQuery>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(social::list_conversions(
        &db,
        &workspace_id,
        q.link_id.as_deref(),
    )?))
}

async fn create_conversion(
    WorkspaceUser { user, workspace_id }: WorkspaceUser,
    State(state): State<AppState>,
    Json(input): Json<social::ConversionInput>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(social::create_conversion(&db, &user.id, &workspace_id, &input)?))
}

// ---------- analytics ----------

async fn summary(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(social::analytics_summary(&db, &workspace_id)?))
}

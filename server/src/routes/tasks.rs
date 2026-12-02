//! API tasks — kanal kerja Muse AI (list/create/update/complete).
//! Brief & report di-mirror ke `worker/inbox|outbox/<user>/<task-id>/`.

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use super::AppState;
use crate::auth::AgentOrUser;
use crate::error::{ok, ApiError};
use crate::tasks::{self, TaskCompleteInput, TaskInput};
use crate::worker;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_one).patch(update))
        .route("/{id}/complete", post(complete))
}

#[derive(Deserialize)]
struct ListQuery {
    status: Option<String>,
    kind: Option<String>,
    workspace_id: Option<String>,
}

#[derive(Deserialize)]
struct IdPath {
    id: String,
}

fn validate(input: &TaskInput) -> Result<(), ApiError> {
    if let Some(status) = &input.status
        && !tasks::TASK_STATUSES.contains(&status.as_str()) {
            return Err(ApiError::BadRequest(format!(
                "status tidak dikenal: {status} (pilihan: {})",
                tasks::TASK_STATUSES.join(", ")
            )));
        }
    if let Some(kind) = &input.kind
        && !tasks::TASK_KINDS.contains(&kind.as_str()) {
            return Err(ApiError::BadRequest(format!(
                "kind tidak dikenal: {kind} (pilihan: {})",
                tasks::TASK_KINDS.join(", ")
            )));
        }
    Ok(())
}

async fn list(
    AgentOrUser(user): AgentOrUser,
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(tasks::list_tasks(
        &db,
        &user.id,
        q.status.as_deref(),
        q.kind.as_deref(),
        q.workspace_id.as_deref(),
    )?))
}

async fn create(
    AgentOrUser(user): AgentOrUser,
    State(state): State<AppState>,
    Json(input): Json<TaskInput>,
) -> Result<axum::response::Response, ApiError> {
    validate(&input)?;
    let task = {
        let db = state.db();
        tasks::create_task(&db, &user.id, &input)?
    };
    if let Err(e) = worker::mirror_brief(&state.inner.config.worker_dir, &user.username, &task) {
        tracing::warn!(error = %e, "gagal mirror brief task");
    }
    Ok(ok(task))
}

async fn get_one(
    AgentOrUser(user): AgentOrUser,
    State(state): State<AppState>,
    Path(p): Path<IdPath>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    match tasks::get_task(&db, &user.id, &p.id)? {
        Some(t) => Ok(ok(t)),
        None => Err(ApiError::NotFound("task tidak ditemukan".into())),
    }
}

async fn update(
    AgentOrUser(user): AgentOrUser,
    State(state): State<AppState>,
    Path(p): Path<IdPath>,
    Json(input): Json<TaskInput>,
) -> Result<axum::response::Response, ApiError> {
    validate(&input)?;
    let updated = {
        let db = state.db();
        match tasks::update_task(&db, &user.id, &p.id, &input)? {
            Some(t) => t,
            None => return Err(ApiError::NotFound("task tidak ditemukan".into())),
        }
    };
    if let Err(e) = worker::mirror_brief(&state.inner.config.worker_dir, &user.username, &updated) {
        tracing::warn!(error = %e, "gagal mirror brief task");
    }
    Ok(ok(updated))
}

async fn complete(
    AgentOrUser(user): AgentOrUser,
    State(state): State<AppState>,
    Path(p): Path<IdPath>,
    Json(input): Json<TaskCompleteInput>,
) -> Result<axum::response::Response, ApiError> {
    let done = {
        let db = state.db();
        match tasks::complete_task(&db, &user.id, &p.id, &input)? {
            Some(t) => t,
            None => return Err(ApiError::NotFound("task tidak ditemukan".into())),
        }
    };
    if let Err(e) = worker::mirror_report(&state.inner.config.worker_dir, &user.username, &done) {
        tracing::warn!(error = %e, "gagal mirror report task");
    }
    tracing::info!(task_id = %done.id, status = %done.status, "task diselesaikan");
    Ok(ok(done))
}

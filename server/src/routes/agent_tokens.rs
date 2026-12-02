//! Manajemen agent token (Muse connect) — generate / list / revoke.
//! COOKIE-ONLY (`AuthUser`): hanya user di browser yang boleh kelola token,
//! sehingga agent token tidak bisa dipakai membuat/mencabut token lain (anti-eskalasi).

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use super::AppState;
use crate::auth::{self, AuthUser};
use crate::error::{ok, ApiError};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/revoke", post(revoke))
}

#[derive(Deserialize)]
struct CreateInput {
    #[serde(default)]
    label: String,
}

#[derive(Deserialize)]
struct IdPath {
    id: String,
}

async fn list(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(auth::list_agent_tokens(&db, &user.id)?))
}

async fn create(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Json(input): Json<CreateInput>,
) -> Result<axum::response::Response, ApiError> {
    let label = input.label.trim();
    if label.len() > 64 {
        return Err(ApiError::BadRequest("label maksimal 64 karakter".into()));
    }
    let (meta, raw) = {
        let db = state.db();
        auth::create_agent_token(&db, &user.id, label)?
    };
    tracing::info!(user = %user.username, token_id = %meta.id, "agent token dibuat");
    // `token` mentah HANYA muncul di respons ini — tak bisa dilihat lagi nanti.
    Ok(ok(serde_json::json!({
        "token": raw,
        "info": meta,
    })))
}

async fn revoke(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(p): Path<IdPath>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    if auth::revoke_agent_token(&db, &user.id, &p.id)? {
        Ok(ok(serde_json::json!({ "revoked": p.id })))
    } else {
        Err(ApiError::NotFound("token tidak ditemukan atau sudah dicabut".into()))
    }
}

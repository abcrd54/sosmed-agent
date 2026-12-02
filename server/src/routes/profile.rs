//! API profil onboarding: `GET/POST /api/profile`, katalog template.

use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};

use super::AppState;
use crate::auth::AuthUser;
use crate::error::{ok, ApiError};
use crate::profile::{self, ProfileInput};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(get_profile).post(save_profile))
        .route("/catalog", get(catalog))
}

async fn get_profile(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let db = state.db();
    Ok(ok(profile::get_profile(&db, &user.id)?))
}

async fn save_profile(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Json(input): Json<ProfileInput>,
) -> Result<Response, ApiError> {
    let db = state.db();
    let p = profile::save_profile(&db, &user.id, &input)?;
    tracing::info!(
        user = %user.username,
        templates = ?p.templates,
        roles = p.roles.len(),
        "onboarding profil disimpan"
    );
    Ok(ok(p))
}

async fn catalog() -> Result<Response, ApiError> {
    Ok(ok(profile::catalog()))
}

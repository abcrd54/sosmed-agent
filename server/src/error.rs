use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// Error API — selalu berbentuk `{"ok":false,"error":"..."}` (lihat AGENTS.md).
#[derive(Debug)]
pub enum ApiError {
    Unauthorized(String),
    NotFound(String),
    BadRequest(String),
    Conflict(String),
    TooManyRequests(String),
    Internal(String),
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => ApiError::NotFound("data tidak ditemukan".into()),
            other => ApiError::Internal(other.to_string()),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, msg) = match &self {
            // "auth_required" = kontrak frontend MVO (vo-auth.js redirect ke /login.html)
            ApiError::Unauthorized(m) => {
                tracing::debug!(detail = %m, "unauthorized");
                (StatusCode::UNAUTHORIZED, "auth_required".to_string())
            }
            ApiError::NotFound(m) => (StatusCode::NOT_FOUND, m.clone()),
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, m.clone()),
            ApiError::Conflict(m) => (StatusCode::CONFLICT, m.clone()),
            ApiError::TooManyRequests(m) => (StatusCode::TOO_MANY_REQUESTS, m.clone()),
            ApiError::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m.clone()),
        };
        (status, Json(json!({ "ok": false, "error": msg }))).into_response()
    }
}

/// Balasan sukses standar: `{"ok":true,"result":...}`.
pub fn ok<T: serde::Serialize>(result: T) -> Response {
    Json(json!({ "ok": true, "result": result })).into_response()
}

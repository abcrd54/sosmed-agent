//! Handler endpoint protokol MVO (office canvas). Balasan mengikuti bentuk
//! yang diharapkan frontend MVO — BUKAN envelope `{ok,result}`.

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::header::{CONTENT_TYPE, HeaderName};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

use super::AppState;
use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::office;

fn json_response(value: &serde_json::Value) -> Result<Response, ApiError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|e| ApiError::Internal(format!("serialisasi gagal: {e}")))?;
    let mut resp = Response::new(Body::from(bytes));
    resp.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    Ok(resp)
}

// ---------- /api/office-config ----------

pub async fn get_config(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let (cfg, rev) = {
        let db = state.db();
        office::load_config(&db, &user.id)?
    };
    let mut resp = json_response(&cfg)?;
    if let Ok(v) = HeaderValue::from_str(&rev) {
        let _ = resp.headers_mut().insert(HeaderName::from_static("x-vo-rev"), v);
    }
    Ok(resp)
}

pub async fn save_config(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, ApiError> {
    let cfg: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|e| ApiError::BadRequest(format!("body bukan JSON valid: {e}")))?;

    let base_rev = headers
        .get("x-vo-base-rev")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let (current_cfg, current_rev) = {
        let db = state.db();
        office::load_config(&db, &user.id)?
    };

    // Protokol optimistik MVO: base rev beda = conflict (browser merge lalu kirim ulang).
    if !base_rev.is_empty() && base_rev != current_rev && current_rev != "0" {
        let mut resp = json_response(&json!({
            "ok": false,
            "error": "conflict",
            "rev": current_rev,
            "config": current_cfg,
            "message": "config berubah di tempat lain",
        }))?;
        *resp.status_mut() = StatusCode::CONFLICT;
        return Ok(resp);
    }

    let rev = {
        let db = state.db();
        office::save_config(&db, &user.id, &cfg)?
    };
    let mut resp = json_response(&json!({ "ok": true, "rev": rev }))?;
    if let Ok(v) = HeaderValue::from_str(&rev) {
        let _ = resp.headers_mut().insert(HeaderName::from_static("x-vo-rev"), v);
    }
    Ok(resp)
}

// ---------- /api/agents ----------

pub async fn get_roster(AuthUser(_user): AuthUser) -> Result<Response, ApiError> {
    json_response(&office::roster())
}

// ---------- /api/license (tanpa watermark — self-hosted penuh) ----------

pub async fn license() -> Result<Response, ApiError> {
    json_response(&json!({
        "licensed": true,
        "demo": false,
        "tier": "FULL",
    }))
}

// ---------- /status (presence) ----------

pub async fn status(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let presence = {
        let db = state.db();
        office::presence(&db, &user.id)?
    };
    json_response(&presence)
}

// ---------- /agent-chat (belum ada chat; kembalikan kosong) ----------

#[derive(Deserialize)]
pub struct ChatQuery {
    #[allow(dead_code)]
    pub agents: Option<String>,
    #[allow(dead_code)]
    pub limit: Option<u32>,
    #[allow(dead_code)]
    pub lite: Option<u8>,
}

pub async fn agent_chat(Query(_q): Query<ChatQuery>) -> Result<Response, ApiError> {
    json_response(&json!({}))
}

// ---------- /vo-config (minimal untuk branding & fitur) ----------

pub async fn vo_config(
    AuthUser(user): AuthUser,
    State(_state): State<AppState>,
) -> Result<Response, ApiError> {
    json_response(&json!({
        "office": {
            "name": format!("Office — {}", user.username),
        },
        "features": {
            "pcMetrics": false,
            "apiUsage": false,
            "smsPanel": false,
            "browserPanel": false,
            "whisper": false,
        },
    }))
}

// ---------- /login.html -> halaman login dashboard ----------

pub async fn login_page(State(state): State<AppState>) -> Result<Response, ApiError> {
    let path = state.inner.config.web_dir.join("app").join("login.html");
    let html = std::fs::read(&path)
        .map_err(|e| ApiError::Internal(format!("login.html tidak ditemukan: {e}")))?;
    let mut resp = Response::new(Body::from(html));
    resp.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    Ok(resp)
}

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
use crate::auth::WorkspaceUser;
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
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let (cfg, rev) = {
        let db = state.db();
        office::load_config(&db, &workspace_id)?
    };
    let mut resp = json_response(&cfg)?;
    if let Ok(v) = HeaderValue::from_str(&rev) {
        let _ = resp.headers_mut().insert(HeaderName::from_static("x-vo-rev"), v);
    }
    Ok(resp)
}

pub async fn save_config(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, ApiError> {
    if body.len() > 2 * 1024 * 1024 {
        return Err(ApiError::BadRequest("config kantor terlalu besar (maks 2MB)".into()));
    }
    let cfg: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|e| ApiError::BadRequest(format!("body bukan JSON valid: {e}")))?;

    let base_rev = headers
        .get("x-vo-base-rev")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let (current_cfg, current_rev) = {
        let db = state.db();
        office::load_config(&db, &workspace_id)?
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
        office::save_config(&db, &workspace_id, &cfg)?
    };
    let mut resp = json_response(&json!({ "ok": true, "rev": rev }))?;
    if let Ok(v) = HeaderValue::from_str(&rev) {
        let _ = resp.headers_mut().insert(HeaderName::from_static("x-vo-rev"), v);
    }
    Ok(resp)
}

// ---------- /api/agents ----------

pub async fn get_roster(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let roles = {
        let db = state.db();
        office::effective_roles(&db, &workspace_id)?
    };
    json_response(&office::roster(&roles))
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
    WorkspaceUser { user, workspace_id }: WorkspaceUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let presence = {
        let db = state.db();
        office::presence(&db, &user.id, &workspace_id)?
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
    WorkspaceUser { user, workspace_id }: WorkspaceUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let name = {
        let db = state.db();
        match crate::workspace::workspace_name(&db, &workspace_id) {
            Some(n) if !n.is_empty() => n,
            _ => format!("Office — {}", user.username),
        }
    };
    json_response(&json!({
        "office": {
            "name": name,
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
    serve_app_page(&state, "login.html")
}

/// `/onboarding.html` -> wizard setup profil (template brand/affiliate/creator).
pub async fn onboarding_page(State(state): State<AppState>) -> Result<Response, ApiError> {
    serve_app_page(&state, "onboarding.html")
}

fn serve_app_page(state: &AppState, name: &str) -> Result<Response, ApiError> {
    let path = state.inner.config.web_dir.join("app").join(name);
    let html = std::fs::read(&path)
        .map_err(|e| ApiError::Internal(format!("{name} tidak ditemukan: {e}")))?;
    let mut resp = Response::new(Body::from(html));
    resp.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    Ok(resp)
}

// ---------- stub pendukung UI MVO ----------

/// `/gateway-info` — tidak ada gateway OpenClaw; field opsional semua.
pub async fn gateway_info() -> Result<Response, ApiError> {
    json_response(&json!({}))
}

/// `/agents-list` — roster untuk jendela chat & sidebar.
pub async fn agents_list(
    WorkspaceUser { workspace_id, .. }: WorkspaceUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    let roles = {
        let db = state.db();
        office::effective_roles(&db, &workspace_id)?
    };
    json_response(&office::roster(&roles))
}

/// `/api/agent-chat/can` — manifest capability chat per agent.
/// Belum ada provider chat (agent kerja via Muse/worker) → chat di-gate dengan alasan.
pub async fn agent_chat_can(Query(_q): Query<CanQuery>) -> Result<Response, ApiError> {
    json_response(&json!({
        "ok": false,
        "reason": "Chat belum tersambung ke provider agent — kerja agent via Muse (worker/)",
    }))
}

#[derive(Deserialize)]
pub struct CanQuery {
    #[allow(dead_code)]
    pub agent: Option<String>,
}

/// `/api/office/chat-sessions` — daftar sesi chat (belum ada provider).
pub async fn chat_sessions_list(Query(_q): Query<ChatSessionsQuery>) -> Result<Response, ApiError> {
    json_response(&json!({ "ok": true, "sessions": [] }))
}

#[derive(Deserialize)]
pub struct ChatSessionsQuery {
    #[serde(rename = "agentId")]
    #[allow(dead_code)]
    pub agent_id: Option<String>,
    #[allow(dead_code)]
    pub limit: Option<u32>,
}

/// POST create/switch/delete sesi chat — tampilkan pesan graceful di UI.
pub async fn chat_sessions_noop() -> Result<Response, ApiError> {
    json_response(&json!({
        "ok": false,
        "error": "Chat belum tersambung ke provider agent",
    }))
}

/// `/api/access/status` — status passcode untuk panel settings (vo-auth.js).
pub async fn access_status() -> Result<Response, ApiError> {
    json_response(&json!({
        "protected": false,
        "authenticated": true,
        "viaLoopback": true,
        "canManage": true,
    }))
}

/// 204 untuk endpoint dekoratif yang belum diimplementasi — tanpa noise 404
/// di console, dan semua konsumennya sudah tolerant terhadap body kosong.
pub async fn no_content() -> StatusCode {
    StatusCode::NO_CONTENT
}

/// `/favicon.ico` — sajikan favicon kantor (menghilangkan request 404 browser).
pub async fn favicon(State(state): State<AppState>) -> Result<Response, ApiError> {
    let path = state.inner.config.web_dir.join("office").join("favicon.png");
    let bytes = std::fs::read(&path)
        .map_err(|_| ApiError::NotFound("favicon tidak ditemukan".into()))?;
    let mut resp = Response::new(Body::from(bytes));
    resp.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("image/png"));
    Ok(resp)
}

/// JSON kosong `{}` untuk endpoint yang mengharapkan objek JSON.
pub async fn empty_json() -> Result<Response, ApiError> {
    json_response(&json!({}))
}

/// `/api/meetings/active` + `/api/meetings/history` (dashboard rapat).
pub async fn meetings_active() -> Result<Response, ApiError> {
    json_response(&json!({ "meetings": [] }))
}

pub async fn meetings_history() -> Result<Response, ApiError> {
    json_response(&json!({ "history": [] }))
}

/// `/browser-status` — fitur browser agent (mati; tombol disembunyikan).
pub async fn browser_status() -> Result<Response, ApiError> {
    json_response(&json!({ "enabled": false, "cdpAvailable": false }))
}

/// `/sms-status` — panel SMS (mati).
pub async fn sms_status() -> Result<Response, ApiError> {
    json_response(&json!({ "enabled": false, "configured": false }))
}

/// `/api/previews` — preview bubbles (belum ada konten).
pub async fn previews() -> Result<Response, ApiError> {
    json_response(&json!({ "ok": true, "previews": [], "cursor": 0 }))
}

/// `/api/projects*` — papan project (belum ada penyimpanan server).
pub async fn projects_empty() -> Result<Response, ApiError> {
    json_response(&json!({ "ok": true, "projects": [] }))
}

pub async fn project_templates_empty() -> Result<Response, ApiError> {
    json_response(&json!({ "ok": true, "templates": [] }))
}

pub async fn project_scores_empty() -> Result<Response, ApiError> {
    json_response(&json!({ "ok": true, "scores": [] }))
}

/// Tulis project/task belum didukung — balas graceful, jangan 404.
pub async fn project_write_noop() -> Result<Response, ApiError> {
    json_response(&json!({
        "ok": false,
        "error": "Penyimpanan project belum aktif di server",
    }))
}

//! API assets — upload/download file (foto/video) per user.
//! File disimpan di `vo-data/assets/<user_id>/<asset_id>-<nama>`; hanya pemilik
//! yang bisa mengunduh.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::HeaderValue;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde::Deserialize;

use super::AppState;
use crate::auth::AgentOrUser;
use crate::error::{ok, ApiError};
use crate::social;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(upload))
        .route("/{id}", get(download))
}

#[derive(Deserialize)]
struct ListQuery {
    content_id: Option<String>,
}

#[derive(Deserialize)]
struct UploadQuery {
    filename: String,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    content_id: Option<String>,
}

#[derive(Deserialize)]
struct IdPath {
    id: String,
}

fn default_kind() -> String {
    "image".into()
}

/// Nama file aman: basename saja, hanya [A-Za-z0-9._-].
fn safe_filename(raw: &str) -> String {
    let base = std::path::Path::new(raw)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "file".into()
    } else {
        cleaned
    }
}

fn mime_for(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain; charset=utf-8",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

async fn list(
    AgentOrUser(user): AgentOrUser,
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<axum::response::Response, ApiError> {
    let db = state.db();
    Ok(ok(social::list_assets(
        &db,
        &user.id,
        q.content_id.as_deref(),
    )?))
}

async fn upload(
    AgentOrUser(user): AgentOrUser,
    State(state): State<AppState>,
    Query(q): Query<UploadQuery>,
    body: Bytes,
) -> Result<axum::response::Response, ApiError> {
    if body.is_empty() {
        return Err(ApiError::BadRequest("body kosong — kirim bytes file".into()));
    }
    if body.len() > 100 * 1024 * 1024 {
        return Err(ApiError::BadRequest("maksimal 100MB per file".into()));
    }
    let db = state.db();
    if let Some(cid) = &q.content_id
        && social::get_content(&db, &user.id, cid)?.is_none() {
            return Err(ApiError::BadRequest("content_id tidak ditemukan".into()));
        }

    let asset_id = uuid::Uuid::new_v4().to_string();
    let rel = format!("{}/{}-{}", user.id, asset_id, safe_filename(&q.filename));
    let abs = state.inner.config.assets_dir().join(&rel);
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ApiError::Internal(format!("gagal membuat folder aset: {e}")))?;
    }
    std::fs::write(&abs, &body)
        .map_err(|e| ApiError::Internal(format!("gagal menyimpan file: {e}")))?;

    let asset = social::create_asset(
        &db,
        &user.id,
        q.content_id.as_deref(),
        &q.kind,
        &rel,
    )?;
    Ok(ok(asset))
}

async fn download(
    AgentOrUser(user): AgentOrUser,
    State(state): State<AppState>,
    Path(p): Path<IdPath>,
) -> Result<axum::response::Response, ApiError> {
    let asset = {
        let db = state.db();
        social::get_asset(&db, &user.id, &p.id)?
            .ok_or_else(|| ApiError::NotFound("asset tidak ditemukan".into()))?
    };
    let abs = state.inner.config.assets_dir().join(&asset.path);
    let bytes = std::fs::read(&abs)
        .map_err(|_| ApiError::NotFound("file asset tidak ada di penyimpanan".into()))?;

    let name = abs
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let mut resp = Response::new(bytes.into());
    let headers = resp.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(mime_for(&name)));
    if let Ok(v) = HeaderValue::from_str(&format!("inline; filename=\"{name}\"")) {
        headers.insert(CONTENT_DISPOSITION, v);
    }
    Ok(resp)
}

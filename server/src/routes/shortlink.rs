//! Shortlink redirector: GET /l/{code} → 302 ke target, klik dicatat untuk tracking affiliate.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};

use super::AppState;
use crate::social;

pub async fn redirect(
    State(state): State<AppState>,
    Path(code): Path<String>,
    headers: HeaderMap,
) -> Response {
    let referer = header_str(&headers, "referer");
    let ua = header_str(&headers, "user-agent");

    let link = {
        let db = state.db();
        social::get_link_by_code(&db, &code)
    };
    match link {
        Ok(Some(link)) => {
            {
                let db = state.db();
                if let Err(e) = social::log_click(&db, &link.id, &referer, &ua) {
                    tracing::warn!(error = %e, "gagal mencatat klik shortlink");
                }
            }
            Redirect::temporary(&link.target_url).into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, "link tidak ditemukan").into_response(),
        Err(e) => {
            tracing::error!(error = %e, "gagal membaca shortlink");
            (StatusCode::INTERNAL_SERVER_ERROR, "error").into_response()
        }
    }
}

fn header_str(headers: &HeaderMap, name: &str) -> String {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}

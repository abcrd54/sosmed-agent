//! Endpoint auth: register, login, logout, me. Register user pertama = owner.

use axum::extract::{ConnectInfo, State};
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderValue};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::net::SocketAddr;

use crate::auth::{self, AuthUser};
use crate::error::{ok, ApiError};
use crate::routes::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
}

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}

fn validate(creds: &Credentials) -> Result<(), ApiError> {
    let u = creds.username.trim();
    if u.len() < 3 || u.len() > 32 {
        return Err(ApiError::BadRequest(
            "username harus 3-32 karakter".into(),
        ));
    }
    if !u.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.') {
        return Err(ApiError::BadRequest(
            "username hanya boleh huruf, angka, _ - .".into(),
        ));
    }
    if creds.password.len() < 8 {
        return Err(ApiError::BadRequest(
            "password minimal 8 karakter".into(),
        ));
    }
    Ok(())
}

fn with_cookie(mut resp: Response, cookie: &str) -> Result<Response, ApiError> {
    let value = HeaderValue::from_str(cookie)
        .map_err(|e| ApiError::Internal(format!("cookie tidak valid: {e}")))?;
    resp.headers_mut().insert(SET_COOKIE, value);
    Ok(resp)
}

async fn register(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(creds): Json<Credentials>,
) -> Result<Response, ApiError> {
    validate(&creds)?;
    let rate_key = format!("register:{}", addr.ip());
    if !state.inner.limiter.check(&rate_key) {
        return Err(ApiError::TooManyRequests(
            "terlalu banyak percobaan, coba lagi beberapa menit".into(),
        ));
    }
    let db = state.db();
    let user = auth::create_user(&db, creds.username.trim(), &creds.password)?;
    let token = auth::create_session(&db, &user.id)?;
    state.inner.limiter.reset(&rate_key);
    tracing::info!(user = %user.username, role = %user.role, "user baru terdaftar");
    let secure = auth::forwarded_https(&headers);
    with_cookie(ok(user), &auth::session_cookie_header(&token, secure))
}

async fn login(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(creds): Json<Credentials>,
) -> Result<Response, ApiError> {
    let rate_key = format!("login:{}", addr.ip());
    if !state.inner.limiter.check(&rate_key) {
        return Err(ApiError::TooManyRequests(
            "terlalu banyak percobaan login, coba lagi beberapa menit".into(),
        ));
    }
    let db = state.db();
    let user = auth::verify_login(&db, creds.username.trim(), &creds.password)?;
    let token = auth::create_session(&db, &user.id)?;
    state.inner.limiter.reset(&rate_key);
    let secure = auth::forwarded_https(&headers);
    with_cookie(ok(user), &auth::session_cookie_header(&token, secure))
}

async fn logout(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(token) = auth::cookie_value(&headers, auth::SESSION_COOKIE) {
        let db = state.db();
        auth::delete_session(&db, token)?;
    }
    let secure = auth::forwarded_https(&headers);
    with_cookie(ok(serde_json::json!({ "logged_out": true })), &auth::clear_cookie_header(secure))
}

async fn me(AuthUser(user): AuthUser) -> Result<Response, ApiError> {
    Ok(ok(user))
}

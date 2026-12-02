//! Auth multi-user: users, sessions (cookie HttpOnly), password Argon2id.
//! Scope per user: semua data punya `user_id`; extractor `AuthUser` menyuntikkan
//! user login ke handler sehingga query selalu ter-scope.

use argon2::password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::ApiError;
use crate::routes::AppState;
use crate::store::now;

pub const SESSION_COOKIE: &str = "oa_session";
pub const SESSION_TTL_SECS: i64 = 60 * 60 * 24 * 30; // 30 hari

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub role: String,
    pub created_at: i64,
}

fn row_to_user(row: &rusqlite::Row) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get(0)?,
        username: row.get(1)?,
        role: row.get(2)?,
        created_at: row.get(3)?,
    })
}

// ---------- password ----------

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| ApiError::Internal(format!("hash gagal: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

// ---------- users ----------

pub fn count_users(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
}

pub fn create_user(
    conn: &Connection,
    username: &str,
    password: &str,
) -> Result<User, ApiError> {
    let ts = now();
    let id = uuid::Uuid::new_v4().to_string();
    let hash = hash_password(password)?;
    // User pertama = owner instalasi.
    let role = if count_users(conn).map_err(ApiError::from)? == 0 {
        "owner"
    } else {
        "user"
    };
    conn.execute(
        "INSERT INTO users (id, username, password_hash, role, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![id, username, hash, role, ts],
    )
    .map_err(|e| match e {
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            ApiError::Conflict("username sudah dipakai".into())
        }
        other => other.into(),
    })?;
    get_user(conn, &id)?.ok_or_else(|| ApiError::Internal("user baru tidak ditemukan".into()))
}

pub fn get_user(conn: &Connection, id: &str) -> rusqlite::Result<Option<User>> {
    conn.query_row(
        "SELECT id, username, role, created_at FROM users WHERE id = ?1",
        params![id],
        row_to_user,
    )
    .optional()
}

#[allow(dead_code)] // dipakai flow admin nanti
pub fn get_user_by_username(
    conn: &Connection,
    username: &str,
) -> rusqlite::Result<Option<User>> {
    conn.query_row(
        "SELECT id, username, role, created_at FROM users WHERE username = ?1",
        params![username],
        row_to_user,
    )
    .optional()
}

pub fn verify_login(
    conn: &Connection,
    username: &str,
    password: &str,
) -> Result<User, ApiError> {
    let row: Option<(User, String)> = conn
        .query_row(
            "SELECT id, username, role, created_at, password_hash FROM users WHERE username = ?1",
            params![username],
            |r| Ok((row_to_user(r)?, r.get(4)?)),
        )
        .optional()?;
    match row {
        Some((user, hash)) if verify_password(password, &hash) => Ok(user),
        _ => Err(ApiError::Unauthorized("username atau password salah".into())),
    }
}

// ---------- sessions ----------

pub fn create_session(conn: &Connection, user_id: &str) -> Result<String, ApiError> {
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let ts = now();
    conn.execute(
        "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
        params![token, user_id, ts, ts + SESSION_TTL_SECS],
    )?;
    Ok(token)
}

pub fn session_user(conn: &Connection, token: &str) -> Option<User> {
    conn.query_row(
        "SELECT u.id, u.username, u.role, u.created_at
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token = ?1 AND s.expires_at > ?2",
        params![token, now()],
        row_to_user,
    )
    .optional()
    .ok()
    .flatten()
}

pub fn delete_session(conn: &Connection, token: &str) -> Result<(), ApiError> {
    conn.execute("DELETE FROM sessions WHERE token = ?1", params![token])?;
    Ok(())
}

// ---------- cookie helpers ----------

pub fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(axum::http::header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .map(str::trim)
        .find_map(|part| part.strip_prefix(&format!("{name}=")))
}

pub fn session_cookie_header(token: &str) -> String {
    // HttpOnly + SameSite=Lax: cukup untuk self-hosted (LAN/tunnel).
    format!("{SESSION_COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_TTL_SECS}")
}

pub fn clear_cookie_header() -> String {
    format!("{SESSION_COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
}

// ---------- extractor ----------

/// User yang sedang login — dipakai di semua handler `/api/*` yang butuh scope.
pub struct AuthUser(pub User);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = cookie_value(&parts.headers, SESSION_COOKIE)
            .map(str::to_owned)
            .ok_or_else(|| ApiError::Unauthorized("belum login".into()))?;
        let db = state.db();
        let user = session_user(&db, &token)
            .ok_or_else(|| ApiError::Unauthorized("sesi tidak valid atau kedaluwarsa".into()))?;
        Ok(AuthUser(user))
    }
}

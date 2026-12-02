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

pub fn session_cookie_header(token: &str, secure: bool) -> String {
    // HttpOnly + SameSite=Lax: cukup untuk self-hosted (LAN/tunnel).
    // `Secure` otomatis saat koneksi HTTPS (lihat `forwarded_https`) atau VO_COOKIE_SECURE=1.
    format!(
        "{SESSION_COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_TTL_SECS}{sec}",
        sec = if secure { "; Secure" } else { "" }
    )
}

pub fn clear_cookie_header(secure: bool) -> String {
    format!(
        "{SESSION_COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{sec}",
        sec = if secure { "; Secure" } else { "" }
    )
}

/// True bila permintaan datang lewat HTTPS (langsung atau via reverse proxy/tunnel).
pub fn forwarded_https(headers: &HeaderMap) -> bool {
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if proto.split(',').any(|p| p.trim().eq_ignore_ascii_case("https")) {
        return true;
    }
    let fwd_ssl = headers
        .get("x-forwarded-ssl")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    fwd_ssl.eq_ignore_ascii_case("on") || std::env::var("VO_COOKIE_SECURE").is_ok_and(|v| v == "1")
}

// ---------- rate limiting sederhana (anti brute force) ----------

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const RATE_WINDOW: Duration = Duration::from_secs(5 * 60);
const RATE_MAX: u32 = 10;
const RATE_MAX_KEYS: usize = 10_000;

/// Pembatas percobaan per kunci (mis. "login:192.168.1.5"): maks RATE_MAX per RATE_WINDOW.
pub struct RateLimiter {
    hits: Mutex<HashMap<String, (u32, Instant)>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self { hits: Mutex::new(HashMap::new()) }
    }

    /// True = boleh dicoba; False = diblokir (terlalu banyak percobaan).
    pub fn check(&self, key: &str) -> bool {
        let mut map = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if map.len() > RATE_MAX_KEYS {
            map.retain(|_, v| now.duration_since(v.1) <= RATE_WINDOW);
        }
        let entry = map.entry(key.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) > RATE_WINDOW {
            *entry = (0, now);
        }
        if entry.0 >= RATE_MAX {
            return false;
        }
        entry.0 += 1;
        true
    }

    /// Hapus catatan (dipanggil saat berhasil).
    pub fn reset(&self, key: &str) {
        self.hits.lock().unwrap_or_else(|e| e.into_inner()).remove(key);
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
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

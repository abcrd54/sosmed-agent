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

/// Metadata agent token (TANPA token mentah & TANPA hash) — aman dikembalikan API.
#[derive(Debug, Clone, Serialize)]
pub struct AgentToken {
    pub id: String,
    pub label: String,
    pub prefix: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
}

fn row_to_agent_token(row: &rusqlite::Row) -> rusqlite::Result<AgentToken> {
    Ok(AgentToken {
        id: row.get(0)?,
        label: row.get(1)?,
        prefix: row.get(2)?,
        created_at: row.get(3)?,
        last_used_at: row.get(4)?,
        revoked_at: row.get(5)?,
    })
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

/// Project (workspace) aktif pada sesi browser ini.
pub fn session_active_workspace(conn: &Connection, token: &str) -> Option<String> {
    let v: Option<Option<String>> = conn
        .query_row(
            "SELECT active_workspace_id FROM sessions WHERE token = ?1",
            params![token],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    v.flatten().filter(|s| !s.is_empty())
}

/// Set project aktif untuk sesi.
pub fn set_active_workspace(
    conn: &Connection,
    token: &str,
    workspace_id: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sessions SET active_workspace_id = ?2 WHERE token = ?1",
        params![token, workspace_id],
    )?;
    Ok(())
}

// ---------- agent tokens (Muse connect) ----------

/// Prefix token agar mudah dikenali & tidak tertukar dengan password.
pub const AGENT_TOKEN_PREFIX: &str = "muse_";

fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(input.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Buat agent token baru untuk `user_id`. Mengembalikan (metadata, token mentah).
/// Token mentah HANYA dikembalikan di sini — server menyimpan hash-nya saja.
pub fn create_agent_token(
    conn: &Connection,
    user_id: &str,
    label: &str,
) -> Result<(AgentToken, String), ApiError> {
    let raw = format!(
        "{AGENT_TOKEN_PREFIX}{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let id = uuid::Uuid::new_v4().to_string();
    let hash = sha256_hex(&raw);
    // Prefix tampil: "muse_" + 8 char pertama bagian acak.
    let prefix: String = raw.chars().take(AGENT_TOKEN_PREFIX.len() + 8).collect();
    let ts = now();
    conn.execute(
        "INSERT INTO agent_tokens (id, user_id, token_hash, prefix, label, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, user_id, hash, prefix, label, ts],
    )?;
    let meta = AgentToken {
        id,
        label: label.to_string(),
        prefix,
        created_at: ts,
        last_used_at: None,
        revoked_at: None,
    };
    Ok((meta, raw))
}

pub fn list_agent_tokens(conn: &Connection, user_id: &str) -> rusqlite::Result<Vec<AgentToken>> {
    let mut stmt = conn.prepare(
        "SELECT id, label, prefix, created_at, last_used_at, revoked_at
         FROM agent_tokens WHERE user_id = ?1 ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map(params![user_id], row_to_agent_token)?;
    rows.collect()
}

/// Cabut token milik `user_id`. True kalau ada & aktif sebelumnya.
pub fn revoke_agent_token(
    conn: &Connection,
    user_id: &str,
    id: &str,
) -> rusqlite::Result<bool> {
    let affected = conn.execute(
        "UPDATE agent_tokens SET revoked_at = ?1
         WHERE id = ?2 AND user_id = ?3 AND revoked_at IS NULL",
        params![now(), id, user_id],
    )?;
    Ok(affected > 0)
}

/// Verifikasi token mentah → user pemilik (hanya token aktif/belum dicabut).
/// Memperbarui `last_used_at` bila cocok.
pub fn agent_token_user(conn: &Connection, raw: &str) -> Option<User> {
    if !raw.starts_with(AGENT_TOKEN_PREFIX) {
        return None;
    }
    let hash = sha256_hex(raw);
    let user_id: String = conn
        .query_row(
            "SELECT user_id FROM agent_tokens WHERE token_hash = ?1 AND revoked_at IS NULL",
            params![hash],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()?;
    let _ = conn.execute(
        "UPDATE agent_tokens SET last_used_at = ?1 WHERE token_hash = ?2",
        params![now(), hash],
    );
    get_user(conn, &user_id).ok().flatten()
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

/// User login + project (workspace) aktif — untuk handler brand yang di-scope
/// per project. Hanya sesi cookie (browser); Muse/agent token tidak punya project
/// aktif (tetap user-level). Bila belum ada project → error (frontend ke onboarding).
pub struct WorkspaceUser {
    pub user: User,
    pub workspace_id: String,
}

impl FromRequestParts<AppState> for WorkspaceUser {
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

        // Project aktif dari sesi; validasi masih milik user & belum di-archive.
        let active = session_active_workspace(&db, &token).filter(|ws| {
            crate::workspace::get_workspace(&db, &user.id, ws)
                .ok()
                .flatten()
                .is_some()
        });
        let workspace_id = match active {
            Some(ws) => ws,
            None => match crate::workspace::latest_workspace_id(&db, &user.id).ok().flatten() {
                Some(latest) => {
                    let _ = set_active_workspace(&db, &token, &latest);
                    latest
                }
                None => {
                    return Err(ApiError::BadRequest(
                        "belum ada project — buat project dulu".into(),
                    ))
                }
            },
        };
        Ok(WorkspaceUser { user, workspace_id })
    }
}

/// Mengambil token Bearer dari header `Authorization: Bearer <token>`
/// atau header `X-Agent-Token: <token>`.
fn bearer_token(headers: &HeaderMap) -> Option<String> {
    if let Some(v) = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        && let Some(rest) = v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer "))
    {
        return Some(rest.trim().to_string());
    }
    headers
        .get("x-agent-token")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
}

/// Principal untuk endpoint yang boleh diakses Muse: menerima sesi cookie (user di
/// browser) ATAU agent token (Muse AI). Dipakai di Task API + assets — BUKAN di
/// endpoint sensitif (manajemen token, akun, dll) yang tetap cookie-only (`AuthUser`).
pub struct AgentOrUser(pub User);

impl FromRequestParts<AppState> for AgentOrUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let db = state.db();
        // 1) Agent token (Muse) lebih dulu — jalur utama otomasi.
        if let Some(raw) = bearer_token(&parts.headers)
            && let Some(user) = agent_token_user(&db, &raw)
        {
            return Ok(AgentOrUser(user));
        }
        // 2) Sesi cookie (user di browser).
        if let Some(token) = cookie_value(&parts.headers, SESSION_COOKIE)
            && let Some(user) = session_user(&db, token)
        {
            return Ok(AgentOrUser(user));
        }
        Err(ApiError::Unauthorized(
            "butuh sesi login atau agent token yang valid".into(),
        ))
    }
}

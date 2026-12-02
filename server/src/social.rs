//! Domain types + query untuk social data layer (accounts, content, affiliate, analytics).
//! Data brand di-scope per `workspace_id` (project/brand). Beberapa jalur internal
//! (asset upload oleh Muse, scheduler, penyelesaian task) tetap per `user_id`.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::store::now;

// ---------- Accounts ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub user_id: String,
    pub platform: String,
    pub handle: String,
    pub display_name: String,
    pub brand: String,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AccountInput {
    pub platform: String,
    pub handle: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub brand: String,
    #[serde(default)]
    pub status: Option<String>,
}

const ACCOUNT_COLS: &str =
    "id, user_id, platform, handle, display_name, brand, status, created_at, updated_at";

fn row_to_account(row: &Row) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        user_id: row.get(1)?,
        platform: row.get(2)?,
        handle: row.get(3)?,
        display_name: row.get(4)?,
        brand: row.get(5)?,
        status: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

pub fn list_accounts(conn: &Connection, workspace_id: &str) -> rusqlite::Result<Vec<Account>> {
    let sql = format!(
        "SELECT {ACCOUNT_COLS} FROM accounts WHERE workspace_id = ?1 ORDER BY brand, platform, handle"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![workspace_id], row_to_account)?;
    rows.collect()
}

pub fn get_account(
    conn: &Connection,
    workspace_id: &str,
    id: &str,
) -> rusqlite::Result<Option<Account>> {
    let sql = format!("SELECT {ACCOUNT_COLS} FROM accounts WHERE id = ?1 AND workspace_id = ?2");
    conn.query_row(&sql, params![id, workspace_id], row_to_account).optional()
}

pub fn create_account(
    conn: &Connection,
    user_id: &str,
    workspace_id: &str,
    input: &AccountInput,
) -> Result<Account, ApiError> {
    let ts = now();
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO accounts (id, user_id, workspace_id, platform, handle, display_name, brand, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![
            id,
            user_id,
            workspace_id,
            input.platform,
            input.handle,
            input.display_name,
            input.brand,
            input.status.clone().unwrap_or_else(|| "active".into()),
            ts
        ],
    )
    .map_err(|e| match e {
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            ApiError::Conflict("akun dengan platform+handle ini sudah ada".into())
        }
        other => other.into(),
    })?;
    get_account(conn, workspace_id, &id)?
        .ok_or_else(|| ApiError::Internal("akun baru tidak ditemukan".into()))
}

pub fn update_account(
    conn: &Connection,
    workspace_id: &str,
    id: &str,
    input: &AccountInput,
) -> rusqlite::Result<Option<Account>> {
    let n = conn.execute(
        "UPDATE accounts SET platform=?3, handle=?4, display_name=?5, brand=?6,
            status=COALESCE(?7, status), updated_at=?8
         WHERE id=?1 AND workspace_id=?2",
        params![
            id,
            workspace_id,
            input.platform,
            input.handle,
            input.display_name,
            input.brand,
            input.status,
            now()
        ],
    )?;
    if n == 0 {
        return Ok(None);
    }
    get_account(conn, workspace_id, id)
}

pub fn delete_account(conn: &Connection, workspace_id: &str, id: &str) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "DELETE FROM accounts WHERE id=?1 AND workspace_id=?2",
        params![id, workspace_id],
    )? > 0)
}

// ---------- Content ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Content {
    pub id: String,
    pub user_id: String,
    pub account_id: String,
    pub kind: String,
    pub title: String,
    pub caption: String,
    pub hashtags: String,
    pub status: String,
    pub scheduled_at: Option<i64>,
    pub published_at: Option<i64>,
    pub external_id: Option<String>,
    pub source_task_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub workspace_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContentInput {
    pub account_id: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub hashtags: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub scheduled_at: Option<i64>,
    #[serde(default)]
    pub source_task_id: Option<String>,
}

fn default_kind() -> String {
    "image".into()
}

pub const CONTENT_STATUSES: &[&str] = &[
    "draft",
    "in_review",
    "approved",
    "scheduled",
    "publishing",
    "published",
    "failed",
];

const CONTENT_COLS: &str = "id, user_id, account_id, kind, title, caption, hashtags, status,
    scheduled_at, published_at, external_id, source_task_id, created_at, updated_at, workspace_id";

fn row_to_content(row: &Row) -> rusqlite::Result<Content> {
    Ok(Content {
        id: row.get(0)?,
        user_id: row.get(1)?,
        account_id: row.get(2)?,
        kind: row.get(3)?,
        title: row.get(4)?,
        caption: row.get(5)?,
        hashtags: row.get(6)?,
        status: row.get(7)?,
        scheduled_at: row.get(8)?,
        published_at: row.get(9)?,
        external_id: row.get(10)?,
        source_task_id: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        workspace_id: row.get(14)?,
    })
}

pub fn list_content(
    conn: &Connection,
    workspace_id: &str,
    status: Option<&str>,
    account_id: Option<&str>,
) -> rusqlite::Result<Vec<Content>> {
    let sql = format!(
        "SELECT {CONTENT_COLS} FROM content
         WHERE workspace_id = ?1 AND (?2 IS NULL OR status = ?2) AND (?3 IS NULL OR account_id = ?3)
         ORDER BY COALESCE(scheduled_at, created_at) DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![workspace_id, status, account_id], row_to_content)?;
    rows.collect()
}

/// Ambil konten dalam scope workspace (dipakai handler browser).
pub fn get_content_ws(
    conn: &Connection,
    workspace_id: &str,
    id: &str,
) -> rusqlite::Result<Option<Content>> {
    let sql = format!("SELECT {CONTENT_COLS} FROM content WHERE id = ?1 AND workspace_id = ?2");
    conn.query_row(&sql, params![id, workspace_id], row_to_content).optional()
}

/// Ambil konten dalam scope user (dipakai jalur asset/Muse yang user-level).
pub fn get_content(
    conn: &Connection,
    user_id: &str,
    id: &str,
) -> rusqlite::Result<Option<Content>> {
    let sql = format!("SELECT {CONTENT_COLS} FROM content WHERE id = ?1 AND user_id = ?2");
    conn.query_row(&sql, params![id, user_id], row_to_content).optional()
}

pub fn create_content(
    conn: &Connection,
    user_id: &str,
    workspace_id: &str,
    input: &ContentInput,
) -> Result<Content, ApiError> {
    // Account harus ada di workspace yang sama.
    if get_account(conn, workspace_id, &input.account_id)?.is_none() {
        return Err(ApiError::BadRequest("account_id tidak ditemukan".into()));
    }
    let ts = now();
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO content (id, user_id, workspace_id, account_id, kind, title, caption, hashtags, status,
            scheduled_at, source_task_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
        params![
            id,
            user_id,
            workspace_id,
            input.account_id,
            input.kind,
            input.title,
            input.caption,
            input.hashtags,
            input.status.clone().unwrap_or_else(|| "draft".into()),
            input.scheduled_at,
            input.source_task_id,
            ts
        ],
    )?;
    get_content_ws(conn, workspace_id, &id)?
        .ok_or_else(|| ApiError::Internal("konten baru tidak ditemukan".into()))
}

pub fn update_content(
    conn: &Connection,
    workspace_id: &str,
    id: &str,
    input: &ContentInput,
) -> rusqlite::Result<Option<Content>> {
    let n = conn.execute(
        "UPDATE content SET account_id=?3, kind=?4, title=?5, caption=?6, hashtags=?7,
            status=COALESCE(?8, status),
            scheduled_at=COALESCE(?9, scheduled_at),
            published_at=CASE WHEN ?8 = 'published' AND published_at IS NULL THEN ?11 ELSE published_at END,
            source_task_id=COALESCE(?10, source_task_id),
            updated_at=?11
         WHERE id=?1 AND workspace_id=?2",
        params![
            id,
            workspace_id,
            input.account_id,
            input.kind,
            input.title,
            input.caption,
            input.hashtags,
            input.status,
            input.scheduled_at,
            input.source_task_id,
            now()
        ],
    )?;
    if n == 0 {
        return Ok(None);
    }
    get_content_ws(conn, workspace_id, id)
}

pub fn content_in_range(
    conn: &Connection,
    workspace_id: &str,
    from: i64,
    to: i64,
) -> rusqlite::Result<Vec<Content>> {
    let sql = format!(
        "SELECT {CONTENT_COLS} FROM content
         WHERE workspace_id = ?1 AND scheduled_at IS NOT NULL AND scheduled_at BETWEEN ?2 AND ?3
         ORDER BY scheduled_at"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![workspace_id, from, to], row_to_content)?;
    rows.collect()
}

/// Konten jatuh tempo SEMUA user/workspace (dipakai scheduler global).
pub fn due_content(conn: &Connection, at: i64) -> rusqlite::Result<Vec<Content>> {
    let sql = format!(
        "SELECT {CONTENT_COLS} FROM content
         WHERE status = 'scheduled' AND scheduled_at IS NOT NULL AND scheduled_at <= ?1"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![at], row_to_content)?;
    rows.collect()
}

// ---------- Affiliate ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AffiliateLink {
    pub id: String,
    pub user_id: String,
    pub program_id: Option<String>,
    pub code: String,
    pub target_url: String,
    pub label: String,
    pub content_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LinkInput {
    pub target_url: String,
    #[serde(default)]
    pub program_id: Option<String>,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub content_id: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
}

const LINK_COLS: &str = "id, user_id, program_id, code, target_url, label, content_id, created_at";

fn row_to_link(row: &Row) -> rusqlite::Result<AffiliateLink> {
    Ok(AffiliateLink {
        id: row.get(0)?,
        user_id: row.get(1)?,
        program_id: row.get(2)?,
        code: row.get(3)?,
        target_url: row.get(4)?,
        label: row.get(5)?,
        content_id: row.get(6)?,
        created_at: row.get(7)?,
    })
}

pub fn list_links(conn: &Connection, workspace_id: &str) -> rusqlite::Result<Vec<AffiliateLink>> {
    let sql = format!(
        "SELECT {LINK_COLS} FROM affiliate_links WHERE workspace_id = ?1 ORDER BY created_at DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![workspace_id], row_to_link)?;
    rows.collect()
}

pub fn get_link(
    conn: &Connection,
    workspace_id: &str,
    id: &str,
) -> rusqlite::Result<Option<AffiliateLink>> {
    let sql = format!("SELECT {LINK_COLS} FROM affiliate_links WHERE id = ?1 AND workspace_id = ?2");
    conn.query_row(&sql, params![id, workspace_id], row_to_link).optional()
}

/// Lookup publik untuk shortlink `/l/<code>` — tidak di-scope.
pub fn get_link_by_code(conn: &Connection, code: &str) -> rusqlite::Result<Option<AffiliateLink>> {
    let sql = format!("SELECT {LINK_COLS} FROM affiliate_links WHERE code = ?1");
    conn.query_row(&sql, params![code], row_to_link).optional()
}

pub fn create_link(
    conn: &Connection,
    user_id: &str,
    workspace_id: &str,
    input: &LinkInput,
) -> Result<AffiliateLink, ApiError> {
    let ts = now();
    let id = uuid::Uuid::new_v4().to_string();
    // Kode shortlink unik GLOBAL (route publik); coba lagi kalau tabrakan.
    let code = match &input.code {
        Some(c) if !c.is_empty() => c.clone(),
        _ => {
            let mut c = short_code();
            while get_link_by_code(conn, &c).ok().flatten().is_some() {
                c = short_code();
            }
            c
        }
    };
    if get_link_by_code(conn, &code).ok().flatten().is_some() {
        return Err(ApiError::Conflict("kode shortlink sudah dipakai".into()));
    }
    conn.execute(
        "INSERT INTO affiliate_links (id, user_id, workspace_id, program_id, code, target_url, label, content_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![id, user_id, workspace_id, input.program_id, code, input.target_url, input.label, input.content_id, ts],
    )?;
    get_link(conn, workspace_id, &id)?
        .ok_or_else(|| ApiError::Internal("link baru tidak ditemukan".into()))
}

fn short_code() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..8].to_string()
}

pub fn log_click(conn: &Connection, link_id: &str, referer: &str, ua: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO link_clicks (link_id, ts, referer, ua) VALUES (?1, ?2, ?3, ?4)",
        params![link_id, now(), referer, ua],
    )?;
    Ok(())
}

pub fn link_stats(
    conn: &Connection,
    workspace_id: &str,
    link_id: &str,
) -> Result<serde_json::Value, ApiError> {
    if get_link(conn, workspace_id, link_id)?.is_none() {
        return Err(ApiError::NotFound("link tidak ditemukan".into()));
    }
    let clicks: i64 = conn.query_row(
        "SELECT COUNT(*) FROM link_clicks WHERE link_id = ?1",
        params![link_id],
        |r| r.get(0),
    )?;
    let conversions: i64 = conn.query_row(
        "SELECT COUNT(*) FROM conversions WHERE link_id = ?1 AND workspace_id = ?2",
        params![link_id, workspace_id],
        |r| r.get(0),
    )?;
    let commission: f64 = conn.query_row(
        "SELECT COALESCE(SUM(commission), 0) FROM conversions
         WHERE link_id = ?1 AND workspace_id = ?2 AND status = 'confirmed'",
        params![link_id, workspace_id],
        |r| r.get(0),
    )?;
    Ok(serde_json::json!({
        "clicks": clicks,
        "conversions": conversions,
        "confirmed_commission": commission,
    }))
}

// ---------- Conversions ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversion {
    pub id: String,
    pub user_id: String,
    pub link_id: Option<String>,
    pub kind: String,
    pub amount: f64,
    pub commission: f64,
    pub status: String,
    pub note: String,
    pub ts: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConversionInput {
    #[serde(default)]
    pub link_id: Option<String>,
    #[serde(default = "default_conversion_kind")]
    pub kind: String,
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub commission: f64,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub note: String,
}

fn default_conversion_kind() -> String {
    "sale".into()
}

const CONV_COLS: &str = "id, user_id, link_id, kind, amount, commission, status, note, ts";

fn row_to_conversion(row: &Row) -> rusqlite::Result<Conversion> {
    Ok(Conversion {
        id: row.get(0)?,
        user_id: row.get(1)?,
        link_id: row.get(2)?,
        kind: row.get(3)?,
        amount: row.get(4)?,
        commission: row.get(5)?,
        status: row.get(6)?,
        note: row.get(7)?,
        ts: row.get(8)?,
    })
}

pub fn list_conversions(
    conn: &Connection,
    workspace_id: &str,
    link_id: Option<&str>,
) -> rusqlite::Result<Vec<Conversion>> {
    let sql = format!(
        "SELECT {CONV_COLS} FROM conversions
         WHERE workspace_id = ?1 AND (?2 IS NULL OR link_id = ?2)
         ORDER BY ts DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![workspace_id, link_id], row_to_conversion)?;
    rows.collect()
}

pub fn create_conversion(
    conn: &Connection,
    user_id: &str,
    workspace_id: &str,
    input: &ConversionInput,
) -> Result<Conversion, ApiError> {
    // Link (kalau ada) harus di workspace yang sama.
    if let Some(link_id) = &input.link_id
        && get_link(conn, workspace_id, link_id)?.is_none() {
            return Err(ApiError::BadRequest("link_id tidak ditemukan".into()));
        }
    let ts = now();
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO conversions (id, user_id, workspace_id, link_id, kind, amount, commission, status, note, ts)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            user_id,
            workspace_id,
            input.link_id,
            input.kind,
            input.amount,
            input.commission,
            input.status.clone().unwrap_or_else(|| "pending".into()),
            input.note,
            ts
        ],
    )?;
    conn.query_row(
        &format!("SELECT {CONV_COLS} FROM conversions WHERE id = ?1 AND workspace_id = ?2"),
        params![id, workspace_id],
        row_to_conversion,
    )
    .map_err(ApiError::from)
}

// ---------- Assets (user-level: diakses Muse via agent token) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub user_id: String,
    pub content_id: Option<String>,
    pub kind: String,
    pub path: String,
    pub meta_json: String,
    pub created_at: i64,
}

const ASSET_COLS: &str = "id, user_id, content_id, kind, path, meta_json, created_at";

fn row_to_asset(row: &Row) -> rusqlite::Result<Asset> {
    Ok(Asset {
        id: row.get(0)?,
        user_id: row.get(1)?,
        content_id: row.get(2)?,
        kind: row.get(3)?,
        path: row.get(4)?,
        meta_json: row.get(5)?,
        created_at: row.get(6)?,
    })
}

pub fn create_asset(
    conn: &Connection,
    user_id: &str,
    content_id: Option<&str>,
    kind: &str,
    path: &str,
) -> Result<Asset, ApiError> {
    let ts = now();
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO assets (id, user_id, content_id, kind, path, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, user_id, content_id, kind, path, ts],
    )?;
    get_asset(conn, user_id, &id)?.ok_or_else(|| ApiError::Internal("asset baru tidak ditemukan".into()))
}

pub fn get_asset(conn: &Connection, user_id: &str, id: &str) -> rusqlite::Result<Option<Asset>> {
    let sql = format!("SELECT {ASSET_COLS} FROM assets WHERE id = ?1 AND user_id = ?2");
    conn.query_row(&sql, params![id, user_id], row_to_asset).optional()
}

pub fn list_assets(
    conn: &Connection,
    user_id: &str,
    content_id: Option<&str>,
) -> rusqlite::Result<Vec<Asset>> {
    let sql = format!(
        "SELECT {ASSET_COLS} FROM assets
         WHERE user_id = ?1 AND (?2 IS NULL OR content_id = ?2)
         ORDER BY created_at DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![user_id, content_id], row_to_asset)?;
    rows.collect()
}

// ---------- Helper status konten (user-level: scheduler & task publish) ----------

pub fn set_content_status(
    conn: &Connection,
    user_id: &str,
    id: &str,
    status: &str,
) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE content SET status = ?3, updated_at = ?4 WHERE id = ?1 AND user_id = ?2",
        params![id, user_id, status, now()],
    )? > 0)
}

// ---------- Analytics (per workspace) ----------

pub fn analytics_summary(
    conn: &Connection,
    workspace_id: &str,
) -> Result<serde_json::Value, ApiError> {
    let by_status: Vec<(String, i64)> = {
        let mut stmt = conn.prepare(
            "SELECT status, COUNT(*) FROM content WHERE workspace_id = ?1 GROUP BY status ORDER BY status",
        )?;
        let rows = stmt.query_map(params![workspace_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let clicks: i64 = conn.query_row(
        "SELECT COUNT(*) FROM link_clicks lc
         JOIN affiliate_links l ON l.id = lc.link_id WHERE l.workspace_id = ?1",
        params![workspace_id],
        |r| r.get(0),
    )?;
    let conversions: i64 = conn.query_row(
        "SELECT COUNT(*) FROM conversions WHERE workspace_id = ?1",
        params![workspace_id],
        |r| r.get(0),
    )?;
    let commission: f64 = conn.query_row(
        "SELECT COALESCE(SUM(commission), 0) FROM conversions
         WHERE workspace_id = ?1 AND status = 'confirmed'",
        params![workspace_id],
        |r| r.get(0),
    )?;
    let accounts: i64 = conn.query_row(
        "SELECT COUNT(*) FROM accounts WHERE workspace_id = ?1",
        params![workspace_id],
        |r| r.get(0),
    )?;

    Ok(serde_json::json!({
        "accounts": accounts,
        "content_by_status": by_status
            .into_iter()
            .map(|(k, v)| (k, serde_json::json!(v)))
            .collect::<serde_json::Map<_, _>>(),
        "link_clicks": clicks,
        "conversions": conversions,
        "confirmed_commission": commission,
    }))
}

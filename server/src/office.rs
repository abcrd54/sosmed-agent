//! Office — kontrak API frontend My Virtual Office (office canvas).
//! - config kantor per user (default + save dengan rev, protokol X-VO-Rev)
//! - roster agent per user (4 peran: Muse, Publisher, Analyst, Affiliate)
//! - presence `/status` yang dibangun dari data nyata (tasks + content)

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use crate::error::ApiError;
use crate::profile::{self, Role};
use crate::store::now;

pub const DEFAULT_CONFIG: &str = include_str!("../assets/default-office-config.json");

/// Role efektif user: dari profil onboarding (template brand/affiliate/creator),
/// atau default bila belum onboarding.
pub fn effective_roles(conn: &Connection, user_id: &str) -> Result<Vec<Role>, ApiError> {
    match profile::get_profile(conn, user_id)? {
        Some(p) if !p.roles.is_empty() => Ok(p.roles),
        _ => Ok(profile::default_roles()),
    }
}

// ---------- rev token (FNV-1a 64, stabil antar proses) ----------

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

pub fn rev_of(bytes: &[u8]) -> String {
    format!("{:016x}", fnv64(bytes))
}

// ---------- agent role ----------

fn appearance_for(id: &str) -> Value {
    let h = fnv64(id.as_bytes());
    let skin = ["#ffcc80", "#d4a574", "#c68642", "#e8b88a", "#fddcb5", "#f5d0b0", "#8d5524"];
    let hair = ["short", "medium", "long", "curly", "spiky", "buzz", "wavy"];
    let hair_colors =
        ["#1a1a1a", "#333333", "#5d4037", "#616161", "#bf360c", "#dcc282", "#ffd700", "#263238"];
    let desks = ["trophy", "envelope", "calendar", "chart", "plans", "checklist", "files", "ruler", "money", "marker"];
    let gender = if (h >> 2).is_multiple_of(2) { "F" } else { "M" };
    json!({
        "skinTone": skin[(h % skin.len() as u64) as usize],
        "hairStyle": if gender == "F" {
            hair[((h >> 3) % 3 + 2) as usize]
        } else {
            hair[((h >> 3) % hair.len() as u64) as usize]
        },
        "hairColor": hair_colors[((h >> 5) % hair_colors.len() as u64) as usize],
        "hairHighlight": Value::Null,
        "eyebrowStyle": if gender == "F" { "thin" } else { "thick" },
        "eyeColor": "#212121",
        "facialHair": Value::Null, "facialHairColor": Value::Null,
        "headwear": Value::Null, "headwearColor": Value::Null,
        "glasses": Value::Null, "glassesColor": Value::Null,
        "costume": Value::Null, "heldItem": Value::Null,
        "deskItem": desks[((h >> 8) % desks.len() as u64) as usize],
    })
}

pub fn role_agents(roles: &[Role]) -> Value {
    let colors = ["#427bff", "#3ecf8e", "#f5b83d", "#f4645f", "#8f6cff", "#26c6da"];
    Value::Array(
        roles
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let gender = if (fnv64(r.id.as_bytes()) >> 2).is_multiple_of(2) { "F" } else { "M" };
                json!({
                    "id": r.id,
                    "statusKey": r.id,
                    "name": r.name,
                    "role": r.desc,
                    "emoji": r.emoji,
                    "color": colors[i % colors.len()],
                    "gender": gender,
                    "branch": "UNASSIGNED",
                    "appearance": appearance_for(&r.id),
                })
            })
            .collect(),
    )
}

/// Roster untuk `GET /api/agents` (bentuk mengikuti kontrak MVO).
pub fn roster(roles: &[Role]) -> Value {
    let ts = now();
    let agents: Vec<Value> = roles
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "statusKey": r.id,
                "providerKind": "office-agent",
                "providerType": "role",
                "providerAgentId": r.id,
                "provider": "office-agent",
                "capabilities": {},
                "workspace": "",
                "model": "",
                "available": true,
                "connectionState": "connected",
                "lastSeenAt": ts,
                "offlineSince": 0,
                "name": r.name,
                "emoji": r.emoji,
                "role": r.desc,
            })
        })
        .collect();
    json!({ "agents": agents })
}

// ---------- office config per user ----------

pub fn load_config(conn: &Connection, user_id: &str) -> Result<(Value, String), ApiError> {
    let saved: Option<(String, String)> = conn
        .query_row(
            "SELECT json, rev FROM office_config WHERE user_id = ?1",
            params![user_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match saved {
        Some((s, rev)) => {
            let cfg = serde_json::from_str(&s)
                .map_err(|e| ApiError::Internal(format!("config kantor rusak: {e}")))?;
            Ok((cfg, rev))
        }
        None => {
            let mut cfg: Value = serde_json::from_str(DEFAULT_CONFIG)
                .map_err(|e| ApiError::Internal(format!("default config rusak: {e}")))?;
            cfg["agents"] = role_agents(&effective_roles(conn, user_id)?);
            Ok((cfg, "0".into()))
        }
    }
}

pub fn save_config(
    conn: &Connection,
    user_id: &str,
    cfg: &Value,
) -> Result<String, ApiError> {
    let s = serde_json::to_string(cfg)
        .map_err(|e| ApiError::Internal(format!("serialisasi config gagal: {e}")))?;
    let rev = rev_of(s.as_bytes());
    conn.execute(
        "INSERT INTO office_config (user_id, json, rev, updated_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(user_id) DO UPDATE SET json = ?2, rev = ?3, updated_at = ?4",
        params![user_id, s, rev, now()],
    )?;
    Ok(rev)
}

// ---------- presence (`GET /status`) ----------

fn entry(state: &str, task: &str) -> Value {
    json!({
        "state": state,
        "task": task,
        "updated": now(),
        "source": "office-agent",
        "activeRunCount": if state == "working" { 1 } else { 0 },
        "activeToolCount": 0,
        "waitingApprovalCount": 0,
    })
}

/// Presence dibangun dari data nyata: tasks (Muse channel) + status konten,
/// untuk setiap role dari profil onboarding user.
pub fn presence(conn: &Connection, user_id: &str) -> Result<Value, ApiError> {
    let roles = effective_roles(conn, user_id)?;
    let tasks = crate::tasks::list_tasks(conn, user_id, None, None)?;
    let content = crate::social::list_content(conn, user_id, None, None)?;

    let mut map = Map::new();
    for r in &roles {
        let handles = |k: &str| r.kinds.iter().any(|x| x == k);

        let e = match tasks
            .iter()
            .find(|t| handles(&t.kind) && t.status == "in_progress")
        {
            Some(t) => entry("working", &t.title),
            None => {
                let pending = tasks
                    .iter()
                    .filter(|t| handles(&t.kind) && t.status == "pending")
                    .count();
                if pending > 0 {
                    entry("idle", &format!("{pending} brief menunggu"))
                } else if r.kinds.iter().any(|k| k == "publish") {
                    // Publisher: pantau status konten
                    match content.iter().find(|c| c.status == "publishing") {
                        Some(c) => entry("working", &format!("Publish: {}", c.title)),
                        None => {
                            let n = content.iter().filter(|c| c.status == "scheduled").count();
                            if n > 0 {
                                entry("idle", &format!("{n} konten terjadwal"))
                            } else {
                                entry("idle", "Jadwal kosong")
                            }
                        }
                    }
                } else if handles("analytics") {
                    entry("idle", "Memantau performa")
                } else if handles("affiliate") {
                    entry("idle", "Mengelola link & komisi")
                } else if handles("content") {
                    entry("idle", "Siap menerima brief")
                } else {
                    entry("idle", "Standby")
                }
            }
        };
        map.insert(r.id.clone(), e);
    }

    map.insert("_meetings".into(), json!([]));
    Ok(Value::Object(map))
}

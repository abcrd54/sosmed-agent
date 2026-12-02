//! Profil onboarding — template (Brand Management / Affiliate / Content Creator)
//! menentukan agent role di kantor dan skill brief Muse untuk user tersebut.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::ApiError;
use crate::store::now;

/// (id, nama tampil, deskripsi)
pub const TEMPLATES: &[(&str, &str, &str)] = &[
    ("brand", "Brand Management", "Kelola brand: voice, kalender konten, performa"),
    ("affiliate", "Affiliate Marketing", "Link, komisi, dan konten yang mengonversi"),
    ("creator", "Content Creator", "Produksi konten foto/video harian"),
];

pub const PLATFORMS: &[&str] = &["instagram", "tiktok", "youtube", "facebook", "threads"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub emoji: String,
    /// jenis task yang dikerjakan role ini (mapping ke tasks.kind)
    pub kinds: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub brief: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub templates: Vec<String>,
    pub brand_name: String,
    pub office_name: String,
    pub platforms: Vec<String>,
    pub roles: Vec<Role>,
    pub skills: Vec<Skill>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProfileInput {
    pub templates: Vec<String>,
    #[serde(default)]
    pub brand_name: String,
    #[serde(default)]
    pub office_name: String,
    #[serde(default)]
    pub platforms: Vec<String>,
}

// ---------- katalog role & skill per template ----------

fn role(id: &str, name: &str, desc: &str, emoji: &str, kinds: &[&str]) -> Role {
    Role {
        id: id.into(),
        name: name.into(),
        desc: desc.into(),
        emoji: emoji.into(),
        kinds: kinds.iter().map(|s| s.to_string()).collect(),
    }
}

fn skill(id: &str, name: &str, brief: &str) -> Skill {
    Skill { id: id.into(), name: name.into(), brief: brief.into() }
}

fn roles_for(template: &str) -> Vec<Role> {
    let common = vec![
        role("publisher", "Publisher", "Publishing & scheduling", "📤", &["publish"]),
        role("analyst", "Analyst", "Analytics & reporting", "📊", &["analytics"]),
    ];
    let mut roles: Vec<Role> = match template {
        "brand" => vec![
            role("brand-manager", "Brand Manager", "Strategi & voice brand", "🎯", &["other"]),
            role("content-creator", "Content Creator", "Ide & produksi konten", "🎨", &["content"]),
        ],
        "affiliate" => vec![
            role("affiliate-manager", "Affilo", "Affiliate & link", "🔗", &["affiliate"]),
            role("content-creator", "Content Creator", "Konten yang mengonversi", "🎨", &["content"]),
        ],
        "creator" => vec![
            role("content-creator", "Content Creator", "Produksi konten foto/video", "🎨", &["content"]),
            role("editor", "Editor", "Edit & finalisasi video", "🎬", &["other"]),
        ],
        _ => vec![],
    };
    roles.extend(common);
    roles
}

fn skills_for(template: &str) -> Vec<Skill> {
    match template {
        "brand" => vec![
            skill("brand-voice", "Brand voice & guideline", "Buat ringkasan tone of voice, do & don't, dan contoh caption untuk brand ini."),
            skill("competitor", "Riset kompetitor", "Riset 3 kompetitor utama: positioning, konten unggulan, celah yang bisa kita ambil."),
            skill("content-calendar", "Kalender konten bulanan", "Susun kalender konten 1 bulan untuk platform yang aktif, 3-4 post per minggu."),
            skill("brand-report", "Laporan performa brand", "Ringkas performa konten & engagement minggu ini, plus 3 rekomendasi."),
        ],
        "affiliate" => vec![
            skill("product-research", "Riset produk affiliate", "Cari 5 produk affiliate yang cocok dengan audiens kita, nilai komisinya."),
            skill("shortlink", "Bikin shortlink + tracking", "Buat link affiliate + shortlink campaign, siapkan struktur tracking-nya."),
            skill("conversion-content", "Konten yang mengonversi", "Buat 3 ide konten soft-selling dengan CTA ke link affiliate."),
            skill("commission-report", "Laporan komisi", "Rekap klik, konversi, dan komisi minggu ini + strategi optimasi."),
        ],
        "creator" => vec![
            skill("daily-ideas", "Ide konten harian", "Buat 7 ide konten untuk seminggu ke depan, sesuai platform yang aktif."),
            skill("caption-hashtag", "Caption + hashtag", "Buat caption + set hashtag untuk konten yang sedang diproduksi."),
            skill("video-edit", "Edit video pendek", "Susun naskah + shot list video pendek (30-60 detik) untuk platform utama."),
            skill("trend-research", "Riset trend", "Riset trend yang sedang naik di platform kita + cara adaptasinya."),
        ],
        _ => vec![],
    }
}

/// Gabungkan role & skill dari beberapa template (dedupe berdasarkan id).
pub fn derive_for_templates(templates: &[String]) -> (Vec<Role>, Vec<Skill>) {
    let mut roles: Vec<Role> = Vec::new();
    let mut skills: Vec<Skill> = Vec::new();
    for t in templates {
        for r in roles_for(t) {
            if !roles.iter().any(|x| x.id == r.id) {
                roles.push(r);
            }
        }
        for s in skills_for(t) {
            if !skills.iter().any(|x| x.id == s.id) {
                skills.push(s);
            }
        }
    }
    (roles, skills)
}

/// Role default untuk user yang belum onboarding (perilaku lama).
pub fn default_roles() -> Vec<Role> {
    roles_for("creator")
}

// ---------- CRUD profil ----------

pub fn get_profile(conn: &Connection, user_id: &str) -> Result<Option<Profile>, ApiError> {
    let row: Option<(String, String, String, String, String, String, i64, i64)> = conn
        .query_row(
            "SELECT templates, brand_name, office_name, platforms, roles_json, skills_json,
                created_at, updated_at
             FROM user_profile WHERE user_id = ?1",
            params![user_id],
            |r| {
                Ok((
                    r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?,
                    r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?,
                ))
            },
        )
        .optional()?;
    match row {
        Some((templates, brand_name, office_name, platforms, roles_json, skills_json, created_at, updated_at)) => {
            Ok(Some(Profile {
                templates: serde_json::from_str(&templates).unwrap_or_default(),
                brand_name,
                office_name,
                platforms: serde_json::from_str(&platforms).unwrap_or_default(),
                roles: serde_json::from_str(&roles_json).unwrap_or_default(),
                skills: serde_json::from_str(&skills_json).unwrap_or_default(),
                created_at,
                updated_at,
            }))
        }
        None => Ok(None),
    }
}

pub fn save_profile(
    conn: &Connection,
    user_id: &str,
    input: &ProfileInput,
) -> Result<Profile, ApiError> {
    if input.templates.is_empty() {
        return Err(ApiError::BadRequest("pilih minimal satu template".into()));
    }
    for t in &input.templates {
        if !TEMPLATES.iter().any(|(id, _, _)| id == t) {
            return Err(ApiError::BadRequest(format!(
                "template tidak dikenal: {t} (pilihan: brand, affiliate, creator)"
            )));
        }
    }
    for p in &input.platforms {
        if !PLATFORMS.contains(&p.as_str()) {
            return Err(ApiError::BadRequest(format!("platform tidak dikenal: {p}")));
        }
    }
    if input.platforms.is_empty() {
        return Err(ApiError::BadRequest("pilih minimal satu platform sosmed".into()));
    }

    let (roles, skills) = derive_for_templates(&input.templates);
    let ts = now();
    conn.execute(
        "INSERT INTO user_profile (user_id, templates, brand_name, office_name, platforms,
            roles_json, skills_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
         ON CONFLICT(user_id) DO UPDATE SET templates=?2, brand_name=?3, office_name=?4,
            platforms=?5, roles_json=?6, skills_json=?7, updated_at=?8",
        params![
            user_id,
            serde_json::to_string(&input.templates).unwrap_or_default(),
            input.brand_name.trim(),
            input.office_name.trim(),
            serde_json::to_string(&input.platforms).unwrap_or_default(),
            serde_json::to_string(&roles).unwrap_or_default(),
            serde_json::to_string(&skills).unwrap_or_default(),
            ts
        ],
    )?;
    get_profile(conn, user_id)?.ok_or_else(|| ApiError::Internal("profil baru tidak ditemukan".into()))
}

/// Manifest skill packs terpasang (worker/skills/manifest.json — dibaca Muse AI).
const SKILLS_MANIFEST: &str = include_str!("../../worker/skills/manifest.json");

/// Ringkasan katalog template untuk ditampilkan di form onboarding.
pub fn catalog() -> Value {
    let packs: Vec<Value> = serde_json::from_str(SKILLS_MANIFEST).unwrap_or_default();
    let mut packs_by_template = serde_json::Map::new();
    for t in ["brand", "affiliate", "creator"] {
        let list: Vec<Value> = packs
            .iter()
            .filter(|p| {
                p.get("templates")
                    .and_then(|x| x.as_array())
                    .map(|arr| arr.iter().any(|v| v.as_str() == Some(t)))
                    .unwrap_or(false)
            })
            .map(|p| {
                json!({
                    "id": p.get("id").cloned().unwrap_or(Value::Null),
                    "name": p.get("name").cloned().unwrap_or(Value::Null),
                    "category": p.get("category").cloned().unwrap_or(Value::Null),
                })
            })
            .collect();
        packs_by_template.insert(t.to_string(), Value::Array(list));
    }
    json!({
        "templates": TEMPLATES
            .iter()
            .map(|(id, name, desc)| json!({ "id": id, "name": name, "desc": desc }))
            .collect::<Vec<_>>(),
        "platforms": PLATFORMS,
        "packs": packs_by_template,
    })
}

-- Profil onboarding per user: template (brand/affiliate/creator) yang menentukan
-- agent role & skill Muse untuk user tersebut.
CREATE TABLE IF NOT EXISTS user_profile (
  user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  templates TEXT NOT NULL DEFAULT '[]',     -- JSON array: "brand" | "affiliate" | "creator"
  brand_name TEXT NOT NULL DEFAULT '',
  office_name TEXT NOT NULL DEFAULT '',
  platforms TEXT NOT NULL DEFAULT '[]',     -- JSON array: instagram | tiktok | youtube | facebook | threads
  roles_json TEXT NOT NULL DEFAULT '[]',    -- JSON array role agent (hasil generate dari template)
  skills_json TEXT NOT NULL DEFAULT '[]',   -- JSON array skill brief Muse (hasil generate)
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

-- Workspace = "project" (brand/klien) milik user. 1 user bisa punya BANYAK.
-- Catatan nama: UI menyebutnya "Project"; backend memakai "workspace" agar tidak
-- bentrok dengan papan "Projects" bawaan MVO (route /api/projects).
-- Menggeneralisasi `user_profile` (yang hanya 1 per user) menjadi banyak per user.
CREATE TABLE IF NOT EXISTS workspaces (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  templates TEXT NOT NULL DEFAULT '[]',   -- JSON array: "brand" | "affiliate" | "creator"
  platforms TEXT NOT NULL DEFAULT '[]',   -- JSON array platform aktif
  roles_json TEXT NOT NULL DEFAULT '[]',  -- role agent (derive dari templates)
  skills_json TEXT NOT NULL DEFAULT '[]', -- skill brief Muse (derive dari templates)
  archived_at INTEGER,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_workspaces_user ON workspaces(user_id);

-- Office canvas per workspace (menggantikan office_config yang ber-PK user_id).
CREATE TABLE IF NOT EXISTS workspace_office_config (
  workspace_id TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
  json TEXT NOT NULL,
  rev TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

-- Data brand di-scope ke workspace. DB kosong → ADD COLUMN aman (tanpa backfill).
-- FK tak bisa via ALTER di SQLite → simpan workspace_id TEXT, enforce di kode.
ALTER TABLE accounts ADD COLUMN workspace_id TEXT NOT NULL DEFAULT '';
ALTER TABLE content ADD COLUMN workspace_id TEXT NOT NULL DEFAULT '';
ALTER TABLE tasks ADD COLUMN workspace_id TEXT NOT NULL DEFAULT '';
ALTER TABLE affiliate_programs ADD COLUMN workspace_id TEXT NOT NULL DEFAULT '';
ALTER TABLE affiliate_links ADD COLUMN workspace_id TEXT NOT NULL DEFAULT '';
ALTER TABLE conversions ADD COLUMN workspace_id TEXT NOT NULL DEFAULT '';
ALTER TABLE publish_log ADD COLUMN workspace_id TEXT NOT NULL DEFAULT '';

CREATE INDEX IF NOT EXISTS idx_accounts_ws ON accounts(workspace_id);
CREATE INDEX IF NOT EXISTS idx_content_ws ON content(workspace_id, status);
CREATE INDEX IF NOT EXISTS idx_tasks_ws ON tasks(workspace_id);
CREATE INDEX IF NOT EXISTS idx_links_ws ON affiliate_links(workspace_id);
CREATE INDEX IF NOT EXISTS idx_conv_ws ON conversions(workspace_id);

-- Project aktif per sesi browser (Muse/agent token tetap user-level).
ALTER TABLE sessions ADD COLUMN active_workspace_id TEXT;

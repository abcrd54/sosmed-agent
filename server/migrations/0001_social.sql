-- Social data layer — schema awal (jangan ubah file ini setelah commit; tambah migrasi baru)
-- Scope: MULTI-USER — semua data di-scope per user (user_id). Isolasi penuh antar user.

CREATE TABLE IF NOT EXISTS users (
  id TEXT PRIMARY KEY,
  username TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL,                -- Argon2id PHC string
  role TEXT NOT NULL DEFAULT 'user',          -- owner (user pertama/admin instalasi) | user
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
  token TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);

CREATE TABLE IF NOT EXISTS accounts (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  platform TEXT NOT NULL,             -- instagram | tiktok | youtube | facebook | threads
  handle TEXT NOT NULL,
  display_name TEXT NOT NULL DEFAULT '',
  brand TEXT NOT NULL DEFAULT '',
  auth_json TEXT NOT NULL DEFAULT '{}',   -- token OAuth (rahasia; jangan bocorkan ke response)
  status TEXT NOT NULL DEFAULT 'active',  -- active | paused | error
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  UNIQUE(user_id, platform, handle)
);
CREATE INDEX IF NOT EXISTS idx_accounts_user ON accounts(user_id);

CREATE TABLE IF NOT EXISTS content (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  kind TEXT NOT NULL DEFAULT 'image',     -- image | video | carousel | text
  title TEXT NOT NULL DEFAULT '',
  caption TEXT NOT NULL DEFAULT '',
  hashtags TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'draft',   -- draft|in_review|approved|scheduled|publishing|published|failed
  scheduled_at INTEGER,
  published_at INTEGER,
  external_id TEXT,                       -- id post di platform setelah terbit
  source_task_id TEXT,                    -- task id dari worker/outbox hasil kerja Muse
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_content_user_status ON content(user_id, status);
CREATE INDEX IF NOT EXISTS idx_content_schedule ON content(scheduled_at);

CREATE TABLE IF NOT EXISTS assets (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  content_id TEXT REFERENCES content(id) ON DELETE CASCADE,
  kind TEXT NOT NULL DEFAULT 'image',     -- image | video | thumbnail | other
  path TEXT NOT NULL,                     -- path relatif terhadap vo-data/assets/<user_id>/
  meta_json TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_assets_user ON assets(user_id);

CREATE TABLE IF NOT EXISTS publish_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id TEXT NOT NULL,
  content_id TEXT NOT NULL,
  attempt INTEGER NOT NULL DEFAULT 1,
  ok INTEGER NOT NULL DEFAULT 0,
  detail TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS affiliate_programs (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  notes TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS affiliate_links (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  program_id TEXT REFERENCES affiliate_programs(id) ON DELETE SET NULL,
  code TEXT NOT NULL UNIQUE,              -- shortlink publik: /l/<code> (unik global)
  target_url TEXT NOT NULL,
  label TEXT NOT NULL DEFAULT '',
  content_id TEXT REFERENCES content(id) ON DELETE SET NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_links_user ON affiliate_links(user_id);

CREATE TABLE IF NOT EXISTS link_clicks (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  link_id TEXT NOT NULL REFERENCES affiliate_links(id) ON DELETE CASCADE,
  ts INTEGER NOT NULL,
  referer TEXT NOT NULL DEFAULT '',
  ua TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_clicks_link ON link_clicks(link_id);

CREATE TABLE IF NOT EXISTS conversions (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL,
  link_id TEXT REFERENCES affiliate_links(id) ON DELETE SET NULL,
  kind TEXT NOT NULL DEFAULT 'sale',
  amount REAL NOT NULL DEFAULT 0,
  commission REAL NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'pending', -- pending | confirmed | rejected
  note TEXT NOT NULL DEFAULT '',
  ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS analytics_daily (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  day TEXT NOT NULL,                      -- YYYY-MM-DD
  metrics_json TEXT NOT NULL DEFAULT '{}',
  UNIQUE(account_id, day)
);

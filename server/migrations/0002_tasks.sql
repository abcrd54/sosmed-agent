-- Tasks: kanal kerja Muse AI (brief masuk, hasil keluar) + scheduler publish.
-- Jangan ubah file ini setelah commit; tambah migrasi baru.

CREATE TABLE IF NOT EXISTS tasks (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind TEXT NOT NULL DEFAULT 'other',       -- content | publish | analytics | affiliate | other
  title TEXT NOT NULL DEFAULT '',
  brief TEXT NOT NULL DEFAULT '',           -- brief markdown untuk Muse
  status TEXT NOT NULL DEFAULT 'pending',   -- pending | in_progress | done | failed
  content_id TEXT REFERENCES content(id) ON DELETE SET NULL,
  result TEXT NOT NULL DEFAULT '',          -- ringkasan hasil kerja Muse
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_tasks_user_status ON tasks(user_id, status);
CREATE INDEX IF NOT EXISTS idx_tasks_content ON tasks(content_id);

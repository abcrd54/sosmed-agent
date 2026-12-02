-- Config kantor per user (office canvas MVO).
CREATE TABLE IF NOT EXISTS office_config (
  user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  json TEXT NOT NULL,
  rev TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

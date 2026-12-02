-- Agent token per user — kredensial untuk Muse AI (BYO-brain) terhubung ke Task API + assets.
-- Dipakai menggantikan login username/password: scoped, revocable, tidak pernah dipakai eskalasi.
-- Token mentah TIDAK disimpan — hanya SHA-256 hex-nya; token mentah ditampilkan sekali saat dibuat.

CREATE TABLE IF NOT EXISTS agent_tokens (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  token_hash TEXT NOT NULL,              -- SHA-256 hex dari token mentah (mentah tak pernah disimpan)
  prefix TEXT NOT NULL DEFAULT '',       -- beberapa karakter awal untuk identifikasi di UI (mis. "muse_1a2b")
  label TEXT NOT NULL DEFAULT '',        -- nama ingatan ("Muse VM utama", dll)
  created_at INTEGER NOT NULL,
  last_used_at INTEGER,                  -- diperbarui saat token dipakai
  revoked_at INTEGER                     -- NULL = aktif; terisi = dicabut
);
CREATE INDEX IF NOT EXISTS idx_agent_tokens_user ON agent_tokens(user_id);
CREATE UNIQUE INDEX IF NOT EXISTS idx_agent_tokens_hash ON agent_tokens(token_hash);

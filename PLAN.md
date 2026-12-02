# Office Agent — Rencana Adaptasi (v2)

Platform social media management (brand/bisnis, affiliate, content creator) berbasis
adaptasi **My Virtual Office** (AGPL-3.0, pemakaian pribadi).

**Atribusi:** frontend `web/office/` adalah turunan My Virtual Office (AGPL-3.0) —
lihat `THIRD_PARTY_NOTICES.md`. Repo ini berdiri sendiri tanpa checkout referensi.
**Target:** `E:\project\office-agent`

## 0. Arsitektur final (hybrid STB + VM Muse)

```
┌────────────────────────────┐         ┌─────────────────────────────────┐
│  STB (Armbian + Docker)    │         │  Muse Secure VM (Debian)        │
│  ─ Office server (MVO)     │◄───────►│  ─ Muse AI (agent, via akun)    │
│  ─ Social data layer       │  sync / │  ─ Worker repo (dioperasikan    │
│  ─ Publisher (API resmi)   │  tunnel ││    Muse: content creation,      │
│  ─ Scheduler + analytics   │         ││    render video, riset, dll)    │
│  Image < 100MB             │         │  ─ ffmpeg & tools berat         │
└────────────┬───────────────┘         └──────────────┬──────────────────┘
             │ LAN / tunnel                           │
             ▼                                        ▼
   Browser user (HP/laptop)                 WhatsApp (user ⇄ Muse)
   office UI, chat, dashboard

   Platform APIs: Meta Graph (IG/FB/Threads), YouTube, TikTok (outbound dari STB)
```

### Pembagian tugas

| Komponen | Lokasi | Tugas |
|---|---|---|
| **Office server** | STB Docker | UI kantor, data layer, scheduling, publish ke platform (API resmi), analytics, affiliate tracker |
| **Muse AI** | VM Muse | Semua handling kerja agent: bikin konten (foto/video/caption), riset, QA, perbaikan repo — dioperasikan lewat **WhatsApp** (akun, bukan API) |
| **Worker repo** | VM Muse (clone dari repo utama) | Kode kerja berat yang Muse jalankan/maintain — harus "jelas" untuk AI (lihat §5) |
| **User** | WhatsApp + browser | Instruksi ke Muse via WA; pantau kantor via browser |

### Kanal komunikasi (tidak ada public IP di kedua sisi)

- **STB ⇄ VM Muse:** mesh VPN **Tailscale** (atau ZeroTier) — jalan tanpa public IP,
  outbound-only, aman. Alternatif: Cloudflare Tunnel di STB kalau butuh akses dari luar.
  Fallback MVP: sinkronisasi lewat **git push/pull** (repo remote) — paling sederhana,
  Muse paham git dengan baik.
- **User ⇄ Muse:** WhatsApp (sudah tersedia di Muse).
- **Muse ⇄ Platform:** lewat worker repo + file hasil di folder sync (mis. `inbox/` di
  repo, atau volume bersama via Tailscale). **Bukan API** — Muse menyerahkan hasil kerja
  sebagai file + commit/pesan WA.

### Realita & batasan (wajib tahu)

1. **Muse tidak punya API publik** — integrasi = akun + WhatsApp + VM. Orkestrasi lewat
   chat punya latensi & keandalan terbatas; desain harus tahan pesan hilang/duplikat
   (idempotent task, konfirmasi eksplisit via file hasil, bukan "kata-kata" di WA).
2. **Muse VM tanpa public IP** → tidak bisa menerima koneksi masuk; semua koneksi harus
   outbound dari VM (Tailscale/git).
3. **ToS WhatsApp:** jangan pakai automation tidak resmi (Baileys/whatsapp-web.js) untuk
   akun utama. Untuk MVP: **user berinteraksi langsung dengan Muse via WA**, platform
   tidak otomatisasi WA. Kalau nanti butuh kanal WA untuk platform, pakai WhatsApp
   Business API resmi.
4. **Publish ke sosmed tetap lewat API resmi dari STB** (Meta Graph, YouTube, TikTok)
   — lebih andal & legal daripada browser automation. Muse menyiapkan materinya,
   platform yang mengeksekusi publish.
5. Muse free tier ada batas token/minggu — desain tugas harus efisien, cache hasil.

## 0b. Multi-user (scope per user)

Keputusan: **self-hosted bersama** (satu instalasi STB untuk beberapa user),
**isolasi data penuh per user**, **Muse & office per user**.

- **Auth asli**: tabel `users` + `sessions`, password Argon2id, cookie `HttpOnly`.
  User pertama = `owner` (admin instalasi), sisanya `user`.
- **Row-level scoping**: semua tabel data punya `user_id`; setiap query & endpoint
  `/api/*` di-scope ke user dari sesi login (extractor `AuthUser` di `server/src/auth.rs`).
  User A tidak bisa melihat/mengubah data user B.
- **Pengecualian publik**: shortlink `/l/<code>` (kode unik global, klik tercatat ke
  pemilik link) dan `/health`.
- **Channel Muse per user**: `worker/inbox/<username>/<task-id>/` →
  `worker/outbox/<username>/<task-id>/`. Brief, hasil, dan konfirmasi tidak bercampur.
- **Office per user**: tiap user punya kantor virtual & agent-nya sendiri
  (config office di-scope `user_id`, menyusul di fase frontend).
- **Token platform** (OAuth IG/TikTok/YT) milik per user. **Keputusan BYO-Muse
  (2026-12-02):** kredensial konektor platform disimpan **di sisi Muse user**,
  bukan di server — server tak pernah jadi honeypot token semua user. Kolom
  `accounts.auth_json` dibiarkan kosong untuk model ini (metadata non-rahasia saja).
- **Agent token per user** (tabel `agent_tokens`): Muse terhubung pakai token
  (scoped Task API + assets, revocable, hash SHA-256 di DB), **bukan** password
  user. Dibuat/dicabut lewat dashboard *Connect Muse* (cookie-only, anti-eskalasi).
  Lihat `docs/MUSE-CONNECT.md`.
- **Scheduler global**, tapi antrian publish per user (konten membawa `user_id`).
- **Skala**: SQLite row-level cukup untuk puluhan user di STB. Kalau suatu saat jadi
  SaaS publik: pertimbangkan DB per user + review AGPL lagi.

## 1. Fondasi yang diturunkan dari UI My Virtual Office (atribusi: THIRD_PARTY_NOTICES.md)

| Subsystem | Lokasi di MVO | Nilai untuk kita |
|---|---|---|
| Office renderer 2D + 3D | `app/game.js`, `app/stack/` | Visual kantor — jalan di browser, bukan di STB |
| Chat pipeline universal | `chat.js` + `chat-*.js` + `office_chat_bridge.py` | Jendela chat (nanti bisa dipakai untuk kanal WA) |
| Provider SDK | `app/providers/registry.py` | Kontrak adapter → dipakai untuk "platform connectors" sosmed |
| UI chrome, themes, setup wizard | `ui-modern.js`, `setup.html`, dst | Langsung dipakai |
| Projects board | `projects.js`, `project_store.py` | Content calendar / campaign board |
| Data layer JSON+SQLite per data dir | pola `/data` | Entity diganti: accounts, content, schedule, affiliate, analytics |

**Dibuang:** Node provider-layer (OpenClaw/Hermes) — hemat ~400MB+, SMS/Twilio, license
Lemon Squeezy (pakai `_VO_INT=1`), tests/website/docs tidak masuk image Docker.

## 2. Apa yang dibangun baru

### A. Social Data Layer (`app/social/`)
- **accounts** — akun IG/TikTok/YT/FB/Threads per brand, OAuth tokens
- **content** — draft → asset → caption → approval → terjadwal → terbit
- **schedule** — kalender editorial, auto-publish, retry/publish log
- **affiliate** — link/campaign, shortlink redirector `/l/<code>`, konversi & komisi
- **analytics** — snapshot metrik harian, trend, laporan
- **assets** — library foto/video (hasil kerja Muse), versi & thumbnail

### B. Platform Connectors (dari STB, API resmi)
Meta Graph (IG Business/FB Pages/Threads — satu app Meta), YouTube Data+Analytics API,
TikTok Content Posting API. OAuth per akun. Butuh akun developer per platform (PR izin).

### C. Muse Work Channel (`worker/` — repo yang "jelas untuk Muse AI")
- Struktur kerja berat yang Muse operasikan di VM-nya: `worker/content/` (pipeline
  foto/video via ffmpeg), `worker/scripts/` (CLI kecil dengan `--help` + output JSON),
  `worker/inbox/`, `worker/outbox/`
- Konvensi kerja: setiap tugas = satu folder brief di `worker/inbox/<task-id>/`
  (brief.md + aset), hasil = `worker/outbox/<task-id>/` + ringkasan WA
- Muse memakai model/gambar/video bawaannya sendiri — platform tidak butuh API AI

### D. Agent Roles & Office
- Role: **Content Creator** (via Muse), **Publisher**, **Analyst**, **Affiliate Manager**
- Desk monitor/chips menampilkan status tugas Muse (dari file hasil, bukan WA)
- Office Life: "Post tayang!", "Konten dari Muse masuk", standup performa harian

## 3. Fase pengerjaan

| Fase | Isi | Status |
|---|---|---|
| **0. Fondasi** | Repo berdiri sendiri (tanpa checkout referensi), restrukturisasi, dokumentasi AGENTS.md/README/MUSE.md | ✅ |
| **1. Backend Rust skeleton** | `server/` axum + SQLite: auth multi-user (Argon2 + sesi + isolasi per user), schema social layer, CRUD accounts/content, calendar, affiliate shortlink + klik tracking, analytics summary, scheduler stub | ✅ smoke test lulus |
| **2. Muse Work Channel** | Task API (list/create/claim/complete) + mirror brief/report ke `worker/inbox\|outbox/<user>/<task-id>/` + CLI `worker/scripts/task.py` | ✅ |
| **3. Frontend MVP** | `web/` — login, dashboard, konten, kalender editorial, akun, affiliate (+konversi), tugas Muse | ✅ |
| **4. Connector platform** | Meta Graph (IG/FB/Threads), YouTube, TikTok — OAuth, publish, insights | 🟡 **dieksekusi Muse AI** (BYO-Muse). Mulai: konektor Meta `worker/scripts/publish.py` (IG+FB, dry-run default) + brief publish ter-enrich (platform/akun/`content_id`/blok `MUSE-PUBLISH`); runbook `docs/CONNECTOR-META.md`. TikTok/YT/Threads menyusul |
| **5. Scheduling & multi-akun** | Scheduler → task `publish` idempoten untuk Muse; konten `scheduled` → `publishing` → `published` via task complete | ✅ |
| **6. Affiliate & analytics lengkap** | Shortlink + klik, konversi/komisi, stats per link, summary | ✅ (insights platform menyusul via Muse) |
| **7. Platform lain** | TikTok, YouTube, FB, Threads | ⬜ Muse AI |
| **8. Office canvas** | UI MVO utuh di `web/office/` (office canvas 2D/3D, editor, studio, office life) + endpoint protokol MVO: `/api/office-config` (rev + conflict), `/api/agents`, `/status` presence per user dari data nyata (tasks+content), `/vo-config`, `/api/license` | ✅ |
| **9. Deploy hybrid** | Dockerfile musl ARM64 + compose (siap build); Tailscale STB ⇄ VM Muse; sinkronisasi worker. Reachability Muse eksternal: Cloudflare Tunnel (`deploy/cloudflared/`) / VPS / Tailscale — `docs/REACHABILITY.md` | 🟡 siap diuji di STB |
| **10. BYO-Muse connect** | Agent token per user (generate/revoke) + extractor `AgentOrUser` (Task API + assets), dashboard *Connect Muse*, `task.py` pakai `VO_TOKEN`, `docs/MUSE-CONNECT.md` | ✅ |
| **11. Setup di dalam pixel** | Keputusan user: semua setup lewat pixel office, bukan dashboard terpisah. Overlay `web/office/sosmed/overlay.{js,css}` (namespace `sm*`) — launcher "Setup Sosmed" + panel akun/konten/kalender/affiliate/tugas/Connect Muse, konsumsi token `--vo-*`, tanpa menyentuh `game.js`. Dashboard `/app` jadi cadangan | ✅ |
| **12. Project (brand/klien)** | 1 user bisa punya BANYAK project. Entitas `workspaces` (UI: "Project"; backend "workspace" agar tak bentrok papan MVO). `accounts`/`content`/`tasks`/`affiliate`/`conversions` + office di-scope `workspace_id`; project aktif per sesi (extractor `WorkspaceUser`). Onboarding = "Buat project"; pemilih project di Setup Sosmed. Muse/agent token tetap **user-level** (1 Muse banyak project; task bawa `workspace_id`) | ✅ |

## 4. Keputusan teknis

- **Backend: Rust** (axum + tokio + rusqlite bundled). Alasan: target STB ARM64 yang
  lemah + budget 6,5GB — satu binary statis, RAM minimal, image Docker < 30MB, tanpa
  runtime dependency. Dev di Windows native tanpa masalah kompatibilitas.
- **Frontend:** JavaScript (adaptasi MVO) — office canvas & UI chrome tetap dipakai.
- **Deploy STB:** Docker dari binary `aarch64-unknown-linux-musl` (distroless/scratch).
  Data di volume `vo-data/` (idealnya SD/USB). CI check ukuran image.
- **Deploy VM Muse:** worker repo + tools berat (ffmpeg) dioperasikan Muse.
- **Penyimpanan:** SQLite (semua data; skema di `server/migrations/`).
- **Secrets:** kolom/file terpisah, tidak pernah dikirim ke response API / git.
- **Scheduler:** background task tokio di `server/src/scheduler.rs` — dipisah dari
  request handler; eksekusi publish menyusul saat connector siap.

## 5. Konvensi "repo jelas untuk Muse AI"

- `AGENTS.md` di root: peta repo, cara menjalankan tiap bagian, konvensi inbox/outbox,
  aturan keamanan (jangan sentuh secrets, jangan publish tanpa approval)
- Setiap script CLI punya `--help`, output JSON di stdout, exit code jelas
- Brief tugas selalu terstruktur (template `worker/inbox/_template/`)
- Dokumentasi keputusan di `docs/` (Muse bisa membaca & melanjutkan)

## 6. Risiko

- Orkestrasi lewat WA & file-sync tidak real-time — desain harus async & idempotent
- ToS platform sosmed: wajib API resmi untuk publish; approval app Meta/Google/TikTok
  bisa lambat → fallback "reminder publish manual" untuk MVP
- Batas token Muse free tier → tugas efisien, hasil di-cache di repo
- AGPL: aman untuk pribadi; kalau suatu saat dipublikasikan/dijual, source wajib dibuka
- Backend Rust ditulis baru — risiko utama bukan monolith lagi, tapi kecocokan API
  dengan frontend MVO yang diadaptasi (port bertahap, endpoint ditulis sesuai kebutuhan
  frontend yang dipakai saja)

# Office Agent — Rencana Adaptasi

Platform social media management (brand/bisnis, affiliate, content creator) berbasis
adaptasi **My Virtual Office** (AGPL-3.0, dipakai pribadi — tidak ada kewajiban buka
source selama tidak didistribusikan/dipublikasikan sebagai layanan).

**Sumber referensi:** `E:\project\my-virtual-office` (v0.13.1, sudah di-clone)
**Target:** `E:\project\office-agent`

## 1. Apa yang dipakai ulang dari MVO

| Subsystem | Lokasi di MVO | Nilai untuk kita |
|---|---|---|
| Office renderer 2D (pixel canvas) | `app/game.js` (29k ln) + office-life/ | **Langsung dipakai** — visual kantor, karakter agent, meja, animasi kerja |
| Office renderer 3D (WebGL2 sprite-stack) | `app/stack/` (8k ln) | Opsional, sudah built-in |
| Chat pipeline (streaming, approvals, tool feed) | `chat.js` + `chat-*.js` + `office_chat_bridge.py` | **Langsung dipakai** — jendela chat universal untuk semua agent |
| Provider SDK (adapter contract + universal events) | `app/providers/registry.py` + `docs/PROVIDER-SDK.md` | **Dipakai + diperluas** jadi "network adapter" sosmed |
| Agent harness runners (Codex/Claude Code/OpenCode CLI) | `app/providers/codex.py`, `claude_code.py`, `opencode.py` | **Langsung dipakai** — agent AI yang mengerjakan tugas nyata |
| UI chrome (windows, dock, themes, setup wizard) | `ui-modern.js`, `ui-themes.js`, `setup.html` | **Langsung dipakai** |
| Projects board (kanban + workflow) | `projects.js` + `project_store.py` | **Dipakai** — jadi content calendar / campaign board |
| Data layer flat JSON/SQLite di satu data dir | `/data` (`office-config.json`, `projects.json`, dst) | Pola dipakai, entity-nya diganti |

**Dibuang / dinonaktifkan:** SMS/Twilio panel, Hermes platform plugin, tournament/darts/pong
(bisa dibiarkan saja mati), OpenClaw gateway (opsional), license Lemon Squeezy
(pakai `_VO_INT=1` developer mode — resmi didukung, tidak perlu patch).

## 2. Apa yang dibangun baru

### A. Social Data Layer (`app/social/`) — inti platform baru
Entity baru, pola penyimpanan mengikuti MVO (JSON atomik + SQLite):
- **accounts** — akun IG/TikTok/YT/FB/Threads per brand, OAuth tokens, status koneksi
- **content** — post draft → asset (foto/video) → caption/hashtag → approval → terjadwal → terbit
- **schedule** — kalender editorial, slot waktu per akun, retry/publish log
- **affiliate** — link/campaign, shortlink redirector (`/l/<code>`) untuk click tracking,
  conversion & komisi (manual import / postback), laporan per campaign
- **analytics** — snapshot metrik harian per platform (reach, engagement, followers,
  views), trend & laporan
- **assets** — library foto/video hasil generate/edit, versi & thumbnail

### B. Platform Connectors (adapter per platform, kontrak mirip Provider SDK)
Realita API resmi (wajib daftar developer app + OAuth, per platform):

| Platform | API | Bisa |
|---|---|---|
| Instagram (Business/Creator) | Instagram Graph API (Meta) | publish foto/video/carousel/reels, insights, komentar |
| Facebook Pages | Graph API (Meta) | publish + insights |
| Threads | Threads API (Meta) | publish + insights |
| YouTube | Data API v3 + Analytics API | upload video/shorts, analytics |
| TikTok | Content Posting API + Display API | upload video, insights (perlu app review) |

Catatan: **browser automation ilegal ToS & rapuh** — tidak dipakai. Butuh akun
developer Meta (satu app bisa untuk IG/FB/Threads) + Google Cloud (YouTube) +
TikTok for Developers. Ini PR akun/izin, bukan coding.

### C. Content Creation Pipeline (foto/video AI)
- Tool agent: generate gambar (API: OpenAI Images / Replicate / Stable Diffusion
  lokal), assembly video (ffmpeg: slideshow, b-roll, subtitle burn), caption &
  hashtag generator (LLM via harness agent), resize/re-encode per platform
- Diekspos sebagai **skills** untuk agent (MVO punya Skills library bawaan) supaya
  agent bisa bikin konten end-to-end lewat chat
- Output masuk `assets`, lalu ke `content` untuk di-review & dijadwalkan

### D. Agent Roles & Office Integration
- Role agent: **Content Creator**, **Publisher/Scheduler**, **Analyst**, **Affiliate Manager**
- Desk monitor & chips menampilkan kerja nyata: "render video…", "posting ke IG…",
  "narik analytics…"
- Office Life events: "Post tayang!", "Campaign affiliate capai target", standup harian
  berisi ringkasan performa

### E. Dashboard & Reporting
- Halaman baru memakai window chrome MVO: Analytics dashboard, Affiliate report,
  Content calendar (ganti/berdampingan dengan Projects board)

## 3. Fase pengerjaan

| Fase | Isi | Status |
|---|---|---|
| **0. Fondasi** | Copy MVO ke office-agent, git init, jalanin lokal (Python + Node), setup wizard, unlock `_VO_INT=1`, hubungkan 1 harness (OpenCode) | ⬜ |
| **1. Social Data Layer** | Module `app/social/`, entity + storage + API endpoints dasar, halaman stub | ⬜ |
| **2. 1 platform jalan penuh** | Connector Instagram (Graph API) end-to-end: OAuth, draft, schedule, publish, insights | ⬜ |
| **3. Content creation** | Tool generate foto/video + caption, integrasi ke chat agent & skills | ⬜ |
| **4. Scheduling & multi-akun** | Kalender editorial, auto-publish, multi-akun/brand | ⬜ |
| **5. Affiliate & analytics** | Shortlink tracker, konversi/komisi, dashboard analytics | ⬜ |
| **6. Platform lain** | TikTok, YouTube, Facebook, Threads (butuh approval app masing-masing) | ⬜ |
| **7. Office polish** | Role agent, office life events, branding ulang | ⬜ |

## 4. Keputusan teknis awal

- **Runtime:** Python 3.12 + Node 24 (sudah ada di mesin), tanpa Docker untuk
  development (Windows). Docker optional untuk deployment.
- **Server:** tetap `server.py` awalnya (monolith MVO), modul baru dipisah di
  `app/social/` supaya tidak makin menggembung. Refactor besar menyusul kalau perlu.
- **Penyimpanan:** SQLite untuk analytics/affiliate (data time-series), JSON atomik
  untuk config/content (pola MVO). Semua di `./vo-data`.
- **Secrets:** OAuth tokens & API keys di file terpisah (`provider-secrets.json`
  pattern MVO), tidak masuk git.
- **Auth harness agent:** mulai dari OpenCode (sudah ter-setup di mesin ini).

## 5. Risiko & catatan

- Approval app Meta/Google/TikTok bisa lambat → mulai dengan 1 platform (IG) + mode
  "publish manual reminder" sebagai fallback.
- `server.py` 23k baris monolith → modul baru WAJIB terpisah, jangan menambah routing
  berpencar.
- AGPL: aman untuk pribadi; kalau suatu saat mau dijual/dipublikasikan, source wajib
  dibuka — pertimbangkan sebelum investasi besar di fork ini.

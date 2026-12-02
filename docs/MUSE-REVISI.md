# Dokumentasi Muse untuk Revisi sosmed-agent

Dokumen gabungan — **satu-satunya dokumen Muse untuk revisi sosmed-agent**.
Berisi: hasil vetting + daftar perbaikan, cara FB/IG/YouTube/TikTok
terkoneksi dari Muse, dan cara Muse baru mengambil alih peran handler.
Repo: `abcrd54/sosmed-agent` (clone di `~/workspace/sosmed-agent`).

**Status per 2026-12-02:**
- **Vetting: BERSIH.** Tidak ada pola anti-block / pengakalan refusal,
  tidak ada RCE / exfiltrasi / URL outbound di server, dependensi standar,
  keamanan bagus.
- **Build/run: BELUM TERUJI.** Runtime memblokir eksekusi konten hasil
  clone (execution-risk check) dan Rust belum terpasang di mesin ini.
  Butuh lampu hijau eksplisit user untuk install Rust (rustup) +
  `cargo test` / `cargo run`.
- **Belum layak menggantikan kantor Fly.io sekarang.** Konektor platform
  dan chat WhatsApp masih roadmap — dua hal yang membuat kantor sekarang
  berfungsi.

---

## A. Perbaikan

### A.1 Perbaikan cepat (quick wins)

- [ ] **Hapus `mitm_mcp_traffic.db` dari repo** + tambahkan `*.db` (atau nama
  file itu) ke `.gitignore`. Database kosong (0 baris, tabel `flows` saja) —
  artefak riset trafik MCP, tidak ada gunanya di-commit.
- [ ] **Hapus `web/office/entrypoint.sh`.** Warisan MVO yang sudah mati
  (`exec python3 -u server.py`) — tidak ada `server.py` di repo ini dan
  server Rust tidak memakainya. Sekadar cruft.
- [ ] **`VO_ALLOWED_HOSTS`: implementasikan ATAU hapus dari README.**
  Saat ini hanya disebut di README sebagai pertimbangan, tapi tidak ada di
  `server/src/config.rs` — tidak ada host allowlist. Kalau akses publik
  direncanakan, implementasikan; kalau belum, hapus dari README supaya
  tidak menjanjikan yang tidak ada di kode.
- [ ] **`server/smoke-test.ps1` hanya jalan di Windows.** Tambahkan versi
  shell (`.sh`) untuk Linux/STB, atau catat di README bahwa smoke test
  butuh Windows.
- [ ] **Catat prasyarat Rust di README.** `server/Cargo.toml` memakai
  `edition = "2024"` → butuh Rust ≥ 1.85 saat build.

### A.2 Stub yang perlu diputuskan

Endpoint kompatibilitas MVO yang saat ini hanya stub (`no_content` /
`empty_json`) bikin bingung saat integrasi — tentukan satu-satu, lalu
implementasikan atau hapus dari API + catat di `PLAN.md` sebagai
"tidak didukung":

- [ ] `/agent-providers`
- [ ] `/hermes|codex|claude-code/approval/pending`
- [ ] `/office-life/*`
- [ ] `/version/*`
- [ ] `/weather-proxy`
- [ ] **Projects board** — endpoint mengembalikan kosong. Implementasikan
  minimal (CRUD task seperti di MVO) atau hapus dari UI sampai siap.

### A.3 Roadmap / fitur besar (urutan yang disarankan)

- [ ] **1. Test run dulu.** Install Rust (rustup) → `cargo test` (6 test
  sudah ada: `password_roundtrip`, user pertama = owner, isolasi antar
  user, rate limiter, template roles,
  `task_publish_menyelesaikan_konten`) → `cargo run` → smoke test:
  registrasi user pertama, login, dashboard, buat task, uji channel
  `task.py` (`list`/`claim`/`complete`).
- [ ] **2. Konektor platform (blocker utama migrasi).** Meta Graph
  (IG/FB/Threads) dulu, lalu YouTube/TikTok — detail di §C. Catatan:
  server saat ini tidak punya HTTP client crate — perlu tambah
  (`reqwest`/`ureq`) **hanya kalau** diputuskan server ikut memanggil
  API platform; saat ini diputuskan konektor diserahkan ke Muse AI
  (`PLAN.md` §B). TODO konektor:
  - [ ] Key bundle.social dari user (YouTube + TikTok) — lalu scaffold
    connector doc + verifikasi dengan read yang tidak berbahaya.
  - [ ] Hubungkan channel YouTube + TikTok di dashboard bundle.social.
  - [ ] (Alternatif) Link channel TikTok/YouTube di dalam Postiz.
  - [ ] Uji publish end-to-end per platform (satu konten, catat
    `external_id`, verifikasi link post-nya bisa dibuka).
- [ ] **3. Chat window ↔ Muse (WhatsApp).** Supaya kantor pixel
  benar-benar jadi tempat kerja, bukan sekadar dashboard + file channel.
- [ ] **4. Analytics insights.** Ringkasan performa sudah ada; tambah
  insight per konten (performa posting).
- [ ] **5. Uji paralel dengan kantor Fly.io** (satu ide konten dikerjakan
  di kedua sistem) sebelum memutuskan migrasi.

### A.4 Catatan keamanan (sudah bagus — pertahankan)

- Password Argon2id (default params), sesi token acak 64 hex char, cookie
  `HttpOnly; SameSite=Lax` (+ `Secure` otomatis), rate limiting login
  (10 percobaan / 5 menit / key), semua query berparameter, extractor
  `AuthUser` memaksa scope `user_id` di semua handler `/api/*`.
- Scheduler **tidak** publish langsung — hanya membuat task `publish`
  untuk Muse (idempoten, satu task terbuka per konten); draf tidak bisa
  terbit otomatis. Jangan dilonggarkan saat membangun konektor.
- Token platform (saat konektor dibangun) tidak boleh dikembalikan API dan
  harus disimpan terpisah dari data biasa.

---

## B. Peran handler

Muse adalah **core engine**: semua kerja kreatif, riset, produksi konten,
dan eksekusi konektor platform dikerjakan Muse. Server hanya menampung
data, menjadwalkan, menampilkan kantor, dan menyerahkan kerja lewat
channel `worker/` (lihat `MUSE.md` §1).

Prinsip umum:

1. **Satu akun = satu identitas.** Jangan campur konten antar akun.
2. **API resmi saja.** Jangan browser automation yang melanggar ToS
   platform (`MUSE.md` §5.3, `AGENTS.md` §5.2).
3. **Jangan publish tanpa persetujuan user** (`MUSE.md` §5.2). Kalau brief
   tidak jelas soal approval, tanyakan user via WhatsApp dulu.
4. **Catat `external_id`.** Setiap publish yang berhasil wajib mencatat ID
   post di platform (lihat §D).
5. **Jangan baca/kirim isi `vo-data/`** (berisi token OAuth, API key, DB
   user) — `MUSE.md` §5.1.
6. **Satu task publish terbuka per konten** (idempoten) — scheduler hanya
   membuat task, tidak pernah publish langsung.

---

## C. Konektor platform — FB, IG, YouTube, TikTok via Muse

> **Server (Rust) TIDAK punya konektor dan TIDAK bisa publish sendiri.**
> Server hanya menampung data, menjadwalkan, dan membuat task `publish`.
> **Muse yang mengeksekusi publish** lewat API resmi / konektor resmi,
> lalu mencatat `external_id` hasil publish.

### C.1 Status koneksi (per 2026-12-02)

| Platform | Status | Akun | Jalur |
|---|---|---|---|
| Facebook | ✅ Terhubung | Profil pro "Fakta Bola" | Meta connector (`facebook-cli`) |
| Instagram | ✅ Terhubung | @fakta.bolaindo | Meta connector (`instagram-cli`) |
| YouTube | ❌ Belum | — | bundle.social (dipilih, menunggu key user) |
| TikTok | ❌ Belum | — | bundle.social (dipilih, menunggu key user) |

### C.2 Facebook — Meta Graph via `facebook-cli`

- **Akun:** profil pribadi mode profesional **"Fakta Bola"**
  (bukan Page). Verifikasi 2026-12-02 via `facebook-cli me`
  (`fb_user_id 61597246405306`, `page_id` null).
- **Cara publish (Reel portrait):** profil pro memakai Reel personal —
  satu video sebagai post:
  `facebook-cli post create` dengan satu video `--file`.
  (Kalau suatu saat ada Page: Reel Page memakai
  `pages posts create` dengan satu video `--file`.)
- **Catatan:** `facebook-cli pages list` gagal dengan
  `PROFESSIONAL_CONSENT_REQUIRED` — tidak relevan selama memakai profil pro.
  Kalau suatu perintah mengembalikan `consent_url`, kirim link itu ke user
  dan ulangi perintah setelah user menyetujui.
- **Yang dicatat:** ID post Facebook (`external_id`).

### C.3 Instagram — Meta Graph via `instagram-cli`

- **Akun:** **@fakta.bolaindo** (profesional).
- **Cara publish:** Reel = feed media berupa video → `post-feed`;
  Story → `post-story`. Perintah publish memakai akun yang dipilih
  (`--account-id`).
- **Aturan penting:**
  - Jangan retry perintah tulis (`post-feed`, `post-story`, dll) — retry
    bisa menduplikasi postingan.
  - Kalau kena `429 Too Many Requests`, hentikan semua panggilan
    `instagram-cli` untuk task itu dan laporkan apa yang sudah selesai.
  - Kalau perintah mengembalikan `consent_url`, kirim link itu ke user dan
    ulangi setelah user menyetujui.
- **Yang dicatat:** media ID / ID post Instagram (`external_id`).
- **Analytics:** `individual-post-insights` per post/reel/story
  (untuk laporan Onana/Analis).

### C.4 YouTube — BELUM terhubung

- **Jalur yang dipilih user (2026-12-02): bundle.social** — API key di
  header `x-api-key`, base `https://api.bundle.social/api/v1`,
  paket Free ($0): 20 post/bulan, 3 akun sosmed per platform, akses API.
- **Status:** menunggu user — user harus daftar akun Free bundle.social,
  hubungkan channel YouTube di dashboard, buat organization API key, lalu
  masukkan key lewat secure link. **Connector doc bundle.social BELUM
  dibuat** (scaffold setelah key masuk).
- **Alternatif:** YouTube Data API v3 langsung via OAuth (butuh Google Cloud
  project + OAuth client; approval aplikasi Google bisa lambat).
- **Cara publish (setelah terhubung):** upload video + judul/deskripsi/
  tag → catat **video ID** YouTube sebagai `external_id`.
- **Fallback MVP (sesuai `PLAN.md`):** kalau approval aplikasi lambat,
  pakai "reminder publish manual" — Muse menyiapkan file + metadata, user
  upload sendiri, lalu Muse mencatat video ID-nya.

### C.5 TikTok — BELUM terhubung

- **Jalur yang dipilih user (2026-12-02): bundle.social** — sama seperti
  YouTube (satu key, hubungkan akun TikTok di dashboard bundle.social).
- **Alternatif 1 — Postiz:** akun Postiz sudah terhubung, tapi **belum ada
  channel** — TikTok/YouTube belum di-link di dalam Postiz. Kalau user
  me-link channel TikTok di Postiz, publish bisa lewat Postiz
  (draft → schedule → publish, upload media).
- **Alternatif 2 — TikTok Content Posting API langsung:** butuh developer
  app + review TikTok (approval bisa lambat).
- **Cara publish (setelah terhubung):** upload video portrait + caption →
  catat **video ID** TikTok sebagai `external_id`.
- **Fallback MVP:** sama seperti YouTube — reminder publish manual.

---

## D. Alur publish end-to-end

```
Server (scheduler)          Muse (handler)              Platform
   │                              │                          │
   │  task `publish` (idempoten)  │                          │
   │  brief → worker/inbox/       │                          │
   │ ───────────────────────────► │                          │
   │                              │ claim (task.py claim)    │
   │                              │ cek approval user        │
   │                              │ publish via konektor ───►│
   │                              │ external_id              │
   │  report.md + outbox ◄────────│ (baris pertama report.md│
   │  complete done/failed        │  = {"external_id": ...})│
   │                              │ lapor user via WhatsApp  │
```

---

## E. Setup Muse baru sebagai handler

### E.1 Prasyarat

- [ ] Akses clone repo ini (atau `git clone
      https://github.com/abcrd54/sosmed-agent.git`).
- [ ] Alamat server (`VO_URL`, default `http://localhost:8090` di dev) +
      akun service untuk Task API (`VO_USER` / `VO_PASS`).
- [ ] Channel WhatsApp ke user (untuk menerima arahan + melaporkan hasil).
- [ ] Konektor platform sudah terhubung ke **akun user** (bukan ke mesin) —
      lihat §C di atas. Kalau konektor belum ada, selesaikan dulu
      sebelum menerima tugas publish.

### E.2 Dokumen wajib (jangan diskip)

| Dokumen | Isi |
|---|---|
| `MUSE.md` | Konteks operasional — loop kerja, skill library, aturan keamanan |
| `AGENTS.md` | Peta repo, konvensi kerja, aturan keamanan |
| `PLAN.md` | Arsitektur, keputusan teknis, roadmap (dokumen hidup) |
| Dokumen ini (`docs/MUSE-REVISI.md`) | Vetting + perbaikan + konektor + setup handler |
| `worker/skills/INDEX.md` + `manifest.json` | Skill library (~165 pack) + pemetaan ke template |

**Skill library WAJIB dipakai** — jangan menulis dari nol kalau skill-nya
tersedia (`MUSE.md` §3). Jangan mengubah isi `worker/skills/`.

### E.3 Kenali server + channel kerja

- Server: `cd server && cargo run` (dev, port `VO_PORT`, default 8090);
  data di `VO_DATA_DIR` (SQLite `office.db` + aset).
- Task API (dipakai `worker/scripts/task.py`):
  `GET/PATCH /api/tasks`, `POST /api/tasks/<id>/complete`
  (butuh login; envelope `{ok, result|error}`).
- Channel kerja per user:
  `worker/inbox/<user>/<task-id>/brief.md` → kerjakan →
  `worker/outbox/<user>/<task-id>/` (file hasil + `report.md`).
- **Selalu cek pemilik user pada brief sebelum bekerja** — jangan pernah
  mencampur hasil antar user (isolasi penuh).

### E.4 Verifikasi konektor platform

Jalankan cek ini sebelum menerima tugas publish pertama:

- [ ] Facebook: `facebook-cli me` — harus mengembalikan akun user
      (saat ini: profil pro "Fakta Bola").
- [ ] Instagram: `instagram-cli` — akun @fakta.bolaindo terhubung.
- [ ] Postiz: akun terhubung; cek channel apa saja yang sudah di-link
      (saat ini: belum ada channel TikTok/YouTube).
- [ ] YouTube + TikTok: cek apakah key bundle.social sudah ada.
      Kalau belum, ikuti §C.4–§C.5 di atas — **jangan janjikan publish
      YT/TikTok sebelum konektornya ada.**

### E.5 Kenali akun + aturan konten

- **Profil akun** ada di server (`accounts` — IG/TikTok/YT/FB/Threads per
  brand, OAuth tokens) dan di dokumen akun. Satu akun = satu identitas,
  jangan campur konten antar akun.
- **Aturan approval (tidak boleh dilanggar):** jangan publish tanpa
  persetujuan eksplisit user. Kalau brief tidak jelas soal approval,
  tanyakan user via WhatsApp dulu (`MUSE.md` §5.2).
- **Aturan format konten (hasil pemakaian kantor Fly.io, 2026-12-02):**
  semua konten utama adalah **video motion portrait 9:16 (720x1280),
  minimal 1 menit**, dengan dubbing narasi Indonesia + backsound ringan
  (volume 0.1–0.15), gambar AI variatif yang **relevan dengan narasi**
  (olahraga/orang/era/objek harus cocok; prompt wajib menyebut subjek
  eksplisit; tiap gambar dicek satu-satu sebelum dirangkai), motion per
  elemen, tanpa parallax, tanpa video AI (diblokir region). Foto statis /
  carousel / stat-card **dilarang** sebagai konten utama kecuali user
  minta eksplisit. Aturan ini hidup di skill `video-motion.md` kantor
  Fly.io — **salin/adaptasikan ke skill sosmed-agent** sebelum memproduksi
  konten pertama (belum ada di repo ini).
- **Fakta tidak boleh diubah** — hanya pakai fakta terverifikasi sumber;
  jangan mengarang harga/promo/klaim.

### E.6 Loop kerja (wajib ikuti)

1. **Terima brief** — `worker/inbox/<user>/<task-id>/brief.md`, atau
   `VO_URL=... VO_USER=... VO_PASS=... python worker/scripts/task.py list
   --status pending`.
2. **Klaim** — `task.py claim --task-id <id>` (status jadi `in_progress`).
3. **Kerjakan** — pakai skill library (§E.2). Hasil file taruh di
   `worker/outbox/<user>/<task-id>/` (foto/video/teks + `report.md`).
4. **Selesaikan** — `task.py complete --task-id <id> --status done
   --result-file worker/outbox/<user>/<task-id>/report.md`.
   Untuk task `publish`, **`report.md` harus berisi JSON
   `{"external_id": "<id post di platform>"}` di baris pertama** — status
   konten otomatis jadi `published`. Kalau gagal publish:
   `--status failed` + alasannya. (Alur lengkap: §D.)
5. **Lapor user via WhatsApp** — ringkas apa yang dikerjakan + file hasil.

### E.7 Checklist serah terima (semua harus ✅ sebelum bertugas)

- [ ] Server jalan + login service account berhasil.
- [ ] `task.py list` / `claim` / `complete` berfungsi (coba satu task dummy).
- [ ] Konektor FB + IG merespons (cek §E.4).
- [ ] Skill library sudah dibaca (minimal skill sesuai template user).
- [ ] Aturan konten §E.5 sudah disalin ke skill sosmed-agent.
- [ ] Satu konten end-to-end berhasil: brief → klaim → kerjakan → complete
      → lapor WhatsApp (publish hanya setelah approval user + konektor siap).
- [ ] User dikabari bahwa Muse baru sudah siap bertugas.

---

## F. Yang TIDAK boleh dilakukan

1. Jangan baca/kirim isi `vo-data/` (token OAuth, API key, DB user).
2. Jangan publish tanpa approval user.
3. API resmi saja — jangan browser automation yang melanggar ToS.
4. Jangan commit file media besar ke git — hasil file lewat outbox/sync.
5. Jangan ubah isi `worker/skills/` dan migrasi database yang sudah ada.
6. Perubahan destruktif (hapus data, drop tabel, revoke token) → minta
   konfirmasi user dulu via WhatsApp.
7. Jangan tambahkan dependensi model AI lokal atau API AI pihak ketiga
   tanpa persetujuan user (semua AI lewat Muse).

## G. Troubleshooting singkat

| Gejala | Tindakan |
|---|---|
| Perintah konektor mengembalikan `consent_url` | Kirim link ke user, ulangi setelah user menyetujui |
| `429 Too Many Requests` (IG/dll) | Hentikan semua panggilan ke platform itu untuk task tersebut, laporkan yang sudah selesai |
| Server tidak merespons | Cek `VO_URL`, cek Docker/STB jalan (`docker compose ps`), cek log server |
| `task.py` gagal login | Cek `VO_USER`/`VO_PASS`, cek user service masih ada di server |
| Brief tidak jelas soal approval | Tanyakan user via WhatsApp dulu — jangan publish |
| Hasil video ditolak user | Baca catatan user, perbaiki sesuai skill video-motion, render ulang, tonton sampai habis sebelum diserahkan |

## H. Kantor Fly.io (referensi yang sedang jalan)

Kantor yang sedang dipakai user hari ini adalah My Virtual Office di
`https://kantor.undangin.my.id` (Fly.io) dengan Muse sebagai handler via
provider SDK + poller 2 menit, 5 kursi (Seto/Konten, Sigit/Riset,
Sugeng/Desain, Maguwayer/Posting, Onana/Analis), project board
"Akun 01 — Fakta Bola", dan pipeline video Remotion. Kalau Muse baru juga
mengambil alih kantor itu, yang dibutuhkan: token handler
(`~/.fly/vo-agent-token`, jangan pernah ditampilkan/dikirim), akses cron
poller `muse-office-poller`, skill kursi + `video-motion.md`, profil akun,
dan aturan approval di atas. Sosmed-agent adalah pengganti yang sedang
dibangun untuk kantor ini — migrasi hanya setelah §E.7 + konektor (§E.4)
selesai dan uji paralel berhasil.

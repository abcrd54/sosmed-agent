# AGENTS.md — Panduan untuk AI Agent (Muse AI & lainnya)

Repo ini adalah **platform social media management** (brand/bisnis, affiliate,
content creator) dengan visualisasi kantor pixel untuk para agent.
**Core engine: Muse AI** — baca `MUSE.md` untuk konteks operasional lengkap.
Arsitektur lengkap: `PLAN.md`.

## Peta repo

```
server/          Backend Rust (axum) — API, auth multi-user, scheduler, shortlink, katalog skill
web/office/      Office canvas (adaptasi turunan My Virtual Office, AGPL — lihat THIRD_PARTY_NOTICES.md)
web/office/sosmed/  Overlay setup in-office (KODE KITA, namespace sm*) — semua panel setup
                 (akun/konten/kalender/affiliate/tugas/Connect Muse) di dalam pixel.
                 Konsumsi token --vo-* (jangan hardcode warna); JANGAN edit game.js
web/app/         Dashboard admin cadangan (login, onboarding, konten, kalender, akun, affiliate, tugas Muse)
worker/          Kanal kerja Muse AI — per user: inbox/<user>/<task-id>/ → outbox/<user>/<task-id>/
worker/skills/   Skill library (SKILL.md packs dari GitHub, MIT) — mapping template di manifest.json
docs/            Dokumen keputusan & runbook
MUSE.md          KONTEKS OPERASIONAL Muse AI — core engine platform (WAJIB dibaca Muse)
PLAN.md          Rencana & arsitektur (dokumen hidup — update kalau ada perubahan)
THIRD_PARTY_NOTICES.md  Atribusi pihak ketiga (wajib dipertahankan)
vo-data/         Data runtime lokal (SQLite, config, secrets) — JANGAN commit, JANGAN baca secrets
```

## Skill library (worker/skills/)

~165 skill packs (format `SKILL.md` standar agentskills.io) terpasang per kategori
(`social-media/`, `marketing/`, `documents/`, `design/`), dipetakan ke template
onboarding lewat `worker/skills/manifest.json` (field `templates`).
- Saat mengerjakan task, **baca skill yang relevan** di `worker/skills/<kategori>/<skill>/SKILL.md`
  sesuai template user (lihat brief task) — jangan menulis dari nol kalau skill-nya ada.
- Skill = instruksi referensi. File hasil kerja tetap di `worker/outbox/<user>/<task-id>/`.
- Jangan mengubah isi skill packs; kalau perlu penyesuaian, tulis di report.
- Daftar lengkap: `worker/skills/INDEX.md`. Lisensi sumber: `worker/skills/licenses/`.

## Multi-user (WAJIB dipahami)

Platform ini **multi-user dengan isolasi penuh**, dan tiap user bisa punya
**banyak project** (brand/klien). Entitas `workspaces` (UI menyebutnya "Project";
backend "workspace" agar tak bentrok papan Projects bawaan MVO). Data brand
(`accounts`, `content`, `tasks`, `affiliate_*`, `conversions`) + office di-scope
`workspace_id`; project aktif disimpan di sesi (extractor `WorkspaceUser`). Muse/
agent token tetap **user-level** (1 Muse melayani semua project user; task bawa
`workspace_id`). Beberapa jalur internal (asset, scheduler, penyelesaian task)
tetap per `user_id`.
- Semua data (`accounts`, `content`, `affiliate_*`, `analytics_*`) punya `user_id` + `workspace_id`.
- Semua query & API **wajib** di-scope ke user pemilik sesi — jangan pernah menulis
  query tanpa filter `user_id` (kecuali lookup publik shortlink & scheduler global).
- Data antar user tidak boleh bercampur: file hasil kerja, aset (`vo-data/assets/<user_id>/`),
  channel Muse (`worker/inbox/<user>/`), dan konfirmasi WA.
- Register user pertama = `owner` (admin instalasi); owner mengelola instalasi,
  bukan data user lain.

## Cara menjalankan (dev)

```bash
cd server
cargo run            # backend di http://localhost:8090
cargo test           # jalankan test sebelum commit
cargo clippy         # harus bersih
```

Frontend dilayani statis oleh backend dari `web/` (lihat `server/src/main.rs`).

## Konvensi kerja

- **Output JSON** di stdout untuk semua script `worker/scripts/*.py` (atau `*.rs`):
  `{"ok": true, "result": ...}` atau `{"ok": false, "error": "..."}`. Exit code 0 = sukses.
- **Setiap script punya `--help`** yang menjelaskan input/output.
- **Format tugas** (brief) selalu mengikuti `worker/inbox/_template/brief.md`.
- **Hasil kerja** ditaruh di `worker/outbox/<user>/<task-id>/` dengan `report.md` ringkas:
  apa yang dilakukan, file yang dihasilkan, hal yang belum pasti. Brief masuk di
  `worker/inbox/<user>/<task-id>/`. Selalu periksa pemilik user dari brief — jangan
  mencampur hasil antar user.
- **Database**: migrasi = file SQL di `server/migrations/` + daftarkan di array
  `MIGRATIONS` di `server/src/store.rs` (ter-embed ke binary). Jangan ubah migrasi
  yang sudah commit — tambah yang baru.

## Aturan keamanan (WAJIB)

1. **Jangan baca, tulis, atau commit isi `vo-data/secrets/`** dan file `*.env` berisi kredensial.
2. **Jangan menjalankan publish ke platform sosmed** tanpa status `approved` di data content.
   Publish hanya lewat API resmi yang dijalankan server, jangan pernah browser automation.
3. **Jangan commit file besar** (video/foto) ke git — aset masuk `vo-data/assets/` (di-gitignore).
4. **Jangan hapus/overwrite kerja di `worker/outbox/`** yang belum diproses.
5. Perubahan destruktif (hapus data, drop tabel, revoke token) → konfirmasi dulu ke user via WA.

## Konteks target deploy

- Backend jalan di **Docker STB (ARM64, Armbian)** dengan budget 6,5GB total internal.
  Image harus kecil (binary musl statis, tanpa dependency runtime besar).
- Kerja berat (render video, content creation AI) terjadi di **VM Muse AI**, bukan di STB.
- Semua AI = lewat Muse AI (akun + WhatsApp + VM). **Jangan tambahkan dependensi model AI lokal**
  atau API AI pihak ketiga tanpa persetujuan user.

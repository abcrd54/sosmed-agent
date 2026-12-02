# Office Agent (sosmed-agent)

Platform social media management untuk brand/bisnis, affiliate, dan content creator
(foto/video), dengan visualisasi kantor pixel tempat para agent bekerja.

**Core engine: [Muse AI](MUSE.md)** — semua kerja kreatif, produksi konten, dan
eksekusi publish ke platform sosmed dikerjakan Muse AI (via WhatsApp + VM Muse).
Platform menampung data, menjadwalkan, dan menampilkan kerja Muse di kantor.

- **[MUSE.md](MUSE.md)** — konteks operasional Muse AI (loop kerja, skill library, aturan)
- **[PLAN.md](PLAN.md)** — arsitektur & rencana
- **[AGENTS.md](AGENTS.md)** — aturan repo untuk AI agent

## Ringkas

| Bagian | Isi |
|---|---|
| `server/` | Backend **Rust** (axum + SQLite): auth multi-user, API konten/kalender/affiliate/analytics, scheduler → task untuk Muse, shortlink tracker |
| `web/office/` | Kantor pixel 2D/3D — agent role bekerja real-time mengikuti aktivitas (turunan My Virtual Office, lihat [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)) |
| `web/app/` | Dashboard admin: onboarding template (Brand / Affiliate / Content Creator), konten, kalender, affiliate, tugas Muse |
| `worker/` | Kanal kerja Muse AI — `inbox/<user>/<task-id>/` → `outbox/<user>/<task-id>/` |
| `worker/skills/` | **165 skill packs** (SKILL.md, MIT) dari GitHub — sosmed, marketing, dokumen, desain |

## Menjalankan (dev)

```bash
cd server
cargo run
# kantor:  http://localhost:8090
# dashboard: http://localhost:8090/app/
```

## Deploy

Target: Docker di STB (Armbian ARM64), image kecil; data di volume `vo-data/`.

```bash
docker buildx build --platform linux/arm64 -t office-agent:latest .
docker compose up -d
```

## Alur singkat

1. User daftar → pilih **template** (Brand / Affiliate / Content Creator) →
   agent role & skill Muse disesuaikan otomatis.
2. User membuat konten/tugas di dashboard → brief masuk `worker/inbox/`.
3. **Muse AI** mengerjakan (memakai skill library) → hasil di `outbox/` →
   status berubah live di kantor pixel.

## Lisensi

Kode orisinal (`server/`, `web/app/`, `worker/`) untuk pemakaian pribadi.
`web/office/` adalah turunan My Virtual Office (**AGPL-3.0**) dan
`worker/skills/` berlisensi **MIT** — lihat
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

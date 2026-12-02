# Office Agent

Platform social media management untuk brand/bisnis, affiliate, dan content creator
(foto/video), dengan visualisasi kantor pixel tempat para agent bekerja.

- **Arsitektur & rencana:** [PLAN.md](PLAN.md)
- **Panduan untuk AI agent:** [AGENTS.md](AGENTS.md)

## Ringkas

| Bagian | Isi |
|---|---|
| `server/` | Backend **Rust** (axum + SQLite): API, scheduler publish, connector platform sosmed (Meta/YouTube/TikTok), analytics, affiliate shortlink tracker |
| `web/` | Frontend adaptasi [My Virtual Office](https://github.com/eliautobot/my-virtual-office): office canvas 2D/3D, dashboard, content calendar |
| `worker/` | Kanal kerja **Muse AI** (agent via WhatsApp + VM): brief di `inbox/`, hasil di `outbox/` |
| `reference/mvo/` | Sumber My Virtual Office v0.13.1 (AGPL-3.0) sebagai referensi |

## Menjalankan (dev)

```bash
cd server
cargo run
# buka http://localhost:8090
```

## Deploy

Target: Docker di STB (Armbian ARM64), image statis kecil; data di volume `vo-data/`.
Detail di PLAN.md §4.

## Lisensi

Kode orisinal di `server/`, `web/` (adaptasi), `worker/` untuk pemakaian pribadi.
Materi dari My Virtual Office (di `reference/mvo/` dan turunannya) berlisensi
**AGPL-3.0** — lihat `reference/mvo/LICENSE`.

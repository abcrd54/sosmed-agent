<div align="center">

# 🏢 Office Agent — `sosmed-agent`

**Platform social media management berbasis AI agent dengan visualisasi kantor pixel.**

Kelola brand, affiliate, dan content creator dalam satu kantor virtual —
para agent bekerja real-time, dan kamu bisa melihat, mengarahkan, dan
mengawasi mereka seperti tim sungguhan.

![Rust](https://img.shields.io/badge/backend-Rust-DEA584?logo=rust&logoColor=white)
![License](https://img.shields.io/badge/license-AGPL--3.0-blue)
![Docker](https://img.shields.io/badge/docker-ARM64%20ready-2496ED?logo=docker&logoColor=white)

</div>

---

## 🎯 Tentang

Office Agent menggabungkan tiga hal:

1. **Kantor pixel 2D/3D** — agent duduk di meja, bekerja, dan menampilkan
   aktivitas nyata mereka secara live
2. **Setup di dalam pixel** — semua pengelolaan (akun, konten, kalender,
   affiliate, tugas Muse, Connect Muse) lewat panel **"⚙ Setup Sosmed"** di
   dalam kantor pixel. Dashboard terpisah (`/app`) tetap ada sebagai cadangan
3. **Muse AI sebagai core engine** — semua kerja kreatif (content creation,
   riset, publish, laporan) dikerjakan Muse AI lewat [channel worker](MUSE.md)

> **Core engine: [Muse AI](MUSE.md)** — bukan sekadar plugin, tapi otak
> operasional platform. Platform menampung data & menjadwalkan; Muse yang
> mengerjakan.

## ✨ Fitur

| Fitur | Detail |
|---|---|
| 🎨 **Kantor pixel 2D/3D** | Office canvas, editor kantor, Agent Studio, mode 3D sprite-stacking, office life |
| ⚙️ **Setup di dalam pixel** | Semua setup jadi panel in-office (overlay) — akun, konten, kalender, affiliate, tugas Muse, Connect Muse — tanpa keluar dari kantor |
| 👥 **Multi-user** | Isolasi penuh per user — akun, konten, affiliate, kantor masing-masing |
| 📋 **Template onboarding** | Brand Management / Affiliate Marketing / Content Creator — agent role & skill disesuaikan otomatis |
| 📚 **Skill library** | 165 skill packs (SKILL.md) — sosmed, marketing, dokumen, desain |
| 📅 **Konten & kalender** | Draft → review → approve → schedule → publish (status live di kantor) |
| 🔗 **Affiliate tracker** | Shortlink `/l/<code>`, klik tracking, konversi & komisi |
| 📊 **Analytics** | Ringkasan performa per user (insights platform menyusul via Muse) |
| 🤖 **Muse work channel** | Brief di `worker/inbox/`, hasil di `worker/outbox/` — per user |
| 🖼️ **Asset management** | Upload/download foto/video, terisolasi per user |
| 🔒 **Keamanan** | Auth Argon2id + sesi cookie, rate limiting, isolasi row-level, HTTPS-aware |

## 🏗️ Arsitektur

```
┌───────────────────────────┐        ┌──────────────────────────────┐
│  STB (Armbian + Docker)   │        │  VM Muse AI                  │
│  ─ server Rust (32.8MB)   │◄──────►│  ─ Muse AI (core engine)     │
│  ─ SQLite + asset         │  git/  │  ─ produksi konten (foto/    │
│  ─ scheduler → task       │ Tailscale  video, caption, riset)    │
│  ─ shortlink tracker      │        │  ─ eksekusi publish platform │
└────────────┬──────────────┘        └──────────────┬───────────────┘
             │                                      │
   Browser user (HP/laptop)                WhatsApp (user ⇄ Muse)
   kantor pixel + dashboard

   Platform API (dari STB): Meta Graph (IG/FB/Threads), YouTube, TikTok
```

**Tech stack:**

- **Backend** — Rust (axum + tokio + rusqlite), binary statis, image Docker ~33MB
- **Frontend** — vanilla JS + canvas/WebGL (office canvas 2D/3D), tanpa build step
- **Data** — SQLite (WAL) + file asset per user, semua di volume `vo-data/`
- **Agent** — Muse AI via WhatsApp + VM, channel kerja berbasis file + REST API

## 🚀 Quick Start

### Development

**Prasyarat:** Rust ≥ 1.85 (server pakai `edition = "2024"`).

```bash
git clone https://github.com/abcrd54/sosmed-agent.git
cd sosmed-agent/server
cargo run
```

- 🏢 **Kantor (utama):** http://localhost:8090 — klik **"⚙ Setup Sosmed"** di
  bawah layar untuk semua pengelolaan di dalam pixel
- 📊 **Dashboard (cadangan):** http://localhost:8090/app/

Daftar akun pertama → otomatis jadi **owner** → pilih template onboarding.

### Deploy (Docker / STB)

```bash
docker buildx build --platform linux/arm64 -t office-agent:latest .
docker compose up -d
```

Data persisten di `./vo-data/` (mount ke SD/USB di STB untuk ruang lega).

### Konfigurasi

| Env | Default | Keterangan |
|---|---|---|
| `VO_PORT` | `8090` | Port HTTP |
| `VO_LISTEN` | `0.0.0.0` | Alamat bind |
| `VO_DATA_DIR` | `./vo-data` | Data (SQLite, asset, secrets) |
| `VO_WEB_DIR` | `./web` | Frontend statis |
| `VO_WORKER_DIR` | `./worker` | Channel kerja Muse |
| `VO_COOKIE_SECURE` | *(auto)* | `1` = paksa flag `Secure` (HTTPS) |

## 📖 Dokumen

| Dokumen | Isi |
|---|---|
| **[MUSE.md](MUSE.md)** | Konteks operasional Muse AI — loop kerja, skill library, aturan |
| **[PLAN.md](PLAN.md)** | Arsitektur, keputusan teknis, roadmap |
| **[AGENTS.md](AGENTS.md)** | Aturan repo untuk AI agent |
| **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)** | Atribusi pihak ketiga |

## 🔐 Keamanan

- Password di-hash dengan **Argon2id**, sesi cookie `HttpOnly` + `SameSite=Lax`
  (flag `Secure` otomatis di HTTPS)
- **Rate limiting** endpoint auth (anti brute force)
- **Isolasi row-level** per user di semua data — tidak ada akses lintas user
- Upload asset dinetralkan (anti path traversal), dibatasi 100MB
- Publish hanya lewat **API resmi platform** — tanpa browser automation

Untuk akses publik: wajib **HTTPS** (reverse proxy / Cloudflare Tunnel).

## 🗺️ Roadmap

- [x] Backend Rust multi-user + office canvas + dashboard + skill library
- [x] Muse work channel (brief → kerja → outbox → report)
- [ ] Connector platform (Meta/YouTube/TikTok) — dikerjakan Muse AI
- [ ] Analytics insights platform
- [ ] Chat window ↔ Muse (integrasi WhatsApp)
- [ ] Deploy hybrid STB + VM Muse (Tailscale)

## 📄 Lisensi

**AGPL-3.0** — lihat [LICENSE](LICENSE).

Bagian `web/office/` adalah turunan dari
[My Virtual Office](https://github.com/eliautobot/my-virtual-office) (AGPL-3.0).
Skill packs di `worker/skills/` berlisensi **MIT**. Detail:
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Dengan membuat repo ini publik dan/atau menjalankannya sebagai layanan
jaringan, ketentuan AGPL-3.0 berlaku (termasuk kewajiban menyediakan source
kepada pengguna layanan).

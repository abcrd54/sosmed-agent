# MUSE-CONNECT.md — Menghubungkan Muse AI ke sosmed-agent

Panduan supaya **Muse AI milik tiap user** (otak di VM + WhatsApp sendiri)
bisa terhubung ke satu platform `sosmed-agent` bersama, mengambil tugas,
dan mengunggah hasil — **dengan aman, tanpa password user, dan bisa dicabut**.

Model: **BYO-Muse (bring-your-own-brain).** Satu platform pixel dipakai
banyak user; server = hub terpercaya yang menegakkan aturan & isolasi;
tiap user menyediakan Muse-nya sendiri sebagai otak slot-nya.

```
   1 Platform (server Rust)  ── multi-user, isolasi penuh, penegak aturan
         ▲  REST Task API + assets (outbound dari tiap Muse, pakai agent token)
   ┌─────┼───────────────────────────┐
 Muse User A      Muse User B      Muse User C   ← otak + WA + kredensial konektor masing-masing
```

---

## 1. Prinsip keamanan (ringkas)

- **Agent token, bukan password.** Muse memakai *agent token* per user
  (scoped, revocable). Token hanya berlaku untuk **Task API + assets**;
  tidak bisa dipakai mengelola akun, token lain, atau data sensitif lain.
- **Token mentah muncul sekali.** Server menyimpan **hash SHA-256**-nya saja.
  Kalau hilang, buat baru & cabut yang lama.
- **Kredensial konektor platform (Meta/bundle.social/Postiz) tetap di sisi
  Muse user** — **jangan** dikirim/disimpan ke server. Server tak pernah jadi
  honeypot token semua orang.
- **Server tidak mempercayai Muse.** Semua gating (approval publish, isolasi
  per user, rate limit) ditegakkan server. Muse hanya mengeksekusi.

---

## 2. Dapatkan agent token (dilakukan USER di browser)

1. Buka kantor: `<VO_URL>` (mis. `http://localhost:8090`) dan login.
2. Klik **"⚙ Setup Sosmed"** di bawah layar → panel **Connect Muse**.
   (Alternatif: dashboard cadangan `<VO_URL>/app/` → tab *Connect Muse*.)
3. Isi label (mis. "Muse VM utama") → **Generate token**.
4. **Salin token sekarang** (format `muse_…`) — hanya tampil sekali.
5. Serahkan token + `VO_URL` ke Muse lewat kanal aman (bukan grup publik).

Token bisa **dicabut** kapan saja di tabel "Token aktif" — Muse yang
memakainya langsung kehilangan akses.

> Kelola token **hanya** bisa lewat sesi browser (cookie). Agent token
> sendiri **tidak** bisa membuat/mencabut token (anti-eskalasi).

---

## 3. Hubungkan Muse (dilakukan di MESIN MUSE)

Set environment, lalu pakai `worker/scripts/task.py` seperti biasa:

```bash
export VO_URL="https://alamat-server-kamu"     # tanpa trailing slash
export VO_TOKEN="muse_xxxxxxxxxxxxxxxx"         # agent token dari langkah 2

# lihat tugas pending
python worker/scripts/task.py list --status pending

# klaim satu tugas
python worker/scripts/task.py claim --task-id <id>

# selesaikan (hasil + report)
python worker/scripts/task.py complete --task-id <id> --status done \
  --result-file worker/outbox/<user>/<id>/report.md
```

- `VO_TOKEN` adalah **jalur utama**. Kalau kosong, `task.py` jatuh ke
  `VO_USER`/`VO_PASS` (login cookie) — hanya untuk dev/kompatibilitas.
- Token dipakai sebagai header `Authorization: Bearer <VO_TOKEN>`.

### Endpoint yang boleh dipakai agent token

| Endpoint | Guna |
|---|---|
| `GET /api/tasks` (+ `?status=`, `?kind=`) | daftar tugas milik user token |
| `GET /api/tasks/{id}` | detail/brief satu tugas |
| `POST /api/tasks` | buat tugas |
| `PATCH /api/tasks/{id}` | ubah status (mis. `in_progress` = klaim) |
| `POST /api/tasks/{id}/complete` | selesaikan (`done`/`failed`) |
| `GET/POST /api/assets`, `GET /api/assets/{id}` | unggah/unduh file hasil |

Endpoint lain (`/api/accounts`, `/api/agent-tokens`, dll) **menolak** agent
token (401) — itu memang khusus sesi browser user.

---

## 4. Loop kerja Muse (wajib)

1. **Ambil brief** — `task.py list --status pending` lalu `show --task-id <id>`.
2. **Klaim** — `task.py claim --task-id <id>`.
3. **Kerjakan** — pakai skill library (`worker/skills/`), produksi file di VM
   Muse. Unggah aset hasil via `POST /api/assets`.
4. **Selesaikan** — `task.py complete ... --status done --result-file report.md`.
   - Untuk task `publish`, baris pertama `report.md` **wajib** JSON
     `{"external_id": "<id post di platform>"}` → status konten otomatis
     jadi `published`. Gagal: `--status failed` + alasan.
5. **Lapor user via WhatsApp** — ringkas hasil.

Aturan penuh: `MUSE.md`. Vetting + konektor + handover: `docs/MUSE-REVISI.md`.

---

## 5. Publish & kredensial konektor

- **Server TIDAK publish** dan **tidak menyimpan kredensial platform.**
  Scheduler hanya membuat task `publish` (idempoten, satu per konten).
- **Muse yang publish** via API/CLI resmi (Meta `facebook-cli`/`instagram-cli`,
  bundle.social, Postiz) memakai kredensial yang **disimpan di sisi Muse user**.
- Catat `external_id` tiap publish berhasil (lihat §4).
- **Jangan browser automation** yang melanggar ToS platform.

---

## 6. Troubleshooting

| Gejala | Tindakan |
|---|---|
| `HTTP 401: auth_required` saat pakai token | Token salah/dicabut/kedaluwarsa → buat baru di Connect Muse |
| 401 di `/api/accounts` lewat token | Normal — di luar scope agent token (pakai sesi browser) |
| `server tidak terjangkau` | Cek `VO_URL`, server hidup, (kalau remote) HTTPS/tunnel aktif |
| `isi VO_TOKEN atau VO_USER + VO_PASS` | Environment belum di-set di mesin Muse |
| Muse di VM tanpa public IP | Benar — semua koneksi **outbound** dari Muse ke `VO_URL`; server yang perlu reachable (HTTPS/VPS/Cloudflare Tunnel) |

---

## 7. Checklist terhubung

- [ ] User punya akun di platform & bisa login `/app/`.
- [ ] User generate agent token di **Connect Muse** dan menyerahkannya aman.
- [ ] Mesin Muse set `VO_URL` + `VO_TOKEN`.
- [ ] `task.py list` berhasil (envelope `{"ok":true,...}`).
- [ ] Kredensial konektor platform siap **di sisi Muse** (bukan di server).
- [ ] Satu task uji: list → claim → complete berhasil.
- [ ] (Publish) `external_id` tercatat di `report.md`.

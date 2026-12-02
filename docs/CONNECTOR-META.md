# CONNECTOR-META.md — Konektor Meta (Instagram & Facebook) sisi Muse

Runbook supaya **Muse AI milik user** bisa menerbitkan konten sosmed-agent ke
**Instagram & Facebook lewat Meta Graph API resmi**. Sesuai model
[BYO-Muse](MUSE-CONNECT.md): **server tidak publish & tidak menyimpan kredensial
platform** — semua kredensial Meta ada di sisi Muse user.

Script: `worker/scripts/publish.py` (stdlib Python saja, tanpa dependency).

---

## 1. Posisi di alur

```
Server (scheduler)                 Muse (publish.py)                 Meta Graph API
  konten `scheduled` jatuh tempo
  → buat task `publish`  ───────▶   ambil task (agent token)
    (brief + blok MUSE-PUBLISH)      unduh media via /api/assets
    konten → `publishing`            publish pakai kredensial Meta ─▶  terbit, dapat id
                        ◀───────   complete task {"external_id": id}
  konten → `published`
```

- **Server tak pernah memegang token Meta.** Muse yang menyimpan & memakainya.
- Task API + assets diakses Muse dengan **agent token** (`VO_TOKEN`). Endpoint lain
  (mis. `/api/accounts`, `/api/content`) **di luar scope** — karena itu platform,
  handle, caption, hashtags, dan `content_id` semua **disertakan di brief task**
  (termasuk blok JSON `MUSE-PUBLISH` yang machine-readable).

---

## 2. Prasyarat Meta (dilakukan sekali oleh user, di sisi Muse)

1. **Akun Instagram Business/Creator** terhubung ke sebuah **Facebook Page**.
2. **Meta App** (developers.facebook.com) dengan produk *Instagram Graph API* /
   *Facebook Login*. Untuk publish nyata ke akun selain milik sendiri, app perlu
   **App Review** (izin `instagram_content_publish`, `pages_manage_posts`,
   `pages_read_engagement`) — bisa lambat; untuk uji internal pakai akun dev.
3. **Access token**:
   - `FB_PAGE_ID` + **Page access token** untuk Facebook.
   - `IG_USER_ID` (id akun IG Business) untuk Instagram.
   Token sebaiknya **long-lived**; simpan di sisi Muse (secret manager / env),
   **jangan commit, jangan kirim ke server**.

> ToS: **hanya API resmi**. Jangan browser automation. Jangan publish konten yang
> belum `approved` user.

---

## 3. Environment di mesin Muse

```bash
# koneksi ke sosmed-agent (sama seperti task.py)
export VO_URL="https://server-kamu"            # tanpa trailing slash
export VO_TOKEN="muse_xxxxxxxx"                 # agent token dari Connect Muse

# kredensial Meta (RAHASIA — hanya di sisi Muse)
export META_ACCESS_TOKEN="EAAG..."             # page/IG access token
export META_GRAPH_VERSION="v21.0"              # opsional
export FB_PAGE_ID="1234567890"                 # untuk platform facebook
export IG_USER_ID="1789xxxxxxxx"               # untuk platform instagram
export MEDIA_PUBLIC_BASE="https://cdn-muse-kamu.dev"  # untuk instagram (lihat §5)
```

---

## 4. Menjalankan

```bash
# 1) Lihat RENCANA saja (default dry-run — TIDAK menerbitkan apa pun)
python worker/scripts/publish.py --task-id <task-id>

# 2) Benar-benar terbitkan + tandai task selesai
python worker/scripts/publish.py --task-id <task-id> --execute
```

Output selalu JSON. Dry-run menampilkan platform, endpoint yang akan dipanggil,
jumlah media, dan pesan akhir — tanpa memanggil Graph API. `--execute` menerbitkan,
mengambil `external_id`, lalu memanggil `complete` (kecuali `--no-complete`).

| Platform | Media | Perilaku |
|---|---|---|
| `facebook` | ada gambar | `POST /{FB_PAGE_ID}/photos` (upload **bytes** langsung) → `post_id` |
| `facebook` | tanpa gambar | `POST /{FB_PAGE_ID}/feed` (teks, `link` bila `--image-url`) → `id` |
| `instagram` | gambar | `POST /{IG_USER_ID}/media` → `media_publish` → `id` (butuh **URL publik**, §5) |

Gagal publish: tandai `failed` —
`python worker/scripts/task.py complete --task-id <id> --status failed --result "alasan"`.

---

## 5. Instagram butuh URL media publik

IG Content Publishing API **tidak menerima upload bytes**: server Meta meng-*fetch*
`image_url`, jadi media harus **bisa diakses publik**. Dua opsi:

- **`--image-url https://...`** — tunjuk langsung ke URL gambar publik.
- **`MEDIA_PUBLIC_BASE`** — Muse meng-host media yang diunduh dari `/api/assets/<id>`
  di CDN/host publiknya; script menyusun `"$MEDIA_PUBLIC_BASE/<asset-id>"`.

Facebook Page tidak terkena batasan ini (upload bytes langsung didukung).

---

## 6. Keamanan (wajib)

1. `META_ACCESS_TOKEN` & token Meta lain **hanya** di sisi Muse. Jangan commit,
   jangan kirim ke server, jangan taruh di `vo-data/`.
2. **Hanya API resmi.** Tanpa browser automation.
3. **Jangan publish tanpa approval** user atas konten.
4. Catat `external_id` tiap publish berhasil (script otomatis saat `--execute`).
5. Rotasi/revoke token Meta di sisi Muse bila bocor; agent token di dashboard
   *Connect Muse*.

---

## 7. Peta selanjutnya

- TikTok (Content Posting API), YouTube (Data API v3), Threads (Threads API),
  bundle.social / Postiz sebagai agregator — pola sama: tambah handler platform di
  `publish.py`, kredensial tetap di sisi Muse.
- Video IG/FB (Reels) = alur container berbeda; menyusul.

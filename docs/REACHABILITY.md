# REACHABILITY.md — Membuat server terjangkau Muse user eksternal

Dalam model [BYO-Muse](MUSE-CONNECT.md), **tiap Muse connect *outbound*** ke server
(Task API + assets). Jadi yang harus terjangkau publik **hanya server**, bukan Muse.
Muse boleh di balik NAT/VM tanpa IP publik — ia yang menghubungi `VO_URL`.

> **STB rumah di balik NAT** biasanya **tidak** langsung terjangkau dari internet,
> dan kita tetap butuh **HTTPS** (cookie `Secure`, token di header). Pilih salah satu
> cara di bawah.

---

## Ringkasan pilihan

| Cara | Butuh IP publik? | TLS | Cocok untuk |
|---|---|---|---|
| **Cloudflare Tunnel** | ❌ tidak | otomatis (Cloudflare) | STB/rumah di balik NAT — **direkomendasikan** |
| **VPS reverse proxy** (Caddy/Nginx) | ✅ VPS | Let's Encrypt | sudah punya VPS/domain |
| **Tailscale** (privat) | ❌ tidak | WireGuard | semua Muse di tailnet milikmu sendiri |

Semua: server tetap bind lokal (`VO_BIND=127.0.0.1:8090`), tunnel/proxy yang
mengekspos ke publik via HTTPS.

---

## A. Cloudflare Tunnel (rekomendasi untuk STB di balik NAT)

Tanpa buka port router, tanpa IP publik. Butuh domain di Cloudflare.

1. Buat tunnel di dashboard Cloudflare Zero Trust → **Tunnels** → *Create* →
   salin **tunnel token**.
2. Arahkan sebuah hostname (mis. `app.domainmu.com`) ke service
   `http://sosmed-agent:8090` (atau `http://host.docker.internal:8090`).
3. Jalankan `cloudflared` berdampingan dengan server (lihat
   [`deploy/cloudflared/`](../deploy/cloudflared/)):

   ```bash
   cd deploy/cloudflared
   cp .env.example .env     # isi TUNNEL_TOKEN
   docker compose up -d
   ```

4. `VO_URL` untuk tiap Muse = `https://app.domainmu.com`.

Cloudflare menangani TLS; server cukup HTTP di jaringan internal.

---

## B. VPS + reverse proxy (Caddy)

Kalau server (atau relay) punya IP publik + domain. Caddy otomatis Let's Encrypt:

```caddyfile
app.domainmu.com {
    reverse_proxy 127.0.0.1:8090
}
```

Server bind `127.0.0.1:8090`; Caddy terminasi TLS di 443. `VO_URL =
https://app.domainmu.com`.

> Kalau server ada di STB (bukan di VPS), VPS bertindak sebagai relay: pakai
> Cloudflare Tunnel (A) atau WireGuard/Tailscale (C) dari STB ke VPS, lalu Caddy
> di VPS mem-proxy ke alamat internal STB.

---

## C. Tailscale (kalau semua Muse milik jaringanmu sendiri)

Semua Muse + server di satu tailnet. `VO_URL` = MagicDNS/IP tailnet server
(`https://stb.tailnet-xxxx.ts.net` dengan Tailscale Serve untuk TLS). Cocok saat
belum melayani user eksternal publik, tapi perlu akses lintas lokasi.

---

## Checklist produksi

- [ ] Server bind lokal (`VO_BIND=127.0.0.1:8090`), tidak diekspos langsung.
- [ ] HTTPS aktif (tunnel/proxy) — cookie sesi `Secure` baru menyala di HTTPS.
- [ ] `VO_URL` yang dibagikan ke Muse memakai `https://` (tanpa trailing slash).
- [ ] Hanya path yang perlu terekspos; pertimbangkan rate-limit di edge (Cloudflare).
- [ ] Backup `vo-data/` (SQLite + assets) rutin; folder ini tidak di-commit.
- [ ] Uji dari luar: `curl https://app.domainmu.com/` (200 HTML) lalu satu putaran
      `task.py list` dari Muse memakai `VO_TOKEN`.

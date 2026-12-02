# Cloudflare Tunnel untuk sosmed-agent

Ekspos server ke publik via HTTPS **tanpa IP publik / buka port router** — cocok
untuk STB di balik NAT. Panduan lengkap: [`docs/REACHABILITY.md`](../../docs/REACHABILITY.md).

## Langkah

1. Cloudflare Zero Trust → **Tunnels** → *Create tunnel* → salin **tunnel token**.
2. Di tunnel itu, tambah **Public hostname**: `app.domainmu.com` →
   service `http://host.docker.internal:8090` (atau nama container server bila
   satu jaringan Docker).
3. Jalankan connector:
   ```bash
   cp .env.example .env    # isi TUNNEL_TOKEN
   docker compose up -d
   ```
4. Bagikan `VO_URL=https://app.domainmu.com` ke tiap Muse (tab Connect Muse).

Server tetap `VO_BIND=127.0.0.1:8090`; Cloudflare yang terminasi TLS.

> `.env` berisi rahasia — sudah di-gitignore pola `.env`. Jangan commit.

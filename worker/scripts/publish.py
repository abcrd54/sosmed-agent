#!/usr/bin/env python3
"""Konektor publish Meta (Instagram / Facebook Page) untuk Muse AI.

Mengeksekusi task `publish` dari sosmed-agent memakai **API resmi Meta Graph**.
Sesuai model BYO-Muse, kredensial konektor ada di SISI MUSE (environment di bawah),
BUKAN di server. Script ini hanya dipakai oleh Muse milik user masing-masing.

Alur:
  1. Ambil task publish (bawa content_id + blok JSON `MUSE-PUBLISH` di brief).
  2. Daftar & unduh media konten lewat Task/Asset API (agent token berlaku).
  3. Terbitkan via Graph API (kredensial Meta dari env Muse).
  4. Selesaikan task dengan result `{"external_id": "<id post>"}`.

Pemakaian:
  # lihat rencana saja (TIDAK menerbitkan apa pun) — default:
  python worker/scripts/publish.py --task-id <id>
  # benar-benar terbitkan:
  python worker/scripts/publish.py --task-id <id> --execute

Environment (koneksi ke sosmed-agent — sama seperti task.py):
  VO_URL             alamat server (default: http://localhost:8090)
  VO_TOKEN           agent token Muse (Authorization: Bearer) — WAJIB

Environment (kredensial Meta — hanya di mesin Muse, JANGAN commit):
  META_ACCESS_TOKEN  access token Meta (page/IG) — wajib untuk --execute
  META_GRAPH_VERSION versi Graph API (default: v21.0)
  FB_PAGE_ID         id Facebook Page tujuan (platform facebook)
  IG_USER_ID         id Instagram Business/Creator account (platform instagram)
  MEDIA_PUBLIC_BASE  (instagram) base URL publik untuk media, mis.
                     https://cdn.muse-kamu.dev — IG Content Publishing WAJIB
                     image_url yang bisa diakses publik oleh server Meta.

Catatan ToS: hanya API resmi. Jangan browser automation. Konten harus sudah
disetujui user sebelum diterbitkan.

Output stdout selalu JSON {"ok": true/false, ...}. Exit code 0 = sukses.
"""
import argparse
import json
import mimetypes
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from task import Api, _die  # noqa: E402  (reuse klien + helper error task.py)

# Base Graph API — bisa dioverride (mis. untuk uji lokal dengan mock server).
GRAPH = os.environ.get("META_GRAPH_BASE", "https://graph.facebook.com").rstrip("/")


def _extract_payload(brief: str) -> dict:
    """Ambil blok `<!--MUSE-PUBLISH ... -->` (JSON) dari brief task."""
    start = brief.find("<!--MUSE-PUBLISH")
    if start == -1:
        return {}
    start = brief.find("\n", start)
    end = brief.find("-->", start)
    if start == -1 or end == -1:
        return {}
    try:
        return json.loads(brief[start:end].strip())
    except json.JSONDecodeError:
        return {}


def _list_assets(api: Api, content_id: str) -> list:
    out = api._req("GET", f"/api/assets?content_id={urllib.parse.quote(content_id)}")
    res = out.get("result", out)
    return res if isinstance(res, list) else []


def _download_asset(api: Api, asset_id: str) -> tuple[bytes, str]:
    """Unduh bytes satu asset (endpoint mengembalikan file mentah, bukan JSON)."""
    req = urllib.request.Request(
        f"{api.base}/api/assets/{asset_id}",
        headers={"Authorization": f"Bearer {api.token}"} if api.token else {},
    )
    try:
        with api.opener.open(req, timeout=60) as resp:
            ctype = resp.headers.get("Content-Type", "application/octet-stream")
            return resp.read(), ctype
    except urllib.error.HTTPError as e:
        _die(f"gagal unduh asset {asset_id}: HTTP {e.code}")
    except urllib.error.URLError as e:
        _die(f"gagal unduh asset {asset_id}: {e.reason}")


def _graph(method: str, path: str, token: str, fields: dict | None = None,
           files: dict | None = None) -> dict:
    """Panggil Graph API. `files` = {name: (filename, bytes, mime)} untuk multipart."""
    ver = os.environ.get("META_GRAPH_VERSION", "v21.0")
    url = f"{GRAPH}/{ver}/{path}"
    fields = dict(fields or {})
    fields["access_token"] = token
    if files:
        body, content_type = _multipart(fields, files)
        req = urllib.request.Request(url, data=body, method=method)
        req.add_header("Content-Type", content_type)
    else:
        data = urllib.parse.urlencode(fields).encode()
        req = urllib.request.Request(url, data=data, method=method)
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            return json.loads(resp.read().decode())
    except urllib.error.HTTPError as e:
        try:
            err = json.loads(e.read().decode()).get("error", {})
            msg = err.get("message", str(e))
        except Exception:
            msg = str(e)
        _die(f"Graph API error (HTTP {e.code}): {msg}")
    except urllib.error.URLError as e:
        _die(f"Graph API tidak terjangkau: {e.reason}")


def _multipart(fields: dict, files: dict) -> tuple[bytes, str]:
    boundary = "----museboundary" + os.urandom(8).hex()
    out = bytearray()
    for k, v in fields.items():
        out += f"--{boundary}\r\n".encode()
        out += f'Content-Disposition: form-data; name="{k}"\r\n\r\n'.encode()
        out += f"{v}\r\n".encode()
    for name, (fname, content, mime) in files.items():
        out += f"--{boundary}\r\n".encode()
        out += (f'Content-Disposition: form-data; name="{name}"; '
                f'filename="{fname}"\r\n').encode()
        out += f"Content-Type: {mime}\r\n\r\n".encode()
        out += content + b"\r\n"
    out += f"--{boundary}--\r\n".encode()
    return bytes(out), f"multipart/form-data; boundary={boundary}"


def _message(payload: dict) -> str:
    caption = (payload.get("caption") or "").strip()
    tags = (payload.get("hashtags") or "").strip()
    return (caption + ("\n\n" + tags if tags else "")).strip()


def _pub_facebook(api, token, page_id, payload, assets, image_url, execute):
    msg = _message(payload)
    disp = page_id or "{FB_PAGE_ID}"
    images = [a for a in assets if (a.get("kind") == "image"
              or str(a.get("path", "")).lower().endswith((".jpg", ".jpeg", ".png", ".webp")))]
    if images:
        endpoint = f"{disp}/photos"
        if not execute:
            return {"endpoint": endpoint, "mode": "photo", "media": len(images), "message": msg}
        asset = images[0]
        content, mime = _download_asset(api, asset["id"])
        fname = os.path.basename(asset.get("path", "photo.jpg")) or "photo.jpg"
        res = _graph("POST", endpoint, token, fields={"caption": msg},
                     files={"source": (fname, content, mime)})
        return {"external_id": res.get("post_id") or res.get("id"), "raw": res}
    # tanpa media → post teks/link di feed
    endpoint = f"{disp}/feed"
    fields = {"message": msg}
    if image_url:
        fields["link"] = image_url
    if not execute:
        return {"endpoint": endpoint, "mode": "feed", "media": 0, "message": msg}
    res = _graph("POST", endpoint, token, fields=fields)
    return {"external_id": res.get("id"), "raw": res}


def _pub_instagram(api, token, ig_user_id, payload, assets, image_url, execute):
    msg = _message(payload)
    # IG Content Publishing butuh image_url PUBLIK (server Meta yang fetch).
    base = os.environ.get("MEDIA_PUBLIC_BASE", "").rstrip("/")
    url = image_url
    if not url and base:
        img = next((a for a in assets if a.get("kind") == "image"), None)
        if img:
            url = f"{base}/{img['id']}"
    if not url:
        _die("instagram butuh image_url publik: set MEDIA_PUBLIC_BASE atau beri "
             "--image-url (IG Content Publishing API tidak menerima upload bytes).")
    if not execute:
        return {"endpoint": f"{ig_user_id or '{IG_USER_ID}'}/media -> media_publish",
                "image_url": url, "message": msg}
    created = _graph("POST", f"{ig_user_id}/media", token,
                     fields={"image_url": url, "caption": msg})
    creation_id = created.get("id")
    if not creation_id:
        _die(f"gagal buat media container IG: {created}")
    res = _graph("POST", f"{ig_user_id}/media_publish", token,
                 fields={"creation_id": creation_id})
    return {"external_id": res.get("id"), "raw": res}


def main():
    p = argparse.ArgumentParser(description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--task-id", required=True, help="id task publish")
    p.add_argument("--execute", action="store_true",
                   help="benar-benar terbitkan (default: dry-run, tidak menerbitkan)")
    p.add_argument("--image-url", help="(instagram) URL gambar publik untuk diterbitkan")
    p.add_argument("--no-complete", action="store_true",
                   help="jangan tandai task selesai setelah publish")
    args = p.parse_args()

    url = os.environ.get("VO_URL", "http://localhost:8090")
    token = os.environ.get("VO_TOKEN")
    if not token:
        _die("isi VO_TOKEN (agent token Muse dari dashboard Connect Muse)")
    api = Api(url, token=token)

    task = api.show(args.task_id).get("result", {})
    if task.get("kind") != "publish":
        _die(f"task bukan 'publish' (kind={task.get('kind')})")
    if task.get("status") not in ("pending", "in_progress"):
        _die(f"task sudah {task.get('status')} — tidak diproses")

    payload = _extract_payload(task.get("brief", ""))
    content_id = payload.get("content_id") or task.get("content_id")
    platform = (payload.get("platform") or "").lower()
    if not content_id:
        _die("content_id tidak ada di task/brief")

    assets = _list_assets(api, content_id)
    meta_token = os.environ.get("META_ACCESS_TOKEN")
    if args.execute and not meta_token:
        _die("isi META_ACCESS_TOKEN untuk --execute")

    if platform in ("facebook", "fb"):
        page_id = os.environ.get("FB_PAGE_ID")
        if args.execute and not page_id:
            _die("isi FB_PAGE_ID untuk publish facebook")
        result = _pub_facebook(api, meta_token, page_id, payload, assets,
                               args.image_url, args.execute)
    elif platform in ("instagram", "ig"):
        ig_id = os.environ.get("IG_USER_ID")
        if args.execute and not ig_id:
            _die("isi IG_USER_ID untuk publish instagram")
        result = _pub_instagram(api, meta_token, ig_id, payload, assets,
                                args.image_url, args.execute)
    else:
        _die(f"platform '{platform}' belum didukung konektor Meta ini "
             "(dukungan: instagram, facebook). TikTok/YouTube/Threads menyusul.")

    external_id = result.get("external_id")
    completed = None
    if args.execute and external_id and not args.no_complete:
        completed = api.complete(args.task_id, "done",
                                 json.dumps({"external_id": external_id}))

    print(json.dumps({
        "ok": True,
        "mode": "execute" if args.execute else "dry-run",
        "platform": platform,
        "content_id": content_id,
        "assets": len(assets),
        "result": result,
        "task_completed": bool(completed),
    }))
    sys.exit(0)


if __name__ == "__main__":
    main()

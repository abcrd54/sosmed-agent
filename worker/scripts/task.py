#!/usr/bin/env python3
"""Task CLI untuk Muse AI — kelola task (brief masuk / hasil keluar) lewat API.

Pemakaian:
  python worker/scripts/task.py list [--status pending] [--kind publish]
  python worker/scripts/task.py show --task-id <id>
  python worker/scripts/task.py claim --task-id <id>
  python worker/scripts/task.py complete --task-id <id> --status done [--result "teks"] [--result-file report.md]

Konfigurasi lewat environment:
  VO_URL   alamat server (default: http://localhost:8090)
  VO_USER  username untuk login
  VO_PASS  password untuk login

Output stdout selalu JSON: {"ok": true, "result": ...} atau {"ok": false, "error": ...}.
Exit code 0 = sukses, 1 = gagal. File hasil kerja taruh di
worker/outbox/<user>/<task-id>/ (lihat AGENTS.md).
"""
import argparse
import json
import os
import sys
import urllib.error
import urllib.request
import http.cookiejar


def _die(msg):
    print(json.dumps({"ok": False, "error": msg}))
    sys.exit(1)


class Api:
    def __init__(self, base_url, username, password):
        self.base = base_url.rstrip("/")
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(
            urllib.request.HTTPCookieProcessor(self.jar)
        )
        self._post("/api/auth/login", {"username": username, "password": password})

    def _req(self, method, path, body=None):
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(
            self.base + path, data=data, method=method,
            headers={"Content-Type": "application/json"},
        )
        try:
            with self.opener.open(req, timeout=30) as resp:
                return json.loads(resp.read().decode())
        except urllib.error.HTTPError as e:
            try:
                detail = json.loads(e.read().decode()).get("error", str(e))
            except Exception:
                detail = str(e)
            _die(f"HTTP {e.code}: {detail}")
        except urllib.error.URLError as e:
            _die(f"server tidak terjangkau: {e.reason}")

    def _post(self, path, body):
        return self._req("POST", path, body)

    def list(self, status=None, kind=None):
        q = []
        if status:
            q.append(f"status={status}")
        if kind:
            q.append(f"kind={kind}")
        return self._req("GET", "/api/tasks" + ("?" + "&".join(q) if q else ""))

    def show(self, task_id):
        return self._req("GET", f"/api/tasks/{task_id}")

    def claim(self, task_id):
        return self._req("PATCH", f"/api/tasks/{task_id}", {"status": "in_progress"})

    def complete(self, task_id, status, result):
        return self._req("POST", f"/api/tasks/{task_id}/complete",
                         {"status": status, "result": result})


def main():
    p = argparse.ArgumentParser(description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)

    pl = sub.add_parser("list", help="daftar task milik user login")
    pl.add_argument("--status", choices=["pending", "in_progress", "done", "failed"])
    pl.add_argument("--kind", choices=["content", "publish", "analytics", "affiliate", "other"])

    ps = sub.add_parser("show", help="lihat satu task (brief lengkap)")
    ps.add_argument("--task-id", required=True)

    pc = sub.add_parser("claim", help="tandai task sedang dikerjakan")
    pc.add_argument("--task-id", required=True)

    pd = sub.add_parser("complete", help="tandai task selesai")
    pd.add_argument("--task-id", required=True)
    pd.add_argument("--status", choices=["done", "failed"], required=True)
    pd.add_argument("--result", default="", help="ringkasan hasil")
    pd.add_argument("--result-file", help="baca ringkasan hasil dari file (mis. report.md)")

    args = p.parse_args()

    url = os.environ.get("VO_URL", "http://localhost:8090")
    user = os.environ.get("VO_USER")
    password = os.environ.get("VO_PASS")
    if not user or not password:
        _die("environment VO_USER dan VO_PASS wajib diisi")

    api = Api(url, user, password)

    if args.cmd == "list":
        out = api.list(args.status, args.kind)
    elif args.cmd == "show":
        out = api.show(args.task_id)
    elif args.cmd == "claim":
        out = api.claim(args.task_id)
    else:  # complete
        result = args.result
        if args.result_file:
            try:
                with open(args.result_file, encoding="utf-8") as f:
                    result = f.read()
            except OSError as e:
                _die(f"gagal membaca --result-file: {e}")
        out = api.complete(args.task_id, args.status, result)

    print(json.dumps({"ok": True, "result": out.get("result", out)}))
    sys.exit(0)


if __name__ == "__main__":
    main()

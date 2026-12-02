#!/usr/bin/env bash
# Smoke test end-to-end: auth multi-user, isolasi data, shortlink, tasks, assets, conversions.
# Pakai: bash server/smoke-test.sh   (server harus jalan di localhost:8090)
# Prasyarat: bash, curl. (Versi Windows: server/smoke-test.ps1)
set -euo pipefail

BASE="${BASE:-http://localhost:8090}"
SUFFIX=$RANDOM
JAR_A="$(mktemp)"
JAR_B="$(mktemp)"
trap 'rm -f "$JAR_A" "$JAR_B"' EXIT

# api <method> <path> <json-body|-> <cookie-jar|-> [extra curl args...]
# -> cetak "STATUS<TAB>BODY"
api() {
  local method="$1" path="$2" body="$3" jar="$4"; shift 4
  local args=(-sS -o /tmp/smoke_body.$$ -w '%{http_code}' -X "$method" "$BASE$path")
  [ "$body" != "-" ] && args+=(-H 'Content-Type: application/json' -d "$body")
  [ "$jar" != "-" ] && args+=(-b "$jar" -c "$jar")
  local code; code="$(curl "${args[@]}" "$@")"
  printf '%s\t%s' "$code" "$(cat /tmp/smoke_body.$$)"
  rm -f /tmp/smoke_body.$$
}
status() { printf '%s' "${1%%$'\t'*}"; }
body()   { printf '%s' "${1#*$'\t'}"; }
jget()   { body "$1" | python3 -c "import sys,json;d=json.load(sys.stdin);print(d$2)" 2>/dev/null || echo ""; }

# 1. Register dua user (user pertama dari DB ini = owner)
A="$(api POST /api/auth/register "{\"username\":\"alice$SUFFIX\",\"password\":\"password123\"}" "$JAR_A")"
B="$(api POST /api/auth/register "{\"username\":\"bob$SUFFIX\",\"password\":\"password123\"}" "$JAR_B")"
echo "1. register alice: $(status "$A")"
echo "1. register bob:   $(status "$B")"

# 2. Alice: akun + konten
ACC="$(api POST /api/accounts "{\"platform\":\"instagram\",\"handle\":\"@alice$SUFFIX\",\"brand\":\"AliceCo\"}" "$JAR_A")"
ACC_ID="$(jget "$ACC" "['result']['id']")"
echo "2. alice account: $(status "$ACC") id=$ACC_ID"
CNT="$(api POST /api/content "{\"account_id\":$ACC_ID,\"kind\":\"image\",\"title\":\"Post 1\",\"caption\":\"Halo\",\"status\":\"approved\"}" "$JAR_A")"
CNT_ID="$(jget "$CNT" "['result']['id']")"
echo "2. alice content: $(status "$CNT") id=$CNT_ID"

# 3. Isolasi
echo "3. bob accounts (harus kosong): $(body "$(api GET /api/accounts - "$JAR_B")")"
echo "3. bob akses account alice (harus 404): $(status "$(api GET "/api/accounts/$ACC_ID" - "$JAR_B")")"
echo "3. tanpa login (harus 401): $(status "$(api GET /api/accounts - -)")"

# 4. Affiliate link + shortlink publik
LINK="$(api POST /api/affiliate/links "{\"target_url\":\"https://example.com/produk\",\"label\":\"Link A\"}" "$JAR_A")"
LINK_ID="$(jget "$LINK" "['result']['id']")"
LINK_CODE="$(jget "$LINK" "['result']['code']")"
echo "4. alice link: $(status "$LINK") code=$LINK_CODE"
REDIR="$(curl -sS -o /dev/null -w '%{http_code} -> %{redirect_url}' "$BASE/l/$LINK_CODE")"
echo "4. GET /l/... (harus 302/307): $REDIR"
STATS="$(api GET "/api/affiliate/links/$LINK_ID/stats" - "$JAR_A")"
echo "4. stats (klik harus >=1): klik=$(jget "$STATS" "['result']['clicks']")"

# 5. Conversions
CONV="$(api POST /api/conversions "{\"link_id\":$LINK_ID,\"kind\":\"sale\",\"amount\":150000,\"commission\":15000,\"status\":\"confirmed\"}" "$JAR_A")"
echo "5. conversion: $(status "$CONV")"
echo "5. analytics alice: $(body "$(api GET /api/analytics/summary - "$JAR_A")")"

# 6. Tasks: buat, klaim, selesai
TASK="$(api POST /api/tasks "{\"kind\":\"content\",\"title\":\"Bikin 3 ide konten\",\"brief\":\"Untuk brand AliceCo\"}" "$JAR_A")"
TASK_ID="$(jget "$TASK" "['result']['id']")"
echo "6. task dibuat: $(status "$TASK") id=$TASK_ID"
api PATCH "/api/tasks/$TASK_ID" "{\"status\":\"in_progress\"}" "$JAR_A" >/dev/null
T2="$(api GET "/api/tasks/$TASK_ID" - "$JAR_A")"
echo "6. claim (in_progress): $(jget "$T2" "['result']['status']")"
DONE="$(api POST "/api/tasks/$TASK_ID/complete" "{\"status\":\"done\",\"result\":\"3 ide selesai\"}" "$JAR_A")"
echo "6. complete: $(status "$DONE") status=$(jget "$DONE" "['result']['status']")"
USER_ID="$(jget "$T2" "['result']['user_id']")"
[ -f "worker/inbox/$USER_ID/$TASK_ID/brief.md" ] && echo "6. brief ada di worker/inbox: true" || echo "6. brief ada di worker/inbox: false (cek path by user_id)"

# 7. Bob tidak bisa complete task Alice (harus 404)
echo "7. bob complete task alice (harus 404): $(status "$(api POST "/api/tasks/$TASK_ID/complete" "{\"status\":\"failed\",\"result\":\"usik\"}" "$JAR_B")")"

# 8. Assets: upload + download + isolasi
PNG="$(mktemp)"; printf '\x89PNG\r\n\x1a\n' > "$PNG"; head -c 24 /dev/zero >> "$PNG"
UP="$(curl -sS -w '\n%{http_code}' -b "$JAR_A" -c "$JAR_A" -H 'Content-Type: application/octet-stream' \
  --data-binary "@$PNG" "$BASE/api/assets?filename=test.png&kind=image")"
ASSET_ID="$(printf '%s' "$UP" | head -n1 | python3 -c "import sys,json;print(json.load(sys.stdin)['result']['id'])" 2>/dev/null || echo "")"
rm -f "$PNG"
echo "8. upload asset: id=$ASSET_ID"
echo "8. download asset (harus 200): $(status "$(api GET "/api/assets/$ASSET_ID" - "$JAR_A")")"
echo "8. bob download asset alice (harus 404): $(status "$(api GET "/api/assets/$ASSET_ID" - "$JAR_B")")"

# 9. Frontend tersaji
echo "9. GET / (harus 200 html): $(status "$(api GET / - -)")"

# 10. Logout
api POST /api/auth/logout - "$JAR_A" >/dev/null
echo "10. setelah logout (harus 401): $(status "$(api GET /api/auth/me - "$JAR_A")")"

#!/usr/bin/env bash
# Smoke test end-to-end: auth multi-user, isolasi data, shortlink, tasks, assets, conversions.
# Pakai: bash server/smoke-test.sh   (server harus jalan di localhost:8090)
# Prasyarat: bash + curl (tanpa jq/python). Versi Windows: server/smoke-test.ps1
set -euo pipefail

BASE="${BASE:-http://localhost:8090}"
SUFFIX=$RANDOM
JAR_A="$(mktemp)"; JAR_B="$(mktemp)"; BODY="$(mktemp)"
trap 'rm -f "$JAR_A" "$JAR_B" "$BODY"' EXIT

# api <method> <path> <json-body|-> <cookie-jar|->  -> stdout: HTTP status; body ke $BODY
api() {
  local method="$1" path="$2" body="$3" jar="$4"
  local args=(-sS -o "$BODY" -w '%{http_code}' -X "$method" "$BASE$path")
  [ "$body" != "-" ] && args+=(-H 'Content-Type: application/json' -d "$body")
  [ "$jar" != "-" ] && args+=(-b "$jar" -c "$jar")
  curl "${args[@]}"
}
# jval <key>  -> nilai field pertama dari $BODY (string/number/bool), tanpa jq/python
jval() {
  grep -oE "\"$1\":(\"[^\"]*\"|[0-9.]+|true|false|null)" "$BODY" | head -n1 \
    | sed -E "s/^\"$1\"://; s/^\"//; s/\"$//"
}
bodytext() { cat "$BODY"; }

# 1. Register dua user (user pertama dari DB ini = owner)
echo "1. register alice: $(api POST /api/auth/register "{\"username\":\"alice$SUFFIX\",\"password\":\"password123\"}" "$JAR_A")"
echo "1. register bob:   $(api POST /api/auth/register "{\"username\":\"bob$SUFFIX\",\"password\":\"password123\"}" "$JAR_B")"

# 2. Alice: akun + konten (id = UUID string → wajib dikutip di JSON)
echo "2. alice account: $(api POST /api/accounts "{\"platform\":\"instagram\",\"handle\":\"@alice$SUFFIX\",\"brand\":\"AliceCo\"}" "$JAR_A") id=$(jval id)"
ACC_ID="$(jval id)"
echo "2. alice content: $(api POST /api/content "{\"account_id\":\"$ACC_ID\",\"kind\":\"image\",\"title\":\"Post 1\",\"caption\":\"Halo\",\"status\":\"approved\"}" "$JAR_A") id=$(jval id)"

# 3. Isolasi
api GET /api/accounts - "$JAR_B" >/dev/null; echo "3. bob accounts (harus kosong []): $(bodytext)"
echo "3. bob akses account alice (harus 404): $(api GET "/api/accounts/$ACC_ID" - "$JAR_B")"
echo "3. tanpa login (harus 401): $(api GET /api/accounts - -)"

# 4. Affiliate link + shortlink publik
echo "4. alice link: $(api POST /api/affiliate/links "{\"target_url\":\"https://example.com/produk\",\"label\":\"Link A\"}" "$JAR_A") code=$(jval code)"
LINK_ID="$(jval id)"; LINK_CODE="$(jval code)"
echo "4. GET /l/... (harus 302/307): $(curl -sS -o /dev/null -w '%{http_code} -> %{redirect_url}' "$BASE/l/$LINK_CODE")"
api GET "/api/affiliate/links/$LINK_ID/stats" - "$JAR_A" >/dev/null
echo "4. stats (klik harus >=1): klik=$(jval clicks)"

# 5. Conversions
echo "5. conversion: $(api POST /api/conversions "{\"link_id\":\"$LINK_ID\",\"kind\":\"sale\",\"amount\":150000,\"commission\":15000,\"status\":\"confirmed\"}" "$JAR_A")"
api GET /api/analytics/summary - "$JAR_A" >/dev/null; echo "5. analytics alice: $(bodytext)"

# 6. Tasks: buat, klaim, selesai
echo "6. task dibuat: $(api POST /api/tasks "{\"kind\":\"content\",\"title\":\"Bikin 3 ide konten\",\"brief\":\"Untuk brand AliceCo\"}" "$JAR_A") id=$(jval id)"
TASK_ID="$(jval id)"
api PATCH "/api/tasks/$TASK_ID" "{\"status\":\"in_progress\"}" "$JAR_A" >/dev/null
api GET "/api/tasks/$TASK_ID" - "$JAR_A" >/dev/null
echo "6. claim (in_progress): $(jval status)"; USER_ID="$(jval user_id)"
echo "6. complete: $(api POST "/api/tasks/$TASK_ID/complete" "{\"status\":\"done\",\"result\":\"3 ide selesai\"}" "$JAR_A") status=$(jval status)"
[ -f "worker/inbox/$USER_ID/$TASK_ID/brief.md" ] && echo "6. brief di worker/inbox: true" || echo "6. brief di worker/inbox: false (cek path by user_id)"

# 7. Bob tidak bisa complete task Alice (harus 404)
echo "7. bob complete task alice (harus 404): $(api POST "/api/tasks/$TASK_ID/complete" "{\"status\":\"failed\",\"result\":\"usik\"}" "$JAR_B")"

# 8. Assets: upload + download + isolasi
PNG="$(mktemp)"; printf '\x89PNG\r\n\x1a\n' > "$PNG"; head -c 24 /dev/zero >> "$PNG"
UP_CODE="$(curl -sS -o "$BODY" -w '%{http_code}' -b "$JAR_A" -c "$JAR_A" -H 'Content-Type: application/octet-stream' \
  --data-binary "@$PNG" "$BASE/api/assets?filename=test.png&kind=image")"
rm -f "$PNG"; ASSET_ID="$(jval id)"
echo "8. upload asset: $UP_CODE id=$ASSET_ID"
echo "8. download asset alice (harus 200): $(api GET "/api/assets/$ASSET_ID" - "$JAR_A")"
echo "8. bob download asset alice (harus 404): $(api GET "/api/assets/$ASSET_ID" - "$JAR_B")"

# 9. Frontend tersaji
echo "9. GET / (harus 200 html): $(api GET / - -)"

# 10. Logout
api POST /api/auth/logout - "$JAR_A" >/dev/null
echo "10. setelah logout (harus 401): $(api GET /api/auth/me - "$JAR_A")"

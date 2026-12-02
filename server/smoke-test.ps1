# Smoke test end-to-end: auth multi-user, isolasi data, shortlink, tasks, assets, conversions.
# Pakai: powershell -File server/smoke-test.ps1  (server harus jalan di localhost:8090)
$ErrorActionPreference = "Stop"
$base = "http://localhost:8090"
$suffix = Get-Random -Maximum 99999

function Api($method, $path, $body, $session) {
    $p = @{ Method = $method; Uri = "$base$path"; ContentType = "application/json" }
    if ($body) { $p.Body = ($body | ConvertTo-Json) }
    if ($session) { $p.WebSession = $session }
    try { Invoke-WebRequest @p -UseBasicParsing } catch { return $_.Exception.Response }
}

$sA = New-Object Microsoft.PowerShell.Commands.WebRequestSession
$sB = New-Object Microsoft.PowerShell.Commands.WebRequestSession

# 1. Register dua user (user pertama dari DB ini = owner)
$a = Api POST "/api/auth/register" @{ username = "alice$suffix"; password = "password123" } $sA
$b = Api POST "/api/auth/register" @{ username = "bob$suffix"; password = "password123" } $sB
"1. register alice: $($a.StatusCode)"
"1. register bob:   $($b.StatusCode)"

# 2. Alice: akun + konten
$acc = Api POST "/api/accounts" @{ platform = "instagram"; handle = "@alice$suffix"; brand = "AliceCo" } $sA
$accObj = ($acc.Content | ConvertFrom-Json).result
"2. alice account: $($acc.StatusCode) id=$($accObj.id)"
$cnt = Api POST "/api/content" @{ account_id = $accObj.id; kind = "image"; title = "Post 1"; caption = "Halo"; status = "approved" } $sA
$cntObj = ($cnt.Content | ConvertFrom-Json).result
"2. alice content: $($cnt.StatusCode) id=$($cntObj.id)"

# 3. Isolasi
$bobAccounts = (Api GET "/api/accounts" $null $sB).Content
"3. bob accounts (harus kosong): $bobAccounts"
"3. bob akses account alice (harus 404): $((Api GET "/api/accounts/$($accObj.id)" $null $sB).StatusCode)"
"3. tanpa login (harus 401): $((Api GET "/api/accounts" $null $null).StatusCode)"

# 4. Affiliate link + shortlink publik
$link = Api POST "/api/affiliate/links" @{ target_url = "https://example.com/produk"; label = "Link A" } $sA
$linkObj = ($link.Content | ConvertFrom-Json).result
"4. alice link: $($link.StatusCode) code=$($linkObj.code)"
try {
    Invoke-WebRequest -Uri "$base/l/$($linkObj.code)" -UseBasicParsing -MaximumRedirection 0 | Out-Null
    "4. GET /l/... : TIDAK ADA REDIRECT (salah!)"
} catch {
    $redirect = $_.Exception.Response
    "4. GET /l/... (harus 302/307): $([int]$redirect.StatusCode) -> $($redirect.Headers['Location'])"
}
$stats = ($linkStats = (Api GET "/api/affiliate/links/$($linkObj.id)/stats" $null $sA).Content | ConvertFrom-Json).result
"4. stats (klik harus >=1): klik=$($stats.clicks)"

# 5. Conversions
$conv = Api POST "/api/conversions" @{ link_id = $linkObj.id; kind = "sale"; amount = 150000; commission = 15000; status = "confirmed" } $sA
"5. conversion: $($conv.StatusCode)"
"5. analytics alice: " + (Api GET "/api/analytics/summary" $null $sA).Content

# 6. Tasks: buat, klaim, selesai
$task = Api POST "/api/tasks" @{ kind = "content"; title = "Bikin 3 ide konten"; brief = "Untuk brand AliceCo" } $sA
$taskObj = ($task.Content | ConvertFrom-Json).result
"6. task dibuat: $($task.StatusCode) id=$($taskObj.id)"
$null = Api PATCH "/api/tasks/$($taskObj.id)" @{ status = "in_progress" } $sA
"6. claim (in_progress): $((($t2 = (Api GET "/api/tasks/$($taskObj.id)" $null $sA).Content | ConvertFrom-Json).result).status)"
$done = Api POST "/api/tasks/$($taskObj.id)/complete" @{ status = "done"; result = "3 ide selesai" } $sA
"6. complete: $($done.StatusCode) status=$((($done.Content | ConvertFrom-Json).result).status)"
"6. brief ada di worker/inbox: $(Test-Path "worker/inbox/$(($t2.result).user_id)/$($taskObj.id)/brief.md" -PathType Leaf -ErrorAction SilentlyContinue) (path by user_id, cek manual)"
"6. report mirror: $(Test-Path '..\worker\outbox' -PathType Container -ErrorAction SilentlyContinue)"

# 7. Bob tidak bisa complete task Alice (harus 404)
$bobTask = Api POST "/api/tasks/$($taskObj.id)/complete" @{ status = "failed"; result = "usik" } $sB
"7. bob complete task alice (harus 404): $($bobTask.StatusCode)"

# 8. Assets: upload + download + isolasi
$png = [byte[]](0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A) + [byte[]]::new(24)
$pA = @{ Method = "POST"; Uri = "$base/api/assets?filename=test.png&kind=image"; ContentType = "application/octet-stream"; Body = $png; WebSession = $sA }
$asset = (Invoke-WebRequest @pA -UseBasicParsing).Content | ConvertFrom-Json
"8. upload asset: id=$($asset.result.id)"
$dl = Invoke-WebRequest -Uri "$base/api/assets/$($asset.result.id)" -UseBasicParsing -WebSession $sA
"8. download asset (harus 200 + image/png): $($dl.StatusCode) $($dl.Headers['Content-Type'])"
"8. bob download asset alice (harus 404): $((Api GET "/api/assets/$($asset.result.id)" $null $sB).StatusCode)"

# 9. Frontend tersaji
$idx = Invoke-WebRequest -Uri "$base/" -UseBasicParsing
"9. GET / (harus 200 html): $($idx.StatusCode) $($idx.Headers['Content-Type'])"

# 10. Logout
$null = Api POST "/api/auth/logout" $null $sA
"10. setelah logout (harus 401): $((Api GET "/api/auth/me" $null $sA).StatusCode)"

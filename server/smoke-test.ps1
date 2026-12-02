# Smoke test end-to-end: auth multi-user, isolasi data, shortlink.
# Pakai: powershell -File server/smoke-test.ps1  (server harus jalan di localhost:8090)
$ErrorActionPreference = "Stop"
$base = "http://localhost:8090"

function Api($method, $path, $body, $session) {
    $p = @{ Method = $method; Uri = "$base$path"; ContentType = "application/json" }
    if ($body) { $p.Body = ($body | ConvertTo-Json) }
    if ($session) { $p.WebSession = $session }
    try { Invoke-WebRequest @p -UseBasicParsing } catch { return $_.Exception.Response }
}

# Sesi terpisah per user (cookie login masing-masing)
$sA = New-Object Microsoft.PowerShell.Commands.WebRequestSession
$sB = New-Object Microsoft.PowerShell.Commands.WebRequestSession

# 1. Register alice (user pertama = owner) dan bob
$a = Api POST "/api/auth/register" @{ username = "alice"; password = "password123" } $sA
$b = Api POST "/api/auth/register" @{ username = "bob"; password = "password123" } $sB
"1. register alice: $($a.StatusCode) $($a.Content)"
"1. register bob:   $($b.StatusCode) $($b.Content)"

# 2. me (siapa yang login)
"2. me alice: " + (Api GET "/api/auth/me" $null $sA).Content

# 3. Alice buat akun + konten
$acc = Api POST "/api/accounts" @{ platform = "instagram"; handle = "@alicebrand"; brand = "AliceCo" } $sA
$accObj = ($acc.Content | ConvertFrom-Json).result
"3. alice account: $($acc.StatusCode) id=$($accObj.id)"

$cnt = Api POST "/api/content" @{ account_id = $accObj.id; kind = "image"; title = "Post 1"; caption = "Halo"; status = "approved" } $sA
$cntObj = ($cnt.Content | ConvertFrom-Json).result
"3. alice content: $($cnt.StatusCode) id=$($cntObj.id)"

# 4. Isolasi: Bob tidak melihat data Alice
$bobAccounts = (Api GET "/api/accounts" $null $sB).Content
"4. bob accounts (harus kosong): $bobAccounts"
$bobGetA = Api GET "/api/accounts/$($accObj.id)" $null $sB
"4. bob akses account alice (harus 404): $($bobGetA.StatusCode)"
$bobGetC = Api GET "/api/content/$($cntObj.id)" $null $sB
"4. bob akses content alice (harus 404): $($bobGetC.StatusCode)"

# 5. Tanpa login = 401
$noAuth = Api GET "/api/accounts" $null $null
"5. tanpa login (harus 401): $($noAuth.StatusCode)"

# 6. Affiliate link + shortlink publik
$link = Api POST "/api/affiliate/links" @{ target_url = "https://example.com/produk"; label = "Link A" } $sA
$linkObj = ($link.Content | ConvertFrom-Json).result
"6. alice link: $($link.StatusCode) code=$($linkObj.code)"

try {
    Invoke-WebRequest -Uri "$base/l/$($linkObj.code)" -UseBasicParsing -MaximumRedirection 0 | Out-Null
    "6. GET /l/$($linkObj.code): TIDAK ADA REDIRECT (salah!)"
} catch {
    $redirect = $_.Exception.Response
    "6. GET /l/$($linkObj.code) (harus 302): $([int]$redirect.StatusCode) -> $($redirect.Headers['Location'])"
}

$stats = (Api GET "/api/affiliate/links/$($linkObj.id)/stats" $null $sA).Content
"6. stats alice (klik harus 1): $stats"

# 7. Analytics per user
"7. analytics alice: " + (Api GET "/api/analytics/summary" $null $sA).Content
"7. analytics bob:   " + (Api GET "/api/analytics/summary" $null $sB).Content

# 8. Logout alice -> me harus 401
Api POST "/api/auth/logout" $null $sA | Out-Null
$after = Api GET "/api/auth/me" $null $sA
"8. setelah logout (harus 401): $($after.StatusCode)"

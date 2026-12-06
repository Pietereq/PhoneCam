@echo off
chcp 65001 >nul
title PhoneCam Diagnostyka
powershell -NoProfile -ExecutionPolicy Bypass -Command "& ([ScriptBlock]::Create((Get-Content -LiteralPath '%~f0' -Encoding UTF8 | Select-Object -Skip 5) -join [Environment]::NewLine))"
exit /b
# --- PowerShell Diagnostic Script ---
$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$out = New-Object System.Collections.Generic.List[string]
function Add-Line([string]$t = '') {
  $out.Add($t)
  Write-Host $t
}
function Add-Header([string]$title) {
  Add-Line ''
  Add-Line ("==================== " + $title + " ====================")
}

Add-Line "PhoneCam Diagnostyka v1 (bez sekretow, bez kluczy prywatnych)"
Add-Line ("Data: " + (Get-Date -Format 'yyyy-MM-dd HH:mm:ss') + " | Host: $env:COMPUTERNAME | OS: " + [Environment]::OSVersion.VersionString)

Add-Header "1. WERSJA PHONECAM I PROCESY"
$instExe = Join-Path $env:LOCALAPPDATA 'Programs\PhoneCam\PhoneCam.exe'
if (Test-Path $instExe) {
  $vi = (Get-Item $instExe).VersionInfo
  Add-Line "Zainstalowany EXE: $instExe | FileVersion=$($vi.FileVersion) | ProductVersion=$($vi.ProductVersion)"
} else {
  Add-Line "BRAK zainstalowanego EXE w $instExe (moze uruchomiona wersja portable)"
}
$procs = Get-Process -Name 'PhoneCam*' -ErrorAction SilentlyContinue
if ($procs) {
  foreach ($p in $procs) {
    $path = try { $p.Path } catch { '?' }
    Add-Line "Proces PhoneCam: PID=$($p.Id) | Start=$($p.StartTime) | Path=$path"
  }
} else {
  Add-Line "UWAGA: Proces PhoneCam.exe NIE jest uruchomiony! (Uruchom PhoneCam przed diagnostyka)"
}

Add-Header "2. WYKRYTE PRZEGLADARKI (OKNO APLIKACJI)"
$pf86 = [Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
$pf64 = [Environment]::GetEnvironmentVariable('ProgramFiles')
$bPaths = @(
  "$pf86\Microsoft\Edge\Application\msedge.exe",
  "$pf64\Microsoft\Edge\Application\msedge.exe",
  "$pf64\Google\Chrome\Application\chrome.exe",
  "$pf86\Google\Chrome\Application\chrome.exe",
  "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe",
  "$pf64\BraveSoftware\Brave-Browser\Application\brave.exe",
  "$env:LOCALAPPDATA\BraveSoftware\Brave-Browser\Application\brave.exe",
  "$env:LOCALAPPDATA\Vivaldi\Application\vivaldi.exe",
  "$env:LOCALAPPDATA\Programs\Opera GX\opera.exe",
  "$env:LOCALAPPDATA\Programs\Opera\opera.exe"
)
$foundAny = $false
foreach ($bp in $bPaths) {
  if (Test-Path $bp) { Add-Line "  [OK] $bp"; $foundAny = $true }
}
foreach ($ec in @("$pf86\Microsoft\EdgeCore", "$pf64\Microsoft\EdgeCore")) {
  if (Test-Path $ec) { Add-Line "  [OK] EdgeCore: $ec"; $foundAny = $true }
}
if (-not $foundAny) { Add-Line "  [BRAK] Nie znaleziono zadnej przegladarki Chromium w typowych sciezkach!" }
$defProg = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice' -ErrorAction SilentlyContinue).ProgId
Add-Line "Domyslna przegladarka HTTPS (ProgId): $defProg"

Add-Header "3. PORTY NASLUCHUJACE 8080 I 8443"
$conns = Get-NetTCPConnection -State Listen -LocalPort 8080,8443 -ErrorAction SilentlyContinue
if ($conns) {
  foreach ($c in $conns) {
    $pname = (Get-Process -Id $c.OwningProcess -ErrorAction SilentlyContinue).ProcessName
    Add-Line ("  LISTEN {0}:{1} -> PID={2} ({3})" -f $c.LocalAddress, $c.LocalPort, $c.OwningProcess, $pname)
  }
} else {
  Add-Line "  BRAK nasluchu na portach 8080 / 8443!"
}

Add-Header "4. KARTY SIECIOWE IPv4, BRAMY I PROFILE"
$gws = @(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -AddressFamily IPv4 -ErrorAction SilentlyContinue | Select-Object -ExpandProperty InterfaceIndex -Unique)
Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' } | ForEach-Object {
  $ad = Get-NetAdapter -InterfaceIndex $_.InterfaceIndex -ErrorAction SilentlyContinue
  $hasGw = if ($gws -contains $_.InterfaceIndex) { 'GW' } else { 'no-gw' }
  Add-Line ("  IP={0}/{1} | Alias={2} | Status={3} | {4} | Desc={5}" -f $_.IPAddress, $_.PrefixLength, $_.InterfaceAlias, $ad.Status, $hasGw, $ad.InterfaceDescription)
}
Get-NetConnectionProfile -ErrorAction SilentlyContinue | ForEach-Object {
  Add-Line ("  Profil: Name={0} | Alias={1} | Category={2} | IPv4={3}" -f $_.Name, $_.InterfaceAlias, $_.NetworkCategory, $_.IPv4Connectivity)
}

Add-Header "5. ZAPORA WINDOWS I ZEWNETRZNE FIREWALLE"
Get-NetFirewallProfile -ErrorAction SilentlyContinue | ForEach-Object {
  Add-Line ("  WinFW {0}: Enabled={1} | DefaultInbound={2}" -f $_.Name, $_.Enabled, $_.DefaultInboundAction)
}
$rules = Get-NetFirewallRule -DisplayName '*PhoneCam*' -ErrorAction SilentlyContinue
if ($rules) {
  foreach ($r in $rules) {
    $pf = $r | Get-NetFirewallPortFilter -ErrorAction SilentlyContinue
    $af = $r | Get-NetFirewallAddressFilter -ErrorAction SilentlyContinue
    Add-Line ("  Regula: {0} | Enabled={1} | Action={2} | Profile={3} | Proto={4} | Ports={5} | Remote={6}" -f $r.DisplayName, $r.Enabled, $r.Action, $r.Profile, $pf.Protocol, ($pf.LocalPort -join ','), ($af.RemoteAddress -join ','))
  }
} else {
  Add-Line "  BRAK regul *PhoneCam* w Zaporze Windows!"
}
$fw3 = Get-CimInstance -Namespace root/SecurityCenter2 -ClassName FirewallProduct -ErrorAction SilentlyContinue
if ($fw3) {
  foreach ($f in $fw3) { Add-Line ("  SecurityCenter2 Firewall: {0} (state={1})" -f $f.displayName, $f.productState) }
}
$av3 = Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct -ErrorAction SilentlyContinue
if ($av3) {
  foreach ($a in $av3) { Add-Line ("  SecurityCenter2 AntiVirus: {0} (state={1})" -f $a.displayName, $a.productState) }
}

Add-Header "6. CERTYFIKAT I CONFIG (%APPDATA%\PhoneCam)"
$metaPath = Join-Path $env:APPDATA 'PhoneCam\certs\metadata.json'
if (Test-Path $metaPath) {
  $meta = Get-Content $metaPath -Raw | ConvertFrom-Json
  Add-Line ("  Cert schema={0} | Host={1} | ValidTo={2}" -f $meta.schema_version, $meta.mdns_host, $meta.valid_to)
  Add-Line ("  Cert SAN IPs: " + ($meta.san_ips -join ', '))
  Add-Line ("  Cert CA FP: " + $meta.ca_fingerprint_sha256)
} else {
  Add-Line "  BRAK $metaPath"
}

Add-Header "7. STAN API PHONECAM (127.0.0.1:8080)"
$st = $null
try {
  $st = Invoke-RestMethod -Uri 'http://127.0.0.1:8080/api/state' -TimeoutSec 3
  Add-Line ("  API version={0} | https_running={1} | active_lan_ip={2}" -f $st.version, $st.https_running, $st.active_lan_ip)
  Add-Line ("  URLs: pair={0} | ca={1}" -f $st.urls.phone_ip_url, $st.urls.ca_setup_ip_url)
  Add-Line ("  Signaling: state={0} | phone_connected={1} | code={2}" -f $st.signaling.state, $st.signaling.phone_connected, $st.signaling.pairing_code)
  if ($st.diagnostics) {
    $d = $st.diagnostics
    Add-Line ("  Diag: https_port={0} | ca_port={1} | cert_ip={2} | browser={3}" -f $d.https_port_local_ok, $d.ca_http_port_local_ok, $d.cert_covers_active_ip, $d.app_browser_detected)
    Add-Line ("  Hits: http_ca={0} | https_tcp={1} | https_ok={2} | tls_err={3} | last_peer={4}" -f $d.http_ca_hits, $d.https_tcp_hits, $d.https_ok_hits, $d.tls_errors, $d.last_peer_ip)
    if ($d.last_tls_error) { Add-Line ("  Last TLS Error: " + $d.last_tls_error) }
  }
  if ($st.network.warnings) {
    Add-Line ("  Warnings: " + ($st.network.warnings -join ' | '))
  }
} catch {
  Add-Line ("  BLAD polaczenia z http://127.0.0.1:8080/api/state: " + $_.Exception.Message)
}

if ($st -and $st.active_lan_ip) {
  Add-Header "8. LOKALNY TEST POLACZENIA NA IP LAN ($($st.active_lan_ip))"
  foreach ($port in @(8080, 8443)) {
    $t = Test-NetConnection -ComputerName $st.active_lan_ip -Port $port -WarningAction SilentlyContinue
    Add-Line ("  Test TCP {0}:{1} -> TcpTestSucceeded={2}" -f $st.active_lan_ip, $port, $t.TcpTestSucceeded)
  }
}

if ($st -and -not $env:PHONECAM_DIAG_NONINTERACTIVE) {
  Write-Host ''
  Write-Host ">>> TEST NA ZYWO Z TELEFONEM <<<" -ForegroundColor Yellow
  Write-Host ("1. Otworz teraz na telefonie (Wi-Fi): http://" + $st.active_lan_ip + ":8080/") -ForegroundColor Cyan
  Write-Host ("2. Potem otworz: https://" + $st.active_lan_ip + ":8443/phone") -ForegroundColor Cyan
  Write-Host "3. Po probie na telefonie nacisnij ENTER w tym oknie..." -ForegroundColor Yellow
  Read-Host | Out-Null
}

Add-Header "9. LOGI PHONECAM (OSTATNIE 30 LINII PO PROBIE)"
try {
  $st2 = Invoke-RestMethod -Uri 'http://127.0.0.1:8080/api/state' -TimeoutSec 3
  if ($st2.diagnostics) {
    $d2 = $st2.diagnostics
    Add-Line ("  Hits PO PROBIE: http_ca={0} | https_tcp={1} | https_ok={2} | tls_err={3} | last_peer={4} | tls_err_msg={5}" -f $d2.http_ca_hits, $d2.https_tcp_hits, $d2.https_ok_hits, $d2.tls_errors, $d2.last_peer_ip, $d2.last_tls_error)
  }
  $logs = Invoke-RestMethod -Uri 'http://127.0.0.1:8080/api/logs' -TimeoutSec 3
  $lines = ($logs.text -split "`r?`n") | Where-Object { $_ -ne '' }
  $tail = if ($lines.Count -gt 30) { $lines[($lines.Count - 30)..($lines.Count - 1)] } else { $lines }
  foreach ($l in $tail) { Add-Line ("  " + $l) }
} catch {
  Add-Line ("  Nie udalo sie pobrac /api/logs: " + $_.Exception.Message)
}

$reportPath = Join-Path ([Environment]::GetFolderPath('Desktop')) 'PhoneCam-Diag-Report.txt'
[System.IO.File]::WriteAllLines($reportPath, $out, [System.Text.UTF8Encoding]::new($false))
Write-Host ''
Write-Host "============================================================" -ForegroundColor Green
Write-Host "Raport zapisany na Pulpicie: $reportPath" -ForegroundColor Green
Write-Host "Wyslij ten plik lub screena z tego okna!" -ForegroundColor Green
Write-Host "============================================================" -ForegroundColor Green
if (-not $env:PHONECAM_DIAG_NONINTERACTIVE) {
  Read-Host "Nacisnij ENTER, aby zamknac" | Out-Null
}

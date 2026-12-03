param(
    [string[]]$ExtraIp = @(),
    [string[]]$ExtraHost = @(),
    [switch]$ForceCA
)

$ErrorActionPreference = "Stop"

# Locate OpenSSL (PATH or Git for Windows)
$openssl = $null
$cmd = Get-Command openssl -ErrorAction SilentlyContinue
if ($cmd) {
    $openssl = $cmd.Source
} else {
    $candidates = @(
        "C:\Program Files\Git\usr\bin\openssl.exe",
        "C:\Program Files (x86)\Git\usr\bin\openssl.exe"
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { $openssl = $c; break }
    }
}

if (-not $openssl) {
    throw "Nie znaleziono OpenSSL ani w PATH, ani w Git for Windows. Zainstaluj OpenSSL lub Git for Windows."
}

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$certDir = Join-Path $repoRoot "certs"
New-Item -ItemType Directory -Force -Path $certDir | Out-Null

$caKey = Join-Path $certDir "ca.key"
$caCrt = Join-Path $certDir "ca.crt"
$caCer = Join-Path $certDir "phonecam-root-ca.cer"
$caMobileConfig = Join-Path $certDir "phonecam-root-ca.mobileconfig"
$caCfg = Join-Path $certDir "ca-openssl.cnf"

$srvKey = Join-Path $certDir "server.key"
$srvCsr = Join-Path $certDir "server.csr"
$srvCrt = Join-Path $certDir "server.crt"
$srvExt = Join-Path $certDir "server-ext.cnf"

# Detect active local IPv4 addresses + hostname
$hostname = [System.Net.Dns]::GetHostName()
$lanIps = @(
    Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
    Where-Object {
        $_.IPAddress -notlike "127.*" -and
        $_.IPAddress -notlike "169.254.*" -and
        $_.PrefixOrigin -ne "WellKnown"
    } |
    Select-Object -ExpandProperty IPAddress -Unique
)

$allIps = @("127.0.0.1") + $lanIps + $ExtraIp | Where-Object { $_ } | Select-Object -Unique
$allHosts = @("localhost", $hostname, "$hostname.local") + $ExtraHost | Where-Object { $_ } | Select-Object -Unique

Write-Output "Uzywam OpenSSL: $openssl"
Write-Output "Katalog certyfikatow: $certDir"
Write-Output "Wykryte adresy IP do SAN: $($allIps -join ', ')"
Write-Output "Wykryte nazwy hosta do SAN: $($allHosts -join ', ')"

# 1. Generate local Root CA (reused on server cert renewal unless -ForceCA)
if ($ForceCA -or -not (Test-Path $caKey) -or -not (Test-Path $caCrt)) {
    Write-Output "`n[1/4] Generowanie lokalnego urzedu certyfikacji (PhoneCam Local Root CA)..."
    @"
[req]
distinguished_name = req_dn
x509_extensions = v3_ca
prompt = no

[req_dn]
C = PL
O = PhoneCam Local
CN = PhoneCam Local Root CA

[v3_ca]
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid:always,issuer
basicConstraints = critical, CA:TRUE, pathlen:0
keyUsage = critical, keyCertSign, cRLSign
"@ | Set-Content -Path $caCfg -Encoding ASCII

    & $openssl genrsa -out $caKey 2048 2>$null
    if ($LASTEXITCODE -ne 0) { throw "Blad generowania klucza CA." }

    & $openssl req -x509 -new -nodes -key $caKey -sha256 -days 3650 -out $caCrt -config $caCfg
    if ($LASTEXITCODE -ne 0) { throw "Blad generowania certyfikatu CA." }

    & $openssl x509 -in $caCrt -outform der -out $caCer
    if ($LASTEXITCODE -ne 0) { throw "Blad konwersji CA do formatu DER (.cer)." }
} else {
    Write-Output "`n[1/4] Uzywam istniejacego PhoneCam Local Root CA (uzyj -ForceCA aby wygenerowac nowy)."
    if (-not (Test-Path $caCer)) {
        & $openssl x509 -in $caCrt -outform der -out $caCer
    }
}

# 2. Generate Apple Configuration Profile (.mobileconfig) wrapping the Root CA for cleaner iOS UX
Write-Output "`n[2/4] Generowanie profilu iOS (.mobileconfig) dla PhoneCam Local Root CA..."
$cerBytes = [System.IO.File]::ReadAllBytes($caCer)
$cerBase64 = [System.Convert]::ToBase64String($cerBytes, [System.Base64FormattingOptions]::InsertLineBreaks)
$sha = [System.Security.Cryptography.SHA256]::Create()
$hashBytes = $sha.ComputeHash($cerBytes)
$hashHex = ([System.BitConverter]::ToString($hashBytes) -replace "-", "").ToLowerInvariant()
# Deterministic UUIDs derived from CA hash so reinstalling does not duplicate profiles
$rootUuid = "{0}-{1}-{2}-{3}-{4}" -f $hashHex.Substring(0,8), $hashHex.Substring(8,4), "4$($hashHex.Substring(13,3))", "a$($hashHex.Substring(17,3))", $hashHex.Substring(20,12)
$certUuid = "{0}-{1}-{2}-{3}-{4}" -f $hashHex.Substring(32,8), $hashHex.Substring(40,4), "4$($hashHex.Substring(45,3))", "b$($hashHex.Substring(49,3))", $hashHex.Substring(52,12)

$mobileConfigXml = @"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>PayloadContent</key>
  <array>
    <dict>
      <key>PayloadCertificateFileName</key>
      <string>phonecam-root-ca.cer</string>
      <key>PayloadContent</key>
      <data>
$cerBase64
      </data>
      <key>PayloadDescription</key>
      <string>Lokalny certyfikat urzedu certyfikacji PhoneCam dla bezpiecznego HTTPS w sieci LAN ($hostname.local).</string>
      <key>PayloadDisplayName</key>
      <string>PhoneCam Local Root CA</string>
      <key>PayloadIdentifier</key>
      <string>local.phonecam.ca.cert.$hostname</string>
      <key>PayloadType</key>
      <string>com.apple.security.root</string>
      <key>PayloadUUID</key>
      <string>$certUuid</string>
      <key>PayloadVersion</key>
      <integer>1</integer>
    </dict>
  </array>
  <key>PayloadDescription</key>
  <string>Instaluje lokalny certyfikat CA dla aplikacji PhoneCam, aby Safari moglo bezpiecznie polaczyc sie z komputerem $hostname w sieci LAN bez chmury.</string>
  <key>PayloadDisplayName</key>
  <string>PhoneCam — Lokalny HTTPS (LAN)</string>
  <key>PayloadIdentifier</key>
  <string>local.phonecam.ca.profile.$hostname</string>
  <key>PayloadOrganization</key>
  <string>PhoneCam Local ($hostname)</string>
  <key>PayloadRemovalDisallowed</key>
  <false/>
  <key>PayloadType</key>
  <string>Configuration</string>
  <key>PayloadUUID</key>
  <string>$rootUuid</string>
  <key>PayloadVersion</key>
  <integer>1</integer>
</dict>
</plist>
"@
[System.IO.File]::WriteAllText($caMobileConfig, $mobileConfigXml, (New-Object System.Text.UTF8Encoding($false)))

# 3. Generate Server Leaf Certificate with SANs (valid 365 days <= Apple 398-day limit)
Write-Output "`n[3/4] Generowanie certyfikatu serwera HTTPS z SAN (wazny 365 dni)..."
$sanEntries = @()
$dnsIdx = 1
foreach ($h in $allHosts) {
    $sanEntries += "DNS.$dnsIdx = $h"
    $dnsIdx++
}
$ipIdx = 1
foreach ($ip in $allIps) {
    $sanEntries += "IP.$ipIdx = $ip"
    $ipIdx++
}

$primaryCn = "$hostname.local"

@"
authorityKeyIdentifier = keyid,issuer
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature, keyEncipherment
extendedKeyUsage = serverAuth
subjectKeyIdentifier = hash
subjectAltName = @alt_names

[alt_names]
$($sanEntries -join "`n")
"@ | Set-Content -Path $srvExt -Encoding ASCII

& $openssl genrsa -out $srvKey 2048 2>$null
if ($LASTEXITCODE -ne 0) { throw "Blad generowania klucza serwera." }

& $openssl req -new -key $srvKey -out $srvCsr -subj "/C=PL/O=PhoneCam Local/CN=$primaryCn"
if ($LASTEXITCODE -ne 0) { throw "Blad generowania CSR serwera." }

& $openssl x509 -req -in $srvCsr -CA $caCrt -CAkey $caKey -CAcreateserial `
    -out $srvCrt -days 365 -sha256 -extfile $srvExt
if ($LASTEXITCODE -ne 0) { throw "Blad podpisywania certyfikatu serwera." }

# Clean temporary CSR/config files
Remove-Item -Path $srvCsr, $srvExt, $caCfg -ErrorAction SilentlyContinue

# 4. Verify certificate chain and print summary
Write-Output "`n[4/4] Weryfikacja lancucha certyfikatow..."
$verifyOut = & $openssl verify -CAfile $caCrt $srvCrt
if ($LASTEXITCODE -ne 0) { throw "Weryfikacja certyfikatu nie powiodla sie: $verifyOut" }
Write-Output $verifyOut

Write-Output "`nSzczegoly certyfikatu serwera:"
& $openssl x509 -in $srvCrt -noout -subject -issuer -dates -ext subjectAltName,extendedKeyUsage

Write-Output "`nGotowe! Pliki wygenerowane w: $certDir"
Write-Output "  Profil iOS (.mobileconfig): $caMobileConfig"
Write-Output "  Root CA (.cer):             $caCer"
Write-Output "  Certyfikat serwera:         $srvCrt"
Write-Output "  Klucz serwera:              $srvKey"

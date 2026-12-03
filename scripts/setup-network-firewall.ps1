<#
.SYNOPSIS
  Konfiguruje lokalna siec i precyzyjne reguly Windows Firewall dla PhoneCam (Etap 1).
  Uruchamia sie ponownie z uprawnieniami Administratora (standardowy monit UAC), jesli potrzeba.
#>
param(
    [switch]$KeepPublicProfile,
    [int[]]$Ports = @(8443, 8080)
)

$ErrorActionPreference = "Stop"

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Output "Wymagane sa uprawnienia Administratora do zmiany profilu sieci i regul Windows Firewall."
    Write-Output "Uruchamiam monit UAC..."
    $argList = @("-NoExit", "-File", "`"$PSCommandPath`"")
    if ($KeepPublicProfile) { $argList += "-KeepPublicProfile" }
    Start-Process -FilePath "powershell.exe" -Verb RunAs -ArgumentList $argList
    exit 0
}

Write-Output "=== Konfiguracja sieci i Windows Firewall dla PhoneCam ==="

$profiles = Get-NetConnectionProfile | Where-Object { $_.IPv4Connectivity -ne "Disconnected" }
foreach ($p in $profiles) {
    Write-Output ("Wykryty interfejs: {0} (Siec: {1}, Profil: {2})" -f $p.InterfaceAlias, $p.Name, $p.NetworkCategory)
    if (-not $KeepPublicProfile -and $p.NetworkCategory -eq "Public") {
        Write-Output " -> Przelaczanie interfejsu '$($p.InterfaceAlias)' z Public na Private (domowa siec LAN)..."
        Set-NetConnectionProfile -InterfaceIndex $p.InterfaceIndex -NetworkCategory Private
    }
}

$ruleName = "PhoneCam Stage 1 Spike (LAN)"
$existing = Get-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue
if ($existing) {
    Write-Output "Usuwanie poprzedniej reguly '$ruleName' przed odtworzeniem..."
    Remove-NetFirewallRule -DisplayName $ruleName
}

$targetProfile = if ($KeepPublicProfile) { "Private,Public" } else { "Private" }
Write-Output "Dodawanie precyzyjnej reguly Windows Firewall: TCP $($Ports -join ', ') (Profil: $targetProfile, tylko lokalna podsiec)..."
New-NetFirewallRule `
    -DisplayName $ruleName `
    -Direction Inbound `
    -Protocol TCP `
    -LocalPort $Ports `
    -RemoteAddress LocalSubnet `
    -Profile $targetProfile `
    -Action Allow | Out-Null

Write-Output "`n[OK] Aktualny stan sieci i reguly Firewall:"
Get-NetConnectionProfile | Select-Object Name, InterfaceAlias, NetworkCategory | Format-Table -AutoSize
Get-NetFirewallRule -DisplayName $ruleName | Select-Object DisplayName, Enabled, Direction, Profile, Action | Format-Table -AutoSize
Write-Output "Gotowe! Mozesz zamknac to okno i uruchomic serwer PhoneCam."

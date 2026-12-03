<#
.SYNOPSIS
  Instaluje Visual Studio 2022 C++ Build Tools (MSVC) wymagane dla Tauri 2 na Windows 11
  oraz konfiguruje toolchain Rust stable-x86_64-pc-windows-msvc.
#>
$ErrorActionPreference = "Stop"

Write-Output "=== Przygotowanie srodowiska MSVC pod Tauri 2 (Windows 11) ==="

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$hasVcTools = $false
if (Test-Path $vswhere) {
    $found = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($found) { $hasVcTools = $true }
}

if (-not $hasVcTools) {
    Write-Output "[1/2] Instalacja Microsoft Visual Studio 2022 Build Tools (workload VCTools) przez winget..."
    Write-Output "Uwaga: Wymaga ok. 4-6 GB miejsca na dysku oraz akceptacji monitu UAC."
    & winget install --id Microsoft.VisualStudio.2022.BuildTools -e `
        --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
    if ($LASTEXITCODE -ne 0) {
        throw "Instalacja Visual Studio Build Tools nie powiodla sie (kod: $LASTEXITCODE)."
    }
} else {
    Write-Output "[1/2] Visual Studio C++ Build Tools sa juz zainstalowane."
}

Write-Output "`n[2/2] Instalacja i aktywacja toolchaina Rust MSVC (stable-x86_64-pc-windows-msvc)..."
& rustup toolchain install stable-x86_64-pc-windows-msvc
& rustup default stable-x86_64-pc-windows-msvc
& rustup show

Write-Output "`n[OK] Srodowisko MSVC dla Tauri 2 gotowe! Uruchom ponownie terminal przed budowaniem Tauri."

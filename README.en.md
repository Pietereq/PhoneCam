<div align="center">

<img src="docs/assets/phonecam-icon.png" alt="PhoneCam Logo" width="112" height="112" />

# PhoneCam

**Turn your iPhone into a wireless 1080p / 60 FPS webcam for Windows 11 — no App Store app, no cloud, and no cable.**

[Polski](README.md) · **English**

[![Release](https://img.shields.io/github/v/release/Pietereq/PhoneCam?style=flat-square&color=30a46c&label=Release)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Pietereq/PhoneCam/ci.yml?style=flat-square&label=Windows%20CI)](https://github.com/Pietereq/PhoneCam/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Windows_11-x64-18191c?style=flat-square&logo=windows11&logoColor=white)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![iPhone](https://img.shields.io/badge/iPhone-Safari_WebRTC-18191c?style=flat-square&logo=apple&logoColor=white)](#quick-start)
[![Rust](https://img.shields.io/badge/Backend-Rust_%2B_Tokio_%2B_Axum-18191c?style=flat-square&logo=rust&logoColor=f59e0b)](#architecture)
[![License](https://img.shields.io/badge/License-MIT-26282e?style=flat-square)](LICENSE)

<br />

### [Download Windows Installer (`PhoneCam-Setup-1.0.0.exe`)](https://github.com/Pietereq/PhoneCam/releases/latest)

*Built-in GitHub Releases auto-updater with **SHA-256** checksum verification.*

</div>

---

## Application Preview

### Studio Graphite (default)
<img src="docs/assets/desktop-graphite.png" alt="PhoneCam v1.0.0 — Studio Graphite" width="100%" />

<details>
<summary><strong>More themes (Swiss Daylight, Analog Console) and iPhone Safari viewfinder</strong></summary>

<br />

#### Swiss Daylight (light studio theme)
<img src="docs/assets/desktop-daylight.png" alt="PhoneCam v1.0.0 — Swiss Daylight" width="100%" />

#### Analog Console (warm amber studio theme)
<img src="docs/assets/desktop-amber.png" alt="PhoneCam — Analog Console" width="100%" />

#### iPhone Safari Viewfinder (hardware zoom, fullscreen, OLED saver)
<p align="center">
  <img src="docs/assets/phone-safari.png" alt="PhoneCam — iPhone Safari" width="320" />
</p>

</details>

---

## What's New in v1.0.0

- **Native Windows System Tray & Startup** — taskbar tray icon with quick actions (*Open PhoneCam*, *Toggle Privacy / BRB*, *New QR Code*, *Quit*), minimize-to-tray on close, and optional launch with Windows (`--minimized`).
- **iPhone Safari Auto-Reconnect** — keeps the camera alive across brief Wi-Fi drops and automatically reconnects with exponential backoff without rescanning the QR code.
- **3-Step First-Run Wizard** — guides new users through Windows network profile/firewall readiness, one-time CA certificate installation, and camera pairing.
- **Studio FX: Pan X / Pan Y + Saved Custom Presets** — fine-tune framing offsets and save/apply your own color presets directly to `config.json`.
- **Dropped Frames Telemetry (`drops`)** — monitors real WebRTC stability alongside live FPS and bitrate.
- **SHA-256 Verified Auto-Updater & GitHub Actions CI/CD** — verifies downloaded installers against `SHA256SUMS.txt` before execution.
- **Graphical Win32 Setup Wizard (`PhoneCam-Setup-1.0.0.exe`)** — choose Desktop/Start Menu shortcuts, Windows startup, and optional standalone `vcam\` DLL support.
- **Bilingual UI (`PL | EN`)** — instant language switching from the top bar.

---

## Key Features

| Feature | Details |
|---|---|
| **Zero iOS App Needed** | Runs directly inside **iPhone Safari** by scanning a QR code on your PC. |
| **100% Local LAN WebRTC** | Direct peer-to-peer video over local Wi-Fi/Ethernet with zero cloud and no mandatory external STUN/TURN. |
| **Windows Virtual Camera (No OBS Required)** | Appears directly as a native webcam in **Discord, Zoom, Teams, Chrome, Edge, and Meet** (with one-click registry rename and standalone `vcam\` folder support). Dedicated **OBS Browser Source** mode is also included. |
| **1080p / 720p & 30 / 60 / Unlocked FPS** | Manual resolution and framerate selector reading actual `track.getSettings()`, `applyConstraints()`, seamless `replaceTrack()`, and frame-drop telemetry. |
| **Zero Background Freeze** | `MediaStreamTrackProcessor` direct frame pipeline + anti-occlusion flags maintain full 60 FPS even when minimized or gaming. |
| **Native iPhone Hardware Zoom & Fullscreen** | Reads real optical zoom capabilities (`getCapabilities().zoom`), supports lens buttons (`0.5×`, `1×`, `2×`, `3×`, `5×`), pinch-to-zoom, fullscreen viewfinder, LED torch, **OLED saver**, and auto-reconnect. |
| **Studio FX & Custom Presets** | Mirror, rotate (`0°/90°/180°/270°`), `Fill 16:9` / `Fit` framing, **Pan X / Pan Y**, built-in and **custom saved color presets**, **Privacy / BRB** slate, **Freeze Frame**, and **PNG Snapshot**. |
| **5 Studio Themes + PL/EN + Tray** | `Studio Graphite`, `OLED Obsidian`, `Swiss Daylight`, `Arctic Slate`, `Analog Console`, `PL | EN` language switcher, and native Windows System Tray. |
| **Built-in Network & Firewall Manager** | Switch Windows network profile (`Public` ↔ `Private`), toggle `LocalSubnet` Firewall rule, and auto-renew TLS server SAN certificates on DHCP IP changes. |
| **SHA-256 Verified Updates** | Checks GitHub Releases in the background and validates installer SHA-256 digests against `SHA256SUMS.txt`. |

---

## Quick Start

1. **Install on Windows 11:**
   Download **`PhoneCam-Setup-1.0.0.exe`** from [GitHub Releases](https://github.com/Pietereq/PhoneCam/releases/latest) and run the graphical Setup Wizard.
2. **Follow the 3-Step First-Run Wizard:**
   - **Step 1 (Network & Firewall):** Ensure your LAN profile is **Private** and the **Windows Firewall** rule is enabled (one click inside the app).
   - **Step 2 (One-Time CA Certificate):** Scan the CA QR code on your iPhone, install the `.mobileconfig` profile, and enable full trust in *Settings → General → About → Certificate Trust Settings → PhoneCam Local Root CA*.
3. **Connect Your Camera:**
   - **Step 3 (Camera):** Scan the Camera QR code on your iPhone and tap **Start Camera**.
   - Select your virtual camera inside **Discord / Zoom / browser** (you can customize its display name under **Win Camera & OBS**).

---

## Architecture

```mermaid
flowchart LR
    subgraph iPhone["iPhone (Safari · iOS)"]
        CAM["iPhone Camera<br/>getUserMedia (audio: false)<br/>Hardware Zoom + 60 FPS"]
        PWEB["phone-web<br/>RTCPeerConnection + Auto-Reconnect"]
        CAM --> PWEB
    end

    subgraph PC["Windows 11 PC (PhoneCam.exe + System Tray)"]
        SRV["phonecam-server (Rust)<br/>Tokio + Axum + Rustls HTTPS :8443<br/>Pure-Rust P-256 CA + SAN"]
        SIG["phonecam-signaling<br/>WebSocket JSON v1<br/>Pairing + SDP / ICE"]
        RWEB["receiver-web + Studio FX<br/>MediaStreamTrackProcessor<br/>Pan X/Y + Presets + Drops"]
        VCAM["phonecam-core/vcam.rs<br/>NV12 Shared Memory 60 FPS"]
        OBS["OBS Browser Source<br/>(optional)"]
    end

    APPS["Discord / Zoom / Teams<br/>Chrome / Edge / Meet"]

    PWEB <-- "WSS (SDP / ICE / control)" --> SIG
    SIG --- SRV
    PWEB == "WebRTC P2P Video (LAN)" ==> RWEB
    PWEB -. "WebRTC P2P (optional)" .-> OBS
    RWEB --> VCAM
    VCAM ==> APPS
```

---

## Security & Privacy

- **Video Only (`audio: false`):** Microphone access is never requested or opened.
- **Local TLS Root CA:** ECDSA P-256 certificates are generated strictly on your machine (`%APPDATA%\PhoneCam\certs`) with proper `SKI/AKI`, `CA:FALSE`, 365-day validity, and automatic SAN renewal on DHCP IP changes.
- **Loopback Control Isolation:** All desktop control, firewall, and configuration APIs listen exclusively on `127.0.0.1`.
- **Single-Use Pairing & SHA-256 Verification:** Single-use 6-character pairing codes (5-minute TTL), 256-bit CSPRNG reconnect tokens (never logged; SDP never logged), and SHA-256 verification of release installers.

---

## Building from Source (Windows 11)

Requirements: **Rust stable** + **MinGW-w64 / WinLibs** (`windres`, `dlltool`) or **MSVC** (`rc.exe`).

```powershell
# 1. Build main PhoneCam.exe (with embedded PE icon)
cargo build --release -p phonecam
New-Item -ItemType Directory -Force -Path .\dist | Out-Null
Copy-Item .\target\release\PhoneCam.exe .\dist\PhoneCam.exe -Force

# 2. Run all workspace unit tests
cargo test --workspace

# 3. Build graphical installer PhoneCam-Setup.exe
cargo build --release -p phonecam-setup
Copy-Item .\target\release\PhoneCam-Setup.exe .\dist\PhoneCam-Setup-1.0.0.exe -Force
```

---

## License

Licensed under the [MIT License](LICENSE).

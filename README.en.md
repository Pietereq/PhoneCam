<div align="center">

<img src="docs/assets/phonecam-icon.png" alt="PhoneCam Logo" width="112" height="112" />

# PhoneCam

**Turn your iPhone into a wireless 4K / 1080p 60 FPS webcam for Windows 11 — no App Store app, no cloud, no subscription, and never hijacks your microphone.**

[Polski](README.md) · **English** · [Changelog](CHANGELOG.md)

[![Release](https://img.shields.io/github/v/release/Pietereq/PhoneCam?style=flat-square&color=30a46c&label=Release)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Pietereq/PhoneCam/ci.yml?style=flat-square&label=Windows%20CI)](https://github.com/Pietereq/PhoneCam/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Windows_11-x64-18191c?style=flat-square&logo=windows11&logoColor=white)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![iPhone](https://img.shields.io/badge/iPhone-Safari_%2B_PWA-18191c?style=flat-square&logo=apple&logoColor=white)](#quick-start)
[![Rust](https://img.shields.io/badge/Backend-Rust_%2B_Tokio_%2B_Axum-18191c?style=flat-square&logo=rust&logoColor=f59e0b)](#architecture)
[![License](https://img.shields.io/badge/License-MIT-26282e?style=flat-square)](LICENSE)

<br />

### [Download Windows Installer (`PhoneCam-Setup-1.1.1.exe`)](https://github.com/Pietereq/PhoneCam/releases/latest)

*Built-in GitHub Releases auto-updater with **SHA-256** verification (`SHA256SUMS.txt`) and GitHub Actions build provenance attestation.*

</div>

---

## Application Preview

### Studio Graphite (default)
<img src="docs/assets/desktop-graphite.png" alt="PhoneCam v1.1.0 — Studio Graphite" width="100%" />

<details>
<summary><strong>More themes (Swiss Daylight, Analog Console) and iPhone Safari / PWA viewfinder</strong></summary>

<br />

#### Swiss Daylight (light studio theme)
<img src="docs/assets/desktop-daylight.png" alt="PhoneCam v1.1.0 — Swiss Daylight" width="100%" />

#### Analog Console (warm amber studio theme)
<img src="docs/assets/desktop-amber.png" alt="PhoneCam — Analog Console" width="100%" />

#### iPhone Safari / PWA Viewfinder (Tally Light, hardware zoom, 3×3 grid, OLED saver)
<p align="center">
  <img src="docs/assets/phone-safari.png" alt="PhoneCam — iPhone Safari / PWA" width="320" />
</p>

</details>

---

## What's New in v1.1.0 ([Full Changelog](CHANGELOG.md))

- **True Minimize-to-Tray Virtual Camera Keep-Alive** — hiding the window (`SW_HIDE`) keeps 0 ms interruption, and closing the window (`X`) or booting `--minimized` runs a silent headless receiver worker so your camera stays live in Discord/Zoom/Teams.
- **Global Windows Hotkeys** — work even inside fullscreen games or calls: `Ctrl+Alt+P` (**Privacy / BRB**), `Ctrl+Alt+F` (**Freeze Frame**), `Ctrl+Alt+S` (**PNG Snapshot**).
- **iPhone PWA Mode + "Remember this iPhone" (1-Tap Reconnect without QR)** — install PhoneCam to your iOS Home Screen as a fullscreen web app and reconnect with a single tap (only a SHA-256 digest is stored on your PC; revocable anytime).
- **Live Tally Light + Auto-OLED 15s + Enhanced Screen Wake Lock** — live border on iPhone (`LIVE` red, `BRB` amber, `FROZEN` blue, `READY` green) + subtle OLED dot so your phone never auto-locks mid-call.
- **Pro Video Controls: 4K (2160p), 4–20 Mbps Bitrate, Codec Selector (`H.264 HW / VP8 / VP9`), Vertical 9:16 Mode** (TikTok / Shorts / Reels), plus **FPS Sparkline + RTT (ms) + Codec Telemetry**.
- **Studio FX Pro:** custom BRB image upload (PNG/JPG/WebP), preview-only **Rule of Thirds 3×3 Grid**, **Exposure (Gamma)**, **Sharpen**, **Vignette**, and **100% Local Portrait Background Blur**.
- **Apple USB Cable Detection (`Apple Mobile Device Ethernet`)** — 1-click *"Switch to USB Cable"* banner for ultra-low-latency wired streaming without an iOS app.
- **Live CA Onboarding Detector** inside the 3-step Setup Wizard confirming `.mobileconfig` download and first verified HTTPS handshake in real time.

---

## Quick Start

1. **Install on Windows 11:** Download **`PhoneCam-Setup-1.1.0.exe`** from [GitHub Releases](https://github.com/Pietereq/PhoneCam/releases/latest) and run the graphical Setup Wizard.
2. **Follow the 3-Step Wizard:**
   - **Step 1:** Enable **Private** network profile and **Windows Firewall** rule (one click).
   - **Step 2:** Scan the CA QR code on your iPhone, install `.mobileconfig`, and enable full trust under *Settings → General → About → Certificate Trust Settings → PhoneCam Local Root CA* (live badges confirm both steps).
3. **Connect & Pin as PWA:**
   - **Step 3:** Scan the Camera QR code (leave *"Remember this iPhone"* checked), add to Home Screen (*Share → Add to Home Screen*), and tap **Start Camera**. Next time, reconnect with 1 tap — no QR needed!

---

## Building from Source (Windows 11)

```powershell
cargo build --release -p phonecam
New-Item -ItemType Directory -Force -Path .\dist | Out-Null
Copy-Item .\target\release\PhoneCam.exe .\dist\PhoneCam.exe -Force
cargo test --workspace
cargo build --release -p phonecam-setup
Copy-Item .\target\release\PhoneCam-Setup.exe .\dist\PhoneCam-Setup-1.1.0.exe -Force
```

---

## License

Licensed under the [MIT License](LICENSE).

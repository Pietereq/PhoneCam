<div align="center">

<img src="docs/assets/phonecam-icon.png" alt="PhoneCam Logo" width="112" height="112" />

# PhoneCam

**Zamień swojego iPhone'a w bezprzewodową kamerę internetową 1080p / 60 FPS dla Windows 11 — bez aplikacji z App Store, bez chmury i bez kabla.**

**Polski** · [English](README.en.md)

[![Release](https://img.shields.io/github/v/release/Pietereq/PhoneCam?style=flat-square&color=30a46c&label=Wydanie)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Pietereq/PhoneCam/ci.yml?style=flat-square&label=Windows%20CI)](https://github.com/Pietereq/PhoneCam/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Windows_11-x64-18191c?style=flat-square&logo=windows11&logoColor=white)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![iPhone](https://img.shields.io/badge/iPhone-Safari_WebRTC-18191c?style=flat-square&logo=apple&logoColor=white)](#jak-zacz%C4%85%C4%87)
[![Rust](https://img.shields.io/badge/Backend-Rust_%2B_Tokio_%2B_Axum-18191c?style=flat-square&logo=rust&logoColor=f59e0b)](#architektura)
[![License](https://img.shields.io/badge/Licencja-MIT-26282e?style=flat-square)](LICENSE)

<br />

### [Pobierz instalator Windows (`PhoneCam-Setup-1.0.0.exe`)](https://github.com/Pietereq/PhoneCam/releases/latest)

*Automatyczne sprawdzanie aktualizacji z GitHub Releases z weryfikacją sumy kontrolnej **SHA-256** wbudowane w aplikację.*

</div>

---

## Podgląd aplikacji

### Studio Graphite (domyślny)
<img src="docs/assets/desktop-graphite.png" alt="PhoneCam v1.0.0 — Studio Graphite" width="100%" />

<details>
<summary><strong>Zobacz więcej motywów (Swiss Daylight, Analog Console) i interfejs iPhone Safari</strong></summary>

<br />

#### Swiss Daylight (jasny motyw studyjny)
<img src="docs/assets/desktop-daylight.png" alt="PhoneCam v1.0.0 — Swiss Daylight" width="100%" />

#### Analog Console (ciepły bursztynowy motyw studyjny)
<img src="docs/assets/desktop-amber.png" alt="PhoneCam — Analog Console" width="100%" />

#### Widok w Safari na iPhonie (sprzętowy zoom, pełny ekran, wygaszacz OLED)
<p align="center">
  <img src="docs/assets/phone-safari.png" alt="PhoneCam — Safari na iPhonie" width="320" />
</p>

</details>

---

## Co nowego w v1.0.0

- **Natywny zasobnik systemowy Windows (System Tray) i autostart** — ikona obok zegara z szybkim menu (*Otwórz PhoneCam*, *Prywatność / BRB*, *Nowy kod QR*, *Zakończ*), minimalizacja do zasobnika po zamknięciu okna oraz opcja automatycznego uruchamiania z Windows (`--minimized`).
- **Auto-reconnect w Safari na iPhonie** — przy chwilowym zaniku Wi-Fi lub przełączeniu aplikacji na iPhonie Safari utrzymuje kamerę i automatycznie wznawia połączenie z backoffem wykładniczym bez ponownego skanowania QR.
- **3-krokowy Kreator pierwszego uruchomienia** — prowadzi krok po kroku przez profil sieci/Firewall, instalację certyfikatu CA i parowanie iPhone'a.
- **Studio FX: Pan X / Pan Y + Własne presety** — precyzyjne przesuwanie kadru oraz zapisywanie i przywracanie własnych ustawień kolorystycznych w `config.json`.
- **Telemetria zgubionych klatek (`drops`)** — podgląd realnej stabilności strumienia WebRTC obok FPS i bitrate.
- **Bezpieczny auto-updater z SHA-256 + GitHub Actions CI/CD** — pobrany instalator jest weryfikowany względem pliku `SHA256SUMS.txt` przed uruchomieniem.
- **Graficzny kreator instalatora Win32 (`PhoneCam-Setup-1.0.0.exe`)** — wybór skrótów (Pulpit, Menu Start), autostartu z Windows oraz automatyczna obsługa lokalnego folderu `vcam\`.
- **Dwujęzyczny interfejs (`PL | EN`)** — natychmiastowe przełączanie języka w górnym pasku aplikacji.

---

## Kluczowe możliwości

| Funkcja | Szczegóły |
|---|---|
| **Zero aplikacji na iOS** | Działa bezpośrednio w **Safari na iPhonie** po zeskanowaniu kodu QR z ekranu PC. |
| **100% lokalna sieć LAN (WebRTC)** | Wideo płynie bezpośrednio P2P między iPhone'em a komputerem bez chmury i bez zewnętrznych serwerów STUN/TURN. |
| **Wirtualna kamera Windows (bez OBS)** | Wykrywana bezpośrednio jako osobna kamera w **Discordzie, Zoomie, Teams, Chrome, Edge i Meet** (z opcją zmiany nazwy w rejestrze oraz wsparciem dla lokalnego folderu `vcam\`). Dostępny jest też dedykowany **OBS Browser Source**. |
| **1080p / 720p oraz 30 / 60 / Odblokowane FPS** | Ręczny wybór rozdzielczości i płynności z odczytem rzeczywistych parametrów `track.getSettings()`, `applyConstraints()`, `replaceTrack()` oraz licznikiem zgubionych klatek. |
| **Zero freezowania w tle** | Potok `MediaStreamTrackProcessor` + flagi anty-throttling gwarantują pełne 60 FPS nawet po zminimalizowaniu okna lub podczas gry. |
| **Sprzętowy zoom i pełny ekran na iPhonie** | Odczytuje realny zakres aktywnego obiektywu (`getCapabilities().zoom`), obsługuje przyciski obiektywów (`0.5×`, `1×`, `2×`, `3×`, `5×`), gest **pinch-to-zoom**, pełnoekranowy wizjer, latarkę LED, **wygaszacz OLED** i automatyczny reconnect. |
| **Studio FX + Własne presety** | Odbicie lustrzane, obrót (`0°/90°/180°/270°`), kadrowanie `Wypełnij 16:9` / `Dopasuj`, przesunięcie kadru **Pan X / Pan Y**, presety wbudowane i **własne zapisane presety**, zasłona **Prywatność / BRB**, **Zamroź klatkę** i **Zdjęcie PNG**. |
| **5 motywów + PL/EN + System Tray** | `Studio Graphite`, `OLED Obsidian`, `Swiss Daylight`, `Arctic Slate`, `Analog Console`, przełącznik języka `PL | EN` oraz natywny zasobnik Windows. |
| **Wbudowany menedżer sieci i Firewall** | Przełączanie profilu sieci Windows (`Public` ↔ `Private`), reguła Windows Firewall (`LocalSubnet`) oraz automatyczne odnawianie certyfikatu TLS przy zmianie IP DHCP. |
| **Aktualizacje z weryfikacją SHA-256** | Aplikacja sprawdza GitHub Releases w tle, pobiera instalator i przed jego uruchomieniem sprawdza skrót kryptograficzny z `SHA256SUMS.txt`. |

---

## Jak zacząć (3 proste kroki)

1. **Zainstaluj aplikację na Windows 11:**
   Pobierz **`PhoneCam-Setup-1.0.0.exe`** ze strony [GitHub Releases](https://github.com/Pietereq/PhoneCam/releases/latest) i uruchom graficzny kreator instalacji (wybór skrótu z ikoną na Pulpicie, Menu Start, opcjonalny autostart z Windows).
2. **Przejdź przez 3-krokowy Kreator w aplikacji:**
   - **Krok 1 (Sieć i Firewall):** Upewnij się, że sieć lokalna ma profil **Prywatna** i reguła **Windows Firewall** jest włączona (1 kliknięcie w aplikacji).
   - **Krok 2 (Jednorazowy certyfikat CA):** Zeskanuj kod QR certyfikatu na iPhonie, zainstaluj profil `.mobileconfig` i włącz pełne zaufanie w *Ustawienia → Ogólne → To urządzenie → Zaufanie certyfikatom → PhoneCam Local Root CA*.
3. **Połącz kamerę:**
   - **Krok 3 (Kamera):** Zeskanuj kod QR kamery na iPhonie i kliknij **Uruchom kamerę**.
   - Wybierz kamerę w **Discordzie / Zoomie / przeglądarce** (w zakładce **Kamera Win i OBS** możesz zmienić jej nazwę np. na `PhoneCam`).

---

## Architektura

```mermaid
flowchart LR
    subgraph iPhone["iPhone (Safari · iOS)"]
        CAM["Aparat iPhone<br/>getUserMedia (audio: false)<br/>Sprzętowy Zoom + 60 FPS"]
        PWEB["phone-web<br/>RTCPeerConnection + Auto-Reconnect"]
        CAM --> PWEB
    end

    subgraph PC["Komputer Windows 11 (PhoneCam.exe + System Tray)"]
        SRV["phonecam-server (Rust)<br/>Tokio + Axum + Rustls HTTPS :8443<br/>Czysty Rust P-256 CA + SAN"]
        SIG["phonecam-signaling<br/>WebSocket JSON v1<br/>Parowanie + SDP / ICE"]
        RWEB["receiver-web + Studio FX<br/>MediaStreamTrackProcessor<br/>Pan X/Y + Presety + Drops"]
        VCAM["phonecam-core/vcam.rs<br/>NV12 Shared Memory 60 FPS"]
        OBS["OBS Browser Source<br/>(opcjonalnie)"]
    end

    APPS["Discord / Zoom / Teams<br/>Chrome / Edge / Meet"]

    PWEB <-- "WSS (SDP / ICE / kontrola)" --> SIG
    SIG --- SRV
    PWEB == "WebRTC wideo P2P (LAN)" ==> RWEB
    PWEB -. "WebRTC P2P (opcja)" .-> OBS
    RWEB --> VCAM
    VCAM ==> APPS
```

### Struktura workspace'u

```text
PhoneCam/
├── .github/workflows/              # CI (testy Windows) + Release (automatyczne binarki i SHA256SUMS.txt)
├── assets/PhoneCam.ico             # Wielorozdzielczościowa ikona Windows (16–256 px)
├── crates/
│   ├── phonecam-core/              # Konfiguracja, Firewall/Sieć, Autostart, Wirtualna kamera NV12, Updater SHA-256
│   ├── phonecam-security/          # Czysty Rust Root CA (P-256), .mobileconfig, auto-odnowienie SAN, tokeny CSPRNG
│   ├── phonecam-signaling/         # Wersjonowany protokół WebSocket JSON v1, 1 aktywna sesja, reconnect tokenem
│   └── phonecam-server/            # Tokio + Axum + Rustls HTTPS (:8443) + izolowany panel loopback (:8080)
├── apps/
│   ├── launcher/                   # PhoneCam.exe (System Tray Win32 + ikona PE + flagi anty-throttling)
│   ├── installer/                  # PhoneCam-Setup.exe (graficzny kreator Win32 + skróty + deinstalator)
│   ├── desktop/                    # Studio GUI (5 motywów, PL/EN, Kreator, Studio FX) + szkielet Tauri 2
│   ├── phone-web/                  # Aplikacja Safari na iPhone (pełny ekran, zoom, OLED, auto-reconnect)
│   └── receiver-web/               # Odbiornik WebRTC + Studio FX (Pan X/Y) + telemetria drops + tryb OBS
└── docs/                           # Dokumentacja architektury, protokołu i integracji OBS
```

---

## Bezpieczeństwo i prywatność

- **Brak mikrofonu:** `getUserMedia` zawsze wywołuje `audio: false` — mikrofon nie jest nigdy żądany ani otwierany.
- **Lokalny TLS bez kompromisów:** Certyfikaty ECDSA P-256 generowane są lokalnie na Twoim komputerze (`%APPDATA%\PhoneCam\certs`) z poprawnym `SKI/AKI`, `CA:FALSE`, ważnością 365 dni i automatycznym odnawianiem SAN przy zmianie IP DHCP.
- **Izolacja panelu sterowania:** API sterowania aplikacją, zaporą i ustawieniami nasłuchuje wyłącznie na `127.0.0.1` — urządzenia z sieci LAN nie mają do niego dostępu.
- **Kody, tokeny i sumy kontrolne:** Jednorazowy 6-znakowy kod parowania (TTL 5 min), 256-bitowe tokeny CSPRNG (nigdy nie logowane; SDP nie jest logowane) oraz weryfikacja SHA-256 aktualizacji z GitHub Releases.

---

## Budowanie ze źródeł (Windows 11)

Wymagania: **Rust stable** + **MinGW-w64 / WinLibs** (`windres`, `dlltool`) lub **MSVC** (`rc.exe`).

```powershell
# 1. Budowanie aplikacji głównej PhoneCam.exe (z wbudowaną ikoną)
cargo build --release -p phonecam
New-Item -ItemType Directory -Force -Path .\dist | Out-Null
Copy-Item .\target\release\PhoneCam.exe .\dist\PhoneCam.exe -Force

# 2. Testy jednostkowe całego workspace'u
cargo test --workspace

# 3. Budowanie graficznego instalatora PhoneCam-Setup.exe
cargo build --release -p phonecam-setup
Copy-Item .\target\release\PhoneCam-Setup.exe .\dist\PhoneCam-Setup-1.0.0.exe -Force
```

---

## Licencja

Projekt udostępniony na licencji [MIT](LICENSE).

<div align="center">

<img src="docs/assets/phonecam-icon.png" alt="PhoneCam Logo" width="112" height="112" />

# PhoneCam

**Zamień swojego iPhone'a w bezprzewodową kamerę internetową 1080p / 60 FPS dla Windows 11 — bez aplikacji z App Store, bez chmury i bez kabla.**

[![Release](https://img.shields.io/github/v/release/Pietereq/PhoneCam?style=flat-square&color=30a46c&label=Wydanie)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![Platform](https://img.shields.io/badge/Windows_11-x64-18191c?style=flat-square&logo=windows11&logoColor=white)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![iPhone](https://img.shields.io/badge/iPhone-Safari_WebRTC-18191c?style=flat-square&logo=apple&logoColor=white)](#jak-zacz%C4%85%C4%87)
[![Rust](https://img.shields.io/badge/Backend-Rust_%2B_Tokio_%2B_Axum-18191c?style=flat-square&logo=rust&logoColor=f59e0b)](#architektura)
[![License](https://img.shields.io/badge/Licencja-MIT-26282e?style=flat-square)](LICENSE)

<br />

### [Pobierz instalator Windows (`PhoneCam-Setup.exe`)](https://github.com/Pietereq/PhoneCam/releases/latest)

*Automatyczne sprawdzanie aktualizacji z GitHub Releases wbudowane w aplikację.*

</div>

---

## Podgląd aplikacji

### Studio Graphite (domyślny)
<img src="docs/assets/desktop-graphite.png" alt="PhoneCam — Studio Graphite" width="100%" />

<details>
<summary><strong>Zobacz więcej motywów (Swiss Daylight, Analog Console) i interfejs iPhone Safari</strong></summary>

<br />

#### Swiss Daylight (jasny motyw studyjny)
<img src="docs/assets/desktop-daylight.png" alt="PhoneCam — Swiss Daylight" width="100%" />

#### Analog Console (ciepły bursztynowy motyw studyjny)
<img src="docs/assets/desktop-amber.png" alt="PhoneCam — Analog Console" width="100%" />

#### Widok w Safari na iPhonie (sprzętowy zoom, pełny ekran, wygaszacz OLED)
<p align="center">
  <img src="docs/assets/phone-safari.png" alt="PhoneCam — Safari na iPhonie" width="320" />
</p>

</details>

---

## Kluczowe możliwości

| Funkcja | Szczegóły |
|---|---|
| **Zero aplikacji na iOS** | Działa bezpośrednio w **Safari na iPhonie** po zeskanowaniu kodu QR z ekranu PC. |
| **100% lokalna sieć LAN (WebRTC)** | Wideo płynie bezpośrednio P2P między iPhone'em a komputerem bez chmury i bez zewnętrznych serwerów STUN/TURN. |
| **Wirtualna kamera Windows (bez OBS)** | Wykrywana bezpośrednio jako osobna kamera w **Discordzie, Zoomie, Teams, Chrome, Edge i Meet** (z opcją zmiany nazwy w rejestrze jednym kliknięciem). Dostępny jest też dedykowany **OBS Browser Source**. |
| **1080p / 720p oraz 30 / 60 / Odblokowane FPS** | Ręczny wybór rozdzielczości i płynności z odczytem rzeczywistych parametrów `track.getSettings()`, `applyConstraints()` oraz bezprzerwową podmianą ścieżki `replaceTrack()`. |
| **Zero freezowania w tle** | Potok `MediaStreamTrackProcessor` + flagi anty-throttling gwarantują pełne 60 FPS nawet po zminimalizowaniu okna lub podczas gry. |
| **Sprzętowy zoom i pełny ekran na iPhonie** | Odczytuje realny zakres aktywnego obiektywu (`getCapabilities().zoom`), obsługuje przyciski obiektywów (`0.5×`, `1×`, `2×`, `3×`, `5×`), gest **pinch-to-zoom**, pełnoekranowy wizjer, latarkę LED i **wygaszacz OLED**. |
| **Studio FX na żywo** | Odbicie lustrzane, obrót (`0°/90°/180°/270°`), kadrowanie `Wypełnij 16:9` / `Dopasuj`, presety kolorów (`Naturalny`, `Studio Crisp`, `Cinematic`, `Noir B&W`, `Night Boost`), suwaki obrazu, zasłona **Prywatność / BRB**, **Zamroź klatkę** i **Zdjęcie PNG**. |
| **5 motywów interfejsu PC** | `Studio Graphite`, `OLED Obsidian`, `Swiss Daylight`, `Arctic Slate`, `Analog Console`. |
| **Wbudowany menedżer sieci i Firewall** | Przełączanie profilu sieci Windows (`Public` ↔ `Private`), reguła Windows Firewall (`LocalSubnet`) oraz automatyczne odnawianie certyfikatu TLS przy zmianie IP DHCP. |
| **Automatyczne aktualizacje z GitHub** | Aplikacja sprawdza GitHub Releases w tle i powiadamia jednym kliknięciem, gdy dostępna jest nowa wersja do pobrania i instalacji. |

---

## Jak zacząć (3 proste kroki)

1. **Zainstaluj aplikację na Windows 11:**
   Pobierz **`PhoneCam-Setup-0.3.0.exe`** ze strony [GitHub Releases](https://github.com/Pietereq/PhoneCam/releases/latest) i uruchom instalator (dodaje skrót z ikoną na Pulpicie, w Menu Start oraz wpis w Aplikacjach Windows).
2. **Skonfiguruj sieć i jednorazowy certyfikat CA:**
   - W zakładce **Sieć i Firewall** upewnij się, że sieć lokalna ma profil **Prywatna** i reguła **Windows Firewall** jest włączona (możesz to zrobić 1 kliknięciem w aplikacji).
   - Na zakładce **Podgląd** przełącz kod QR na **Certyfikat CA**, zeskanuj na iPhonie, zainstaluj profil `.mobileconfig` i włącz pełne zaufanie w *Ustawienia → Ogólne → To urządzenie → Zaufanie certyfikatom → PhoneCam Local Root CA*.
3. **Połącz kamerę:**
   - Przełącz QR na **Kamera**, zeskanuj na iPhonie i kliknij **Uruchom kamerę**.
   - Wybierz kamerę w **Discordzie / Zoomie / przeglądarce** (w zakładce **Kamera Win i OBS** możesz zmienić jej nazwę np. na `PhoneCam`).

---

## Architektura

```mermaid
flowchart LR
    subgraph iPhone["iPhone (Safari · iOS)"]
        CAM["Aparat iPhone<br/>getUserMedia (audio: false)<br/>Sprzętowy Zoom + 60 FPS"]
        PWEB["phone-web<br/>RTCPeerConnection (LAN)"]
        CAM --> PWEB
    end

    subgraph PC["Komputer Windows 11 (PhoneCam.exe)"]
        SRV["phonecam-server (Rust)<br/>Tokio + Axum + Rustls HTTPS :8443<br/>Czysty Rust P-256 CA + SAN"]
        SIG["phonecam-signaling<br/>WebSocket JSON v1<br/>Parowanie + SDP / ICE"]
        RWEB["receiver-web + Studio FX<br/>MediaStreamTrackProcessor<br/>(zero freezowania w tle)"]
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
├── assets/PhoneCam.ico             # Wielorozdzielczościowa ikona Windows (16–256 px)
├── crates/
│   ├── phonecam-core/              # Konfiguracja, Windows Firewall/Sieć, Wirtualna kamera NV12, Updater GitHub
│   ├── phonecam-security/          # Czysty Rust Root CA (P-256), .mobileconfig, auto-odnowienie SAN, tokeny CSPRNG
│   ├── phonecam-signaling/         # Wersjonowany protokół WebSocket JSON v1, 1 aktywna sesja, reconnect tokenem
│   └── phonecam-server/            # Tokio + Axum + Rustls HTTPS (:8443) + izolowany panel loopback (:8080)
├── apps/
│   ├── launcher/                   # PhoneCam.exe (wbudowane zasoby + ikona PE + flagi anty-throttling)
│   ├── installer/                  # PhoneCam-Setup.exe (samodzielny instalator + skróty + deinstalator)
│   ├── desktop/                    # Interfejs Studio GUI (5 motywów) + szkielet Tauri 2
│   ├── phone-web/                  # Aplikacja Safari na iPhone (pełny ekran, sprzętowy zoom, OLED)
│   └── receiver-web/               # Odbiornik WebRTC + potok Studio FX + tryb OBS Browser Source
└── docs/                           # Dokumentacja architektury, protokołu i integracji OBS
```

---

## Bezpieczeństwo i prywatność

- **Brak mikrofonu:** `getUserMedia` zawsze wywołuje `audio: false` — mikrofon nie jest nigdy żądany ani otwierany.
- **Lokalny TLS bez kompromisów:** Certyfikaty ECDSA P-256 generowane są lokalnie na Twoim komputerze (`%APPDATA%\PhoneCam\certs`) z poprawnym `SKI/AKI`, `CA:FALSE`, ważnością 365 dni i automatycznym odnawianiem SAN przy zmianie IP DHCP.
- **Izolacja panelu sterowania:** API sterowania aplikacją, zaporą i ustawieniami nasłuchuje wyłącznie na `127.0.0.1` — urządzenia z sieci LAN nie mają do niego dostępu.
- **Kody i tokeny:** Jednorazowy 6-znakowy kod parowania (TTL 5 min) + 256-bitowe tokeny CSPRNG (nigdy nie logowane; SDP nie jest logowane).

---

## Budowanie ze źródeł (Windows 11)

Wymagania: **Rust stable** + **MinGW-w64 / WinLibs** (`windres`, `dlltool`) lub **MSVC**.

```powershell
# 1. Testy jednostkowe całego workspace'u
cargo test --workspace

# 2. Budowanie aplikacji głównej PhoneCam.exe (z wbudowaną ikoną)
cargo build --release -p phonecam
New-Item -ItemType Directory -Force -Path .\dist | Out-Null
Copy-Item .\target\release\PhoneCam.exe .\dist\PhoneCam.exe -Force

# 3. Budowanie instalatora PhoneCam-Setup.exe
cargo build --release -p phonecam-setup
Copy-Item .\target\release\PhoneCam-Setup.exe .\dist\PhoneCam-Setup-0.3.0.exe -Force
```

---

## Licencja

Projekt udostępniony na licencji [MIT](LICENSE).

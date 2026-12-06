<div align="center">

<img src="docs/assets/phonecam-icon.png" alt="PhoneCam Logo" width="112" height="112" />

# PhoneCam

**Zamień swojego iPhone'a w bezprzewodową kamerę internetową 4K / 1080p 60 FPS dla Windows 11 — bez aplikacji z App Store, bez chmury, bez subskrypcji i bez przejmowania mikrofonu.**

**Polski** · [English](README.en.md) · [Changelog](CHANGELOG.md)

[![Release](https://img.shields.io/github/v/release/Pietereq/PhoneCam?style=flat-square&color=30a46c&label=Wydanie)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/Pietereq/PhoneCam/ci.yml?style=flat-square&label=Windows%20CI)](https://github.com/Pietereq/PhoneCam/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Windows_11-x64-18191c?style=flat-square&logo=windows11&logoColor=white)](https://github.com/Pietereq/PhoneCam/releases/latest)
[![iPhone](https://img.shields.io/badge/iPhone-Safari_%2B_PWA-18191c?style=flat-square&logo=apple&logoColor=white)](#jak-zacz%C4%85%C4%87)
[![Rust](https://img.shields.io/badge/Backend-Rust_%2B_Tokio_%2B_Axum-18191c?style=flat-square&logo=rust&logoColor=f59e0b)](#architektura)
[![License](https://img.shields.io/badge/Licencja-MIT-26282e?style=flat-square)](LICENSE)

<br />

### [Pobierz instalator Windows (`PhoneCam-Setup-1.1.1.exe`)](https://github.com/Pietereq/PhoneCam/releases/latest)

*Wbudowany auto-updater z weryfikacją sumy kontrolnej **SHA-256** (`SHA256SUMS.txt`) i atestacją pochodzenia GitHub Actions.*

</div>

---

## Podgląd aplikacji

### Studio Graphite (domyślny)
<img src="docs/assets/desktop-graphite.png" alt="PhoneCam v1.1.0 — Studio Graphite" width="100%" />

<details>
<summary><strong>Zobacz więcej motywów (Swiss Daylight, Analog Console) i interfejs iPhone Safari / PWA</strong></summary>

<br />

#### Swiss Daylight (jasny motyw studyjny)
<img src="docs/assets/desktop-daylight.png" alt="PhoneCam v1.1.0 — Swiss Daylight" width="100%" />

#### Analog Console (ciepły bursztynowy motyw studyjny)
<img src="docs/assets/desktop-amber.png" alt="PhoneCam — Analog Console" width="100%" />

#### Widok w Safari / PWA na iPhonie (Tally Light, sprzętowy zoom, siatka 3×3, wygaszacz OLED)
<p align="center">
  <img src="docs/assets/phone-safari.png" alt="PhoneCam — Safari / PWA na iPhonie" width="320" />
</p>

</details>

---

## Co nowego w v1.1.0 ([pełny Changelog](CHANGELOG.md))

- **Minimalizacja do zasobnika bez przerywania kamery wirtualnej** — zamknięcie okna `X` lub start z Windows (`--minimized`) uruchamia cichy worker odbiornika w tle, a funkcja *Ukryj / Pokaż* w zasobniku przełącza okno z zerową utratą klatek.
- **Globalne skróty klawiszowe Windows** — działają nawet w pełnoekranowych grach i na spotkaniach: `Ctrl+Alt+P` (**Prywatność / BRB**), `Ctrl+Alt+F` (**Zamroź klatkę**), `Ctrl+Alt+S` (**Zdjęcie PNG**).
- **Tryb PWA na iPhonie + „Zapamiętaj ten iPhone” (1-klik bez QR)** — dodaj PhoneCam do ekranu początkowego iOS jako pełnoekranową aplikację i łącz się kolejnego dnia jednym dotknięciem (na PC zapisywany jest wyłącznie skrót SHA-256 tokenu, który można odwołać w dowolnym momencie).
- **Tally Light + Auto-OLED 15 s + Screen Wake Lock** — ramka statusu wokół wizjera iPhone'a (czerwona = **NA ŻYWO**, bursztynowa = **BRB**, niebieska = **ZAMROŻONO**) + automatyczne wygaszanie ekranu OLED bez blokowania telefonu.
- **Wideo Pro: 4K (2160p), Bitrate 4–20 Mbps, wybór kodeka (`H.264 HW / VP8 / VP9`), format pionowy 9:16** (TikTok / Shorts / Reels) oraz **sparkline stabilności FPS + RTT (ms) + kodek**.
- **Studio FX Pro:** własny obrazek planszy BRB (PNG/JPG/WebP), siatka trójpodziału **3×3** (wyłącznie na podglądzie — nigdy w kamerze wirtualnej/OBS), suwaki **Ekspozycja (Gamma)**, **Ostrość**, **Winieta** i **Lokalny Blur tła** (100% lokalnie).
- **Wykrywanie kabla USB Apple (`Apple Mobile Device Ethernet`)** — baner 1-klik *„Przełącz na kabel USB”* dla ultra-niskiego opóźnienia.
- **Live-detektor certyfikatu CA w Kreatorze** — na bieżąco potwierdza pobranie profilu `.mobileconfig` i pierwszy udany handshake HTTPS z iPhone'a.

---

## Kluczowe możliwości

| Funkcja | Szczegóły |
|---|---|
| **Zero aplikacji z App Store (Safari + PWA)** | Działa w **Safari** i jako pełnoekranowa ikona **PWA** na ekranie głównym iPhone'a z opcją 1-klik bez codziennego skanowania QR. |
| **100% lokalny LAN / kabel USB Apple** | Wideo P2P po Wi-Fi/Ethernet lub przez kabel USB (Apple Mobile Device Ethernet) bez chmury i bez zewnętrznych serwerów STUN/TURN. |
| **Wirtualna kamera Windows + OBS** | Wykrywana jako osobna kamera w **Discordzie, Zoomie, Teams, Chrome, Edge i Meet** (działa dalej po zamknięciu okna do zasobnika!). Dostępny też dedykowany **OBS Browser Source**. |
| **4K / 1080p / 720p · 30 / 60 / Max FPS · do 20 Mbps** | Ręczny wybór jakości, FPS, bitrate i preferowanego kodeka (`H.264 HW`), format `16:9` lub pionowy `9:16`, telemetria RTT/drops + wykres sparkline. |
| **Studio FX na żywo + Globalne skróty** | Lustro, obrót, `Pan X/Y`, jasność, kontrast, nasycenie, temperatura, ekspozycja, ostrość, winieta, lokalny blur tła, siatka 3×3 (tylko podgląd), własne presety, własny obrazek BRB, `Ctrl+Alt+P/F/S`. |
| **5 motywów + PL/EN + System Tray** | `Studio Graphite`, `OLED Obsidian`, `Swiss Daylight`, `Arctic Slate`, `Analog Console`, przełącznik `PL | EN` oraz zasobnik Windows z autostartem. |
| **Menedżer sieci, Firewall i lokalny TLS** | Przełącznik `Public` ↔ `Private`, reguła Windows Firewall (`LocalSubnet`), 3-krokowy Kreator z live-detektorem CA oraz auto-odnawianie SAN przy zmianie IP DHCP. |

---

## Jak zacząć (3 proste kroki)

1. **Zainstaluj na Windows 11:** Pobierz **`PhoneCam-Setup-1.1.0.exe`** z [GitHub Releases](https://github.com/Pietereq/PhoneCam/releases/latest) i uruchom graficzny kreator instalacji.
   > *Uwaga dot. Windows SmartScreen:* Ponieważ projekt jest darmowy i open-source (bez komercyjnego certyfikatu EV), przy pierwszym uruchomieniu Windows może wyświetlić monit SmartScreen — kliknij *Więcej informacji → Uruchom mimo to* lub zweryfikuj plik względem `SHA256SUMS.txt`.
2. **Przejdź przez 3-krokowy Kreator w aplikacji:**
   - **Krok 1:** Włącz profil sieci **Prywatna** i regułę **Windows Firewall** (1 kliknięcie UAC).
   - **Krok 2:** Zeskanuj QR certyfikatu CA na iPhonie, zainstaluj profil `.mobileconfig` i włącz pełne zaufanie w *Ustawienia → Ogólne → To urządzenie → Zaufanie certyfikatom → PhoneCam Local Root CA* (Kreator na żywo potwierdzi oba etapy!).
3. **Połącz i dodaj jako ikonę PWA:**
   - **Krok 3:** Zeskanuj kod QR kamery (zaznacz *„Zapamiętaj ten iPhone”*), dodaj stronę do ekranu początkowego Safari (*Udostępnij → Do ekranu początkowego*) i kliknij **Uruchom kamerę**. Następnym razem łączysz się 1 kliknięciem bez QR!

---

## Architektura

```mermaid
flowchart LR
    subgraph iPhone["iPhone (Safari / PWA · iOS)"]
        CAM["Aparat iPhone<br/>getUserMedia (audio: false)<br/>4K/1080p · 60 FPS · Zoom HW"]
        PWEB["phone-web (PWA)<br/>Wake Lock · Tally · Auto-Reconnect"]
        CAM --> PWEB
    end

    subgraph PC["Komputer Windows 11 (PhoneCam.exe + Tray + Hotkeys)"]
        SRV["phonecam-server (Rust)<br/>Tokio + Axum + Rustls HTTPS :8443<br/>Czysty Rust P-256 CA + SAN"]
        SIG["phonecam-signaling<br/>WebSocket JSON v1<br/>Parowanie + Zaufane urządzenia SHA-256"]
        RWEB["receiver-web + Studio FX<br/>Keep-Alive w tle · 16:9 / 9:16<br/>BRB PNG · Blur · Sparkline"]
        VCAM["phonecam-core/vcam.rs<br/>NV12 Shared Memory 60 FPS"]
        OBS["OBS Browser Source<br/>(opcjonalnie)"]
    end

    APPS["Discord / Zoom / Teams<br/>Chrome / Edge / Meet"]

    PWEB <-- "WSS (LAN lub kabel USB Apple)" --> SIG
    SIG --- SRV
    PWEB == "WebRTC wideo P2P (do 20 Mbps)" ==> RWEB
    PWEB -. "WebRTC P2P (opcja)" .-> OBS
    RWEB --> VCAM
    VCAM ==> APPS
```

---

## Bezpieczeństwo i prywatność

- **Brak mikrofonu (`audio: false`):** PhoneCam nigdy nie prosi o dostęp do mikrofonu i nie nadpisuje domyślnego urządzenia audio w Windows.
- **Lokalny TLS ECDSA P-256:** Klucze i certyfikaty generowane są wyłącznie lokalnie (`%APPDATA%\PhoneCam\certs`).
- **Zaufane urządzenia bez plaintextu:** Tokeny PWA zapisywane są na PC wyłącznie jako skrót **SHA-256** i można je odwołać w dowolnej chwili.
- **Weryfikacja SHA-256 aktualizacji:** Każdy instalator pobierany przez auto-updater jest sprawdzany względem `SHA256SUMS.txt`.

---

## Budowanie ze źródeł (Windows 11)

```powershell
# 1. Budowanie aplikacji głównej PhoneCam.exe (z osadzoną ikoną PE)
cargo build --release -p phonecam
New-Item -ItemType Directory -Force -Path .\dist | Out-Null
Copy-Item .\target\release\PhoneCam.exe .\dist\PhoneCam.exe -Force

# 2. Testy jednostkowe całego workspace'u
cargo test --workspace

# 3. Budowanie graficznego instalatora PhoneCam-Setup.exe
cargo build --release -p phonecam-setup
Copy-Item .\target\release\PhoneCam-Setup.exe .\dist\PhoneCam-Setup-1.1.0.exe -Force
```

---

## Licencja

Projekt udostępniony na licencji [MIT](LICENSE).

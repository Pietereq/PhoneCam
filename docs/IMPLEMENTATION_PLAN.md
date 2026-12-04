# Plan implementacji i checklista postępu — PhoneCam v1.0.0

Źródło prawdy: specyfikacja **PhoneCam v1.1** + rozszerzenia wydania **v1.0.0**.
Urządzenia referencyjne: **Windows 11 Pro (`DESKTOP-3QETMFV`) ↔ iPhone 16 Pro (iOS 27.2.1, Safari)**.

## Etap 0 — Przygotowanie środowiska i decyzji
- [x] Audyt środowiska Windows 11, naprawa `ExecutionPolicy`, instalacja WinLibs (MinGW-w64) pod kompilację Rust
- [x] Repozytorium GitHub (`https://github.com/Pietereq/PhoneCam`), `README.md` (PL) + `README.en.md` (EN), `ADR-001-architecture.md`, `PROTOCOL.md`, `OBS_SETUP.md`
- [x] Potwierdzenie i weryfikacja na fizycznym **iPhone 16 Pro, iOS 27.2.1 (Safari)**

## Etap 1 — HTTPS i lokalne CA (`phonecam-security`)
- [x] Czysty Rust generator Root CA (ECDSA P-256, `schema_version = 2`, 20-bajtowe SKI/AKI, `CA:FALSE`, `DigitalSignature`, `serverAuth`, ALPN `http/1.1`), profil iOS `.mobileconfig`, `.cer` oraz certyfikat serwera (365 dni, SAN: mDNS + LAN IP)
- [x] Automatyczne odnawianie certyfikatu serwera przy zmianie IP DHCP pod tym samym Root CA
- [x] Zweryfikowane przez `openssl verify -CAfile ca.crt server.crt` (`OK`), ścisły TLS (`rejectUnauthorized: true`) i połączenie z Safari iOS

## Etap 2 — Lokalny serwer Rust (`phonecam-server` + `phonecam-core`)
- [x] Workspace Cargo `v1.0.0`: `phonecam-core`, `phonecam-security`, `phonecam-signaling`, `phonecam-server`, `apps/launcher`, `apps/installer`
- [x] Tokio + Axum + Rustls HTTPS (`:8443`) + izolowany panel lokalny loopback (`127.0.0.1:8080`) + LAN CA onboarding (`:8080`)
- [x] Wykrywanie interfejsów LAN, przełączniki Windows Firewall / profil sieci (UAC), kody QR SVG (bezpośredni IPv4 jako domyślny), eksport logów bez sekretów

## Etap 3 — Signaling WebRTC (`phonecam-signaling`)
- [x] Wersjonowany protokół JSON (`v: 1`), limit 64 KiB, kody błędów, 1 aktywna sesja telefonu
- [x] Jednorazowy kod parowania (5 min) + 256-bitowy token sesji (`reconnect_request`) i odbiornika
- [x] Przekazywanie SDP offer/answer, ICE candidates (bezpośredni LAN bez obowiązkowego STUN/TURN)

## Etap 4 — Odbiornik, telefon i anty-freeze (`receiver-web` + `phone-web`)
- [x] `phone-web`: kamera bez audio (`audio: false`), sprzętowy zoom (`getCapabilities().zoom` + pinch-to-zoom), pełny ekran, latarka LED, wygaszacz OLED, przełączanie obiektywu na telefonie oraz **auto-reconnect z backoffem wykładniczym**
- [x] `receiver-web`: potok `MediaStreamTrackProcessor` (zero freezowania w tle), telemetria rzeczywistej rozdzielczości, FPS, **zgubionych klatek (`drops`)**, bitrate i kandydata ICE

## Etap 5 — Jakość, FPS i Studio FX
- [x] Ręczny wybór `1080p` / `720p` oraz `30` / `60` / `Odblokowane` FPS z `applyConstraints()`, `replaceTrack()` i `getSettings()`
- [x] Studio FX na żywo: lustro, obrót, kadrowanie `Wypełnij 16:9` / `Dopasuj`, **Pan X / Pan Y**, presety wbudowane + **własne zapisane presety (`saved_presets`)**, Prywatność / BRB, Zamroź klatkę, Zdjęcie PNG

## Etap 6 — Wirtualna kamera Windows i integracja OBS
- [x] Natywny zapis NV12 do pamięci współdzielonej `OBSVirtualCamVideo` (80-bajtowy `QueueHeader` ABI, zweryfikowany testami) — kamera widoczna bezpośrednio w Discordzie, Zoomie, Teams i przeglądarkach bez włączonego OBS
- [x] Obsługa samodzielnego folderu `vcam\` (`%LOCALAPPDATA%\Programs\PhoneCam\vcam\`) z fallbackiem do OBS + zmiana nazwy urządzenia w rejestrze Windows
- [x] Dedykowany bezramkowy odbiornik `/receiver?mode=obs&token=...` dla OBS Browser Source

## Etap 7 — Wydanie produkcyjne `v1.0.0` (Windows 11)
- [x] Natywny **System Tray Windows** (`apps/launcher/src/tray.rs`) z wbudowaną ikoną, menu kontekstowym, minimalizacją do zasobnika oraz **autostartem z Windows** (`HKCU\...\Run\PhoneCam`, `--minimized`)
- [x] 3-krokowy **Kreator pierwszego uruchomienia** w panelu Desktop + przełącznik języka **`PL | EN`** + 5 motywów studyjnych
- [x] Graficzny **kreator instalatora Win32** (`PhoneCam-Setup-1.0.0.exe`) z osadzoną ikoną PE, wyborem skrótów/autostartu i czystą deinstalacją
- [x] **Auto-updater z weryfikacją SHA-256 (`SHA256SUMS.txt`)** + **GitHub Actions CI/CD** (`.github/workflows/ci.yml`, `.github/workflows/release.yml`)
- [x] Zaktualizowany szkielet Tauri 2 (`apps/desktop/src-tauri/`)

## Etap 8 — Wydanie `v1.1.0` (Power-User Pro Upgrade)
- [x] Prawdziwa minimalizacja do zasobnika bez ubijania wirtualnej kamery (`ShowWindow(SW_HIDE/SW_RESTORE)` + cichy background headless worker po zamknięciu okna lub przy `--minimized`)
- [x] Globalne skróty klawiszowe Windows (`RegisterHotKey`: `Ctrl+Alt+P` BRB, `Ctrl+Alt+F` Zamroź, `Ctrl+Alt+S` PNG)
- [x] Tryb **PWA na iPhonie** (`/manifest.json`, `/apple-touch-icon.png`) + **Zaufane urządzenia (1-klik bez QR, SHA-256)** z panelem odwoływania dostępu
- [x] **Tally Light**, **Auto-OLED 15 s**, wzmocniony **Screen Wake Lock** i siatka 3×3 w `phone-web`
- [x] **4K (2160p)**, **Bitrate 4–20 Mbps**, wybór **kodeka (`H.264 HW / VP8 / VP9`)**, format pionowy **9:16**, **własny obrazek BRB**, **siatka 3×3** (tylko podgląd), **Ekspozycja / Ostrość / Winieta / Lokalny Blur tła**, **sparkline FPS + RTT/kodek**
- [x] Automatyczne wykrywanie kabla **USB Apple (`Apple Mobile Device Ethernet`)** + **live-detektor certyfikatu CA** w Kreatorze
- [x] `CHANGELOG.md`, manifest `winget` oraz GitHub Artifact Attestations w `release.yml`

## Plan na `v2.0.0` (Kamienie milowe architektoniczne)
- [ ] Natywny odbiornik WebRTC w Rust (`webrtc-rs` / `str0m` + Media Foundation HW decode → NV12 Shared Memory bez udziału Chromium)
- [ ] Własny, niezależny od OBS sterownik DirectShow / Media Foundation (`PhoneCam Virtual Camera`, MIT) instalowany bezpośrednio przez `PhoneCam-Setup.exe`

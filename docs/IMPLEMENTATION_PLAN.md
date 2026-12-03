# Plan implementacji i checklista postępu — PhoneCam

Źródło prawdy: specyfikacja **PhoneCam v1.1**.
Docelowe urządzenia testowe: **Windows 11 Pro (`DESKTOP-3QETMFV.local`) ↔ iPhone 16 Pro (iOS 27.2.1, Safari)**.

## Etap 0 — Przygotowanie środowiska i decyzji
- [x] Audyt środowiska Windows 11, naprawa `ExecutionPolicy`, instalacja WinLibs (MinGW-w64) pod kompilację Rust
- [x] Repozytorium Git, `README.md`, `ADR-001-architecture.md`, `PROTOCOL.md`, `OBS_SETUP.md`
- [x] Potwierdzenie urządzenia testowego: **iPhone 16 Pro, iOS 27.2.1 (Safari)**

## Etap 1 — HTTPS i lokalne CA (zintegrowane w `phonecam-security`)
- [x] Czysty Rust generator Root CA (ECDSA P-256), profil iOS `.mobileconfig`, `.cer` oraz certyfikat serwera (365 dni, `serverAuth`, SAN: mDNS + LAN IP)
- [x] Automatyczne odnawianie certyfikatu serwera przy zmianie IP DHCP pod tym samym Root CA
- [x] Zweryfikowane przez `openssl verify -CAfile ca.crt server.crt` (`OK`) oraz ścisły TLS (`rejectUnauthorized: true`)

## Etap 2 — Lokalny serwer Rust (`phonecam-server`)
- [x] Workspace Cargo: `phonecam-core`, `phonecam-security`, `phonecam-signaling`, `phonecam-server`, `apps/launcher`
- [x] Tokio + Axum + Rustls HTTPS (`:8443`) + izolowany panel lokalny loopback (`127.0.0.1:8080`) + LAN CA onboarding (`:8080`)
- [x] Wykrywanie interfejsów LAN, wybór karty, diagnostyka i przełączniki Windows Firewall / profil sieci (UAC), kody QR SVG, logi bez sekretów

## Etap 3 — Signaling WebRTC (`phonecam-signaling`)
- [x] Wersjonowany protokół JSON (`v: 1`), limit 64 KiB, kody błędów, 1 aktywna sesja telefonu w MVP
- [x] Jednorazowy kod parowania (5 min) + 256-bitowy token sesji i odbiornika
- [x] Przekazywanie SDP offer/answer, ICE candidates (bezpośredni LAN bez obowiązkowego STUN/TURN) — zweryfikowane E2E nad `wss://` i `ws://`

## Etap 4 — Odbiornik i panel webowy (`receiver-web` + `phone-web`)
- [x] `phone-web`: kamera bez audio (`audio: false`), `RTCPeerConnection` LAN, przełączanie tył/przód, `track.stop()` przy zamknięciu
- [x] `receiver-web`: odbiór ścieżki WebRTC, telemetria rzeczywistej rozdzielczości, FPS, bitrate i typu kandydata ICE

## Etap 5 — Ręczny wybór `1080p` / `720p`
- [x] Przełącznik `1080p` (domyślny) / `720p` w panelu desktopowym i na stronie telefonu z synchronizacją `quality_changed`
- [x] `applyConstraints()` + bezpieczny fallback `RTCRtpSender.replaceTrack()` + preferencje bitrate (`4–6 Mbps` / `2–4 Mbps`) + odczyt `track.getSettings()` i ostrzeżenia

## Etap 6 — Aplikacja desktopowa Windows (`PhoneCam.exe` + szkielet Tauri 2)
- [x] Samodzielny plik wykonywalny `dist/PhoneCam.exe` (12.9 MB, osadzone zasoby web, autostart serwera, natywne okno aplikacji bez konsoli)
- [x] Interfejs desktopowy z przełącznikami Start/Stop serwera, Windows Firewall, profilu sieci `Public`/`Private`, interfejsu LAN, certyfikatu TLS, kodów QR, jakości, aparatu i eksportu logów
- [x] Zapis preferencji użytkownika w `%APPDATA%\PhoneCam\config.json`
- [x] Szkielet `apps/desktop/src-tauri/` gotowy pod budowanie instalatora NSIS po ewentualnej instalacji MSVC (`scripts/setup-msvc-tauri.ps1`)

## Etap 7 — Integracja OBS
- [x] Dedykowany bezramkowy odbiornik `/receiver?mode=obs&token=...` dla OBS Browser Source + opcja oszczędzania baterii iPhone'a przy aktywnym OBS + instrukcja w UI i `docs/OBS_SETUP.md`

## Oczekuje na testy fizyczne użytkownika (Etap 8 / odbiór na sprzęcie)
- [ ] Test na fizycznym **iPhone 16 Pro (iOS 27.2.1, Safari)**: zaufanie CA `.mobileconfig`, dostęp do tylnej/przedniej kamery bez mikrofonu, rzeczywiste `getSettings()` dla `1080p` i `720p`
- [ ] Test przełączników Windows Firewall i profilu sieci `Private` w zakładce „Sieć i Firewall” (akceptacja UAC)
- [ ] Test w OBS Studio (Browser Source → OBS Virtual Camera → Discord + druga aplikacja)
- [ ] Test stabilności (utrata Wi-Fi, uśpienie/wybudzenie, długa sesja 30–60 min)

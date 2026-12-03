# ADR-001: Kluczowe decyzje architektoniczne PhoneCam (MVP)

- **Status:** Zatwierdzony (wg specyfikacji PhoneCam v1.1)
- **Data:** 2026-12-03
- **Docelowe środowisko testowe:** Windows 11 Pro (`DESKTOP-3QETMFV.local`) ↔ **iPhone 16 Pro (iOS 27.2.1, Safari)**

## Kontekst

PhoneCam zamienia iPhone'a w bezprzewodową kamerę internetową dla komputera z Windows 11 w lokalnej sieci Wi-Fi / LAN, bez instalacji aplikacji natywnej na iOS, bez chmury i bez dostępu do mikrofonu.

## Podjęte decyzje

### 1. Transport mediów: WebRTC w przeglądarkach (Safari ↔ Chromium / WebView2)
- Przesyłanie strumienia wideo w czasie rzeczywistym realizuje wyłącznie WebRTC między Safari na iPhonie a silnikiem przeglądarkowym na komputerze (panel aplikacji i OBS Browser Source).
- Backend Rust **nie** koduje, nie dekoduje i nie przesyła pojedynczych klatek wideo.
- Konfiguracja ICE preferuje bezpośrednią łączność w sieci LAN bez obowiązkowej zależności od zewnętrznych serwerów STUN/TURN.
- Mikrofon pozostaje wyłączony (`audio: false` w `getUserMedia`).

### 2. Backend i signaling: Rust + Tokio + Axum (docelowo w Tauri 2)
- Rust odpowiada za lokalny serwer HTTPS, serwowanie aplikacji webowych (`phone-web`, `receiver-web`), parowanie (kod + token sesji), signaling WebSocket (SDP offer/answer, ICE candidates, zmiana jakości), konfigurację i stan aplikacji.
- Docelowa aplikacja desktopowa Windows 11 zostanie zbudowana w Tauri 2 (dopiero w Etapie 6, po potwierdzeniu dowodu technicznego HTTPS + kamera + WebRTC).

### 3. Integracja z Discordem/Zoomem: OBS Browser Source + OBS Virtual Camera
- W MVP nie powstaje własny sterownik wirtualnej kamery Windows.
- Osobny widok `receiver-web` będzie ładowany jako OBS Browser Source, a dalej udostępniany innym programom przez OBS Virtual Camera.

### 4. Tryby jakości: ręczny wybór `1080p` i `720p` + weryfikacja `getSettings()`
- `1080p` (domyślny, cel `1920x1080 @ 30 FPS`, docelowy bitrate startowy `4–6 Mbps`) i `720p` (cel `1280x720 @ 30 FPS`, docelowy bitrate startowy `2–4 Mbps`) są dwoma ręcznie wybieranymi trybami.
- Aplikacja nie zakłada, że constraints zawsze zostaną spełnione — każdorazowo odczytuje rzeczywiste parametry przez `MediaStreamTrack.getSettings()` i prezentuje je użytkownikowi.

### 5. Lokalny HTTPS i certyfikacja TLS (Etap 1)
- Safari na iOS wymaga bezpiecznego kontekstu HTTPS do `navigator.mediaDevices.getUserMedia()`.
- Generowany jest lokalny urząd certyfikacji (**PhoneCam Local Root CA**) oraz certyfikat serwera z poprawnymi wpisami **SAN** (lokalne IP LAN, `<hostname>.local`, `localhost`, `127.0.0.1`), `extendedKeyUsage = serverAuth` oraz ważnością ≤ 398 dni (wymóg Apple TLS dla iOS).
- Użytkownik wykonuje jednorazowe, jawne zaufanie lokalnemu CA na iPhonie; weryfikacja TLS nie jest wyłączana ani obchodzona.
- W Etapie 1 certyfikaty generowane są za pomocą OpenSSL (wbudowanego w Git for Windows); w Etapie 2/6 generowanie i odnawianie certyfikatów zostanie przeniesione do crate `phonecam-security`.

## Konsekwencje

- Najwyższym ryzykiem wczesnym jest akceptacja lokalnego certyfikatu HTTPS przez Safari na docelowym iPhonie oraz profil sieci Windows (`Public` blokuje porty przychodzące). Stąd Etap 1 jest realizowany jako minimalny spike przed budową docelowego backendu i UI Tauri.
- Środowisko Windows 11 wymaga uzupełnienia narzędzi przed dalszymi etapami (w szczególności Visual Studio C++ Build Tools / MSVC przed Tauri 2 w Etapie 6).

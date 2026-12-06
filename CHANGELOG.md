# Changelog — PhoneCam

Wszystkie istotne zmiany w projekcie **PhoneCam** są dokumentowane w tym pliku.
Format wzorowany na [Keep a Changelog](https://keepachangelog.com/pl/1.1.0/), a wersjonowanie zgodne z [Semantic Versioning](https://semver.org/).

---

## [1.1.4] — 2026-12-06

Poprawka połączeń w domowych sieciach z podwójnym routerem / Wi-Fi Mesh (`192.168.0.x ↔ 192.168.1.x`) oraz czyste liczniki diagnostyczne.

### Naprawione
- **Obsługa sieci Mesh i podwójnych routerów w Zaporze Windows (RFC1918):**
  - Reguły Zapory Windows (`PhoneCam LAN Server (TCP)`, `PhoneCam LAN WebRTC (UDP)`, `PhoneCam App (LAN)`) akceptują teraz wszystkie prywatne podsieci domowe RFC1918 (`LocalSubnet`, `192.168.0.0/16`, `10.0.0.0/8`, `172.16.0.0/12`) zamiast wyłącznie pojedynczej podsieci `/24` (`LocalSubnet`). Dzięki temu telefon na Wi-Fi z drugiego routera/Mesh (np. `192.168.1.x` / `192.168.68.x`) łączy się bez problemu z komputerem na kablu Ethernet (`192.168.0.x`), przy jednoczesnym pełnym blokowaniu ruchu z Internetu.
- **Czyste liczniki ruchu w checkliście diagnostycznej:**
  - Wykluczono lokalne adresy IP samego komputera z liczników `https_tcp_hits` / `tls_errors`, dzięki czemu autotest portów nie nabija już fałszywych wpisów `tls handshake eof`.

### Dodane
- Dodano samodzielny skrypt diagnostyczny `scripts/PhoneCam-Diag.bat`.

---

## [1.1.3] — 2026-12-06

Interaktywna 8-punktowa **Checklista połączenia i diagnostyka (1-klik per funkcja)** w zakładce *Sieć i Firewall* ułatwiająca natychmiastowe namierzenie problemu z połączeniem telefonu.

### Dodane
- **8-punktowa Checklista diagnostyczna (1-klik per funkcja):**
  1. Aktywny test portów lokalnych HTTPS (`:8443`) i CA HTTP (`:8080`) na bieżącym IP (`POST /api/diagnostics/probe`).
  2. Weryfikacja fizycznej karty sieciowej z bramą routera + wykrywanie aktywnych kart wirtualnych/VPN.
  3. Status profilu sieci Windows (`Private` vs `Public`) z przyciskiem *Przełącz na Private (UAC)*.
  4. Status reguł Zapory Windows (TCP + UDP WebRTC + reguła programu `PhoneCam.exe`) oraz **wykrywanie zewnętrznych firewalli/antywirusów** (ESET, Avast, Kaspersky, Bitdefender, Norton itp. przez `SecurityCenter2`).
  5. Weryfikacja, czy lokalny certyfikat TLS zawiera bieżące IP LAN w SAN (z przyciskiem *Odnów certyfikat*).
  6. **Żywy detektor dotarcia telefonu do PC** — licznik pakietów na porcie CA `:8080` i TCP `:8443` wraz z ostatnim adresem IP telefonu (natychmiast odróżnia blokadę routera/AP Isolation/antywirusa od braku zaufania certyfikatu CA).
  7. **Żywy test zaufania HTTPS / TLS** — jeśli telefon dotarł do PC, ale odrzucił handshake TLS, pokazuje dokładnie przyczynę i otwiera Kreator CA.
  8. Status Wirtualnej Kamery Windows + wykrytej przeglądarki okna aplikacji (Edge/Chrome/Brave/Vivaldi/EdgeCore).
- Przyciski **„Sprawdź wszystko”**, **„Napraw wszystko (UAC)”** oraz **„Kopiuj raport”** (kopiuje czysty raport diagnostyczny bez sekretów gotowy do wklejenia na Discorda).

---

## [1.1.2] — 2026-12-06

Poprawka wbudowanego aktualizatora (SHA-256 bez UTF-8 BOM) oraz pełny edytor własnych globalnych skrótów klawiszowych.

### Dodane
- **Konfigurowalne globalne skróty klawiszowe (kliknij → wciśnij klawisz → zapisz):**
  - Nowa sekcja **Globalne skróty klawiszowe Windows** w zakładce *Sieć i Firewall* (z szybkim skrótem *„Zmień skróty →”* w Studio FX).
  - Obsługa zarówno pojedynczych klawiszy (np. `F9`, `F10`, `Pause`, `Insert`, `Numpad1`), jak i kombinacji (`Ctrl+Shift+B`, `Alt+Z`, itp.) dla akcji **Prywatność / BRB**, **Zamroź klatkę** oraz **Zdjęcie PNG**, z możliwością wyczyszczenia lub przywrócenia domyślnych.
  - Natychmiastowe przeładowanie w Win32 `RegisterHotKey` i w menu zasobnika bez restartu aplikacji (`POST /api/hotkeys`).

### Naprawione
- **Naprawiono pobieranie aktualizacji z GitHub (`Brak wpisu SHA-256 ... w SHA256SUMS.txt`):**
  - `updater.rs` pobiera teraz `SHA256SUMS.txt` bezpośrednio do pliku tymczasowego (`-OutFile`) zamiast niepewnego `.Content` w PowerShell 5.1 oraz usuwa ewentualny UTF-8 BOM (`\u{FEFF}`).
  - Pliki `SHA256SUMS.txt` w wydaniach (lokalnie i w `.github/workflows/release.yml`) zapisywane są wyłącznie jako czysty UTF-8 bez BOM, dzięki czemu również starsze wersje mogą poprawnie zaktualizować się jednym kliknięciem.

---

## [1.1.1] — 2026-12-06

Ważna poprawka kompatybilności na różnych komputerach Windows 11 (okno aplikacji i łączenie telefonu w sieci LAN).

### Naprawione
- **Otwieranie w dedykowanym oknie aplikacji zamiast zwykłej karty przeglądarki:**
  - Rozszerzono detekcję przeglądarek Chromium w `apps/launcher/src/main.rs` o ścieżki użytkownika `%LOCALAPPDATA%` (Chrome, Edge, Brave, Vivaldi, Chromium, Opera GX / Opera), instalacje `Microsoft\EdgeCore` (na odchudzonych Windows 11) oraz wpisy rejestru `App Paths` + flagę `--new-window`.
- **Łączenie telefonu w tej samej sieci Wi-Fi/LAN na komputerach z wieloma kartami / VPN / WSL:**
  - Inteligentny ranking interfejsów LAN (`rank_interfaces`): karta fizyczna z bramą domyślną (`0.0.0.0/0`) ma zawsze najwyższy priorytet, a wirtualne/VPN (`WSL`, `vEthernet`, `Hyper-V`, `VMware`, `VirtualBox`, `Radmin`, `Hamachi`, `Tailscale`, `ZeroTier`, `WireGuard`, `OpenVPN`) są spychane na koniec i oznaczane jako `[Wirtualna/VPN]`.
  - Serwer HTTPS `:8443` nasłuchuje teraz na `0.0.0.0:8443`, a jednorazowa strona instalacji CA `:8080` na wszystkich aktywnych interfejsach LAN (z zachowaniem pełnej izolacji panelu sterowania na `127.0.0.1:8080`).
  - Szybka naprawa sieci i zapory Windows nie przerywa już działania, gdy wirtualna karta zwróci błąd `Set-NetConnectionProfile`, oraz tworzy reguły `LocalSubnet` dla **TCP (8443, 8080)** i **UDP (WebRTC)** na profilach `Private,Public`.
- **Instrukcja instalacji certyfikatu CA dla Androida (Chrome) obok iPhone'a (Safari)** na stronie `http://<IP>:8080/`.

---

## [1.1.0] — 2026-12-04

Duże wydanie skoncentrowane na codziennym komforcie pracy, niezawodności w tle oraz funkcjach studyjnych znanych z profesjonalnych aplikacji webcam — bez subskrypcji i bez chmury.

### Dodane
- **Prawdziwa minimalizacja do zasobnika bez ubijania wirtualnej kamery (Background Keep-Alive):**
  - Ukrywanie i przywracanie żywego okna aplikacji (`ShowWindow(SW_HIDE / SW_RESTORE)`) z menu zasobnika przy zerowym przerwaniu transmisji.
  - Po zamknięciu okna przyciskiem `X` (przy włączonej opcji *Minimalizuj do zasobnika*) lub starcie z Windows (`--minimized`) uruchamia się cichy, niewidoczny worker odbiornika w tle, dzięki czemu wirtualna kamera w Discordzie/Zoomie/Teams działa nieprzerwanie.
- **Globalne skróty klawiszowe Windows (`RegisterHotKey`):**
  - `Ctrl+Alt+P` — natychmiastowe włączenie/wyłączenie zasłony **Prywatność / BRB** (działa także w pełnoekranowych grach i na Zoomie).
  - `Ctrl+Alt+F` — **Zamroź / Odmroź klatkę**.
  - `Ctrl+Alt+S` — szybki **zrzut klatki PNG**.
- **Tryb PWA na iPhonie + „Zapamiętaj ten iPhone” (1-klik bez codziennego skanowania QR):**
  - Dodano `/manifest.json`, `/apple-touch-icon.png` oraz metadane `apple-mobile-web-app-capable` (uruchamianie pełnoekranowe z ekranu początkowego iOS bez pasków Safari).
  - Opcja **„Zapamiętaj ten iPhone”** generuje 256-bitowy token zaufanego urządzenia (na PC zapisywany jest wyłącznie jego skrót **SHA-256** w `config.json`).
  - Nowa sekcja **Zaufane urządzenia iPhone** w zakładce *Sieć i Firewall* z możliwością odwołania pojedynczego urządzenia lub wszystkich jednym kliknięciem.
- **Tally Light + Auto-wygaszacz OLED (15 s) + wzmocniony Screen Wake Lock na iPhonie:**
  - Kolorowa ramka statusu wokół wizjera iPhone'a (czerwona = **NA ŻYWO**, bursztynowa = **BRB / PRYWATNOŚĆ**, niebieska = **ZAMROŻONO**, zielona = **GOTOWY**) z dyskretną diodą statusu także w trybie wygaszacza OLED.
  - Automatyczny wygaszacz OLED po 15 s bez dotyku oraz automatyczne odnawianie `navigator.wakeLock` przy powrocie do karty.
- **Tryb Pro wideo: 4K (2160p), Bitrate do 20 Mbps, wybór kodeka i orientacja 9:16:**
  - Profil rozdzielczości **4K (`3840×2160`)** obok `1080p` i `720p`.
  - Wybór docelowego bitrate w sieci LAN: **4 / 8 / 12 / 20 Mbps**.
  - Preferowany kodek WebRTC (`Auto`, `H.264 HW`, `VP8`, `VP9`) poprzez `setCodecPreferences`.
  - Przełącznik proporcji **16:9 Poziomo ↔ 9:16 Pionowo** (pod TikTok / YouTube Shorts / Reels).
- **Rozszerzone Studio FX:**
  - **Własny obrazek zasłony BRB** (upload własnego pliku PNG/JPG/WebP przez `/api/brb-image` z opcją przywrócenia domyślnej planszy).
  - **Siatka trójpodziału 3×3 z celownikiem środka** — dostępna osobno na iPhonie i w podglądzie PC (wyłącznie w podglądzie, nigdy nie trafia do kamery wirtualnej ani do OBS!).
  - Nowe suwaki obrazu: **Ekspozycja (Gamma)**, **Ostrość (Sharpen)**, **Winieta (Vignette)** oraz **Lokalny Blur tła** (100% lokalnie na GPU, bez chmury i bez pobierania zewnętrznych modeli).
- **Telemetria Pro ze sparkline FPS:**
  - Odczyt **opóźnienia RTT (ms)**, **aktywnego kodeka (np. H264 / VP8)**, zgubionych klatek (`drops`) oraz wykres stabilności FPS w czasie rzeczywistym.
- **Automatyczne wykrywanie połączenia po kablu USB Apple (`Apple Mobile Device Ethernet` / `172.20.10.x`):**
  - Interfejsy USB są oznaczane `[USB Apple]`, a przy wykryciu kabla pojawia się baner 1-klik **„Przełącz na kabel USB”**.
- **Live-detektor instalacji certyfikatu CA w 3-krokowym Kreatorze:**
  - Krok 2 na żywo wykrywa pobranie profilu `.mobileconfig` przez iPhone'a oraz pierwszą zweryfikowaną sesję HTTPS `/phone`, pokazując zielone statusy postępu.
- **Łańcuch dostaw i dystrybucja:**
  - Dodano **GitHub Artifact Attestations** w `.github/workflows/release.yml` oraz szablon manifestu **winget** (`packaging/winget/Pietereq.PhoneCam.yaml`).

### Zmienione / Poprawione
- Zsynchronizowano stan przycisków `Prywatność / BRB` i `Zamroź` w panelu desktopowym po ich przełączeniu z zasobnika systemowego lub globalnym skrótem klawiszowym.
- Dodano pole `version` do odpowiedzi `/api/state` i rozszerzono pakiet testów jednostkowych (7/7 testów przechodzi, w tym weryfikacja tokenu zaufanego urządzenia PWA i jego odwołania).

---

## [1.0.0] — 2026-12-03

Pierwsze stabilne wydanie produkcyjne PhoneCam dla Windows 11.

### Dodane
- Natywny **zasobnik systemowy Windows (System Tray)** z wbudowaną ikoną, menu kontekstowym i opcją **autostartu z Windows** (`HKCU\...\Run\PhoneCam --minimized`).
- Graficzny **kreator instalatora Win32 (`PhoneCam-Setup-1.0.0.exe`)** z wyborem skrótów (Pulpit, Menu Start), autostartu i deinstalatorem w Aplikacjach Windows.
- Samodzielne wyszukiwanie DLL wirtualnej kamery w `%LOCALAPPDATA%\Programs\PhoneCam\vcam\` przed fallbackiem do katalogu OBS.
- **Auto-reconnect z backoffem wykładniczym** w Safari na iPhonie + licznik zgubionych klatek (`framesDropped`).
- **3-krokowy Kreator pierwszego uruchomienia** w aplikacji desktopowej.
- **Dwujęzyczny interfejs `PL | EN`** oraz angielska dokumentacja `README.en.md`.
- **Studio FX:** suwaki kadrowania **Pan X / Pan Y** oraz **własne zapisane presety** (`saved_presets` w `config.json`).
- **Weryfikacja sum kontrolnych SHA-256 (`SHA256SUMS.txt`)** w auto-updaterze GitHub Releases oraz potoki **GitHub Actions CI/CD** (`.github/workflows/ci.yml`, `release.yml`).

---

## [0.3.0] — 2026-12-03

Wydanie przedprodukcyjne z kompletnym potokiem LAN WebRTC i wirtualną kamerą Windows.

### Dodane
- Pure-Rust generator lokalnego Root CA ECDSA P-256 (`schema_version = 2`, 20-bajtowe SKI/AKI, `CA:FALSE`, ALPN `http/1.1`), profil `.mobileconfig` i automatyczne odnawianie SAN przy zmianie IP DHCP.
- Natywny zapis NV12 do pamięci współdzielonej `OBSVirtualCamVideo` (wirtualna kamera w Discordzie, Zoomie, Teams i przeglądarkach bez otwierania OBS) + zmiana nazwy urządzenia w rejestrze Windows.
- Potok anty-freeze `MediaStreamTrackProcessor` + flagi anty-throttling Chromium, tryby `30 / 60 / Odblokowane FPS`, sprzętowy zoom na iPhonie (`getCapabilities().zoom` + pinch-to-zoom), pełnoekranowy wizjer, latarka LED i wygaszacz OLED.
- 5 motywów studyjnych (`Studio Graphite`, `OLED Obsidian`, `Swiss Daylight`, `Arctic Slate`, `Analog Console`), wielorozdzielczościowa ikona `PhoneCam.ico` osadzona w plikach `.exe` oraz menedżer Windows Firewall i profilu sieci (`Private` / `Public`).

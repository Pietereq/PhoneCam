# Konfiguracja OBS Studio i Virtual Camera (PhoneCam)

PhoneCam udostępnia osobny, bezramkowy odbiornik WebRTC (`receiver-web`) przeznaczony dla **OBS Browser Source**. Działa on lokalnie pod adresem `http://127.0.0.1:8080/receiver?mode=obs&token=...` (zabezpieczonym losowym tokenem sesji i niedostępnym z zewnątrz sieci LAN), dzięki czemu w OBS nie występują problemy z zaufaniem lokalnym certyfikatom w silniku CEF.

## Kroki konfiguracji

1. Uruchom **PhoneCam** i przejdź do zakładki **OBS i Logi**.
2. Kliknij **Kopiuj URL** przy polu „Adres URL źródła Browser Source w OBS”.
3. W **OBS Studio**:
   - W sekcji **Źródła obrazu** kliknij **+** → **Przeglądarka (Browser Source)**.
   - Wklej skopiowany adres URL.
   - Ustaw **Szerokość:** `1920`, **Wysokość:** `1080`.
   - Zaznacz **Użyj niestandardowej liczby klatek** i wpisz `30`.
   - Zatwierdź **OK**.
4. W OBS Studio kliknij **Uruchom kamerę wirtualną (Start Virtual Camera)**.
5. W **Discordzie**, **Zoomie** lub **Microsoft Teams** wybierz w ustawieniach wideo kamerę **OBS Virtual Camera**.

## Oszczędzanie baterii i temperatury iPhone'a

Podczas długich transmisji (30–60 min) w OBS możesz w zakładce **Sieć i Firewall** włączyć opcję **„Wstrzymaj podgląd w oknie, gdy OBS jest aktywny”** — wtedy iPhone koduje wyłącznie jeden strumień WebRTC bezpośrednio do OBS.

# Kontrakt komunikacji sygnalizacyjnej PhoneCam (v1)

Wszystkie wiadomości sygnalizacyjne wymieniane przez WebSocket (`/ws`) mają wersjonowany format JSON (`"v": 1`) i limit rozmiaru **64 KiB**. WebSocket **nie przesyła** klatek wideo — służy wyłącznie do parowania, negocjacji WebRTC (SDP / ICE), synchronizacji jakości/aparatu i telemetrii.

## Typy wiadomości

| Typ (`type`) | Kierunek | Cel |
|---|---|---|
| `pair_request` | Telefon → serwer | Parowanie 6-znakowym jednorazowym kodem (`code`, `device_label?`) |
| `pair_accepted` | Serwer → telefon | Potwierdzenie sesji (`session_id`, `token`, `quality`, `facing`) |
| `receiver_hello` | PC / OBS → serwer | Rejestracja lokalnego odbiornika (`receiver_id`, `kind`: `desktop`\|`obs`, `token`) |
| `receiver_ack` | Serwer → PC / OBS | Potwierdzenie odbiornika (`receiver_id`, `phone_connected`, `quality`, `facing`) |
| `receiver_ready` | Serwer → telefon | Informuje telefon o gotowym odbiorniku (`receiver_id`, `kind`) |
| `receiver_gone` | Serwer → telefon | Informuje telefon o rozłączeniu odbiornika (`receiver_id`) |
| `offer` | Telefon → PC / OBS | Przekazanie SDP offer dla wskazanego `receiver_id` |
| `answer` | PC / OBS → telefon | Przekazanie SDP answer dla wskazanego `receiver_id` |
| `ice_candidate` | Oba kierunki | Przekazanie kandydata ICE (preferowane bezpośrednie połączenie LAN `host`) |
| `quality_changed` | PC ↔ telefon | Ręczna zmiana trybu jakości (`"1080p"` \| `"720p"`) |
| `camera_switch` | PC ↔ telefon | Przełączenie aparatu (`"environment"` \| `"user"`) |
| `phone_stats` | Telefon → serwer | Rzeczywiste parametry z `track.getSettings()` (`width`, `height`, `fps`, `audio_tracks: 0`, `warning?`) |
| `session_close` | Oba kierunki | Natychmiastowe zamknięcie sesji i zatrzymanie ścieżek wideo (`track.stop()`) |
| `error` | Serwer → klient | Kontrolowany komunikat błędu (`code`, `message`) |
| `ping` / `pong` | Oba kierunki | Podtrzymanie połączenia |

## Bezpieczeństwo i prywatność

- Kod parowania wygasa po 5 minutach i natychmiast po pierwszym udanym użyciu.
- Tokeny sesji i odbiorników mają 256 bitów entropii (CSPRNG) i nigdy nie trafiają do logów.
- W MVP dozwolona jest jedna aktywna sesja telefonu — kolejna próba parowania zwraca `SESSION_ACTIVE`.
- SDP nie jest logowane przez serwer.

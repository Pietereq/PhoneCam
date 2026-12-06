pub const DESKTOP_HTML: &str = include_str!("../../../apps/desktop/src/index.html");
pub const DESKTOP_CSS: &str = include_str!("../../../apps/desktop/src/styles.css");
pub const DESKTOP_JS: &str = include_str!("../../../apps/desktop/src/app.js");

pub const PHONE_HTML: &str = include_str!("../../../apps/phone-web/index.html");
pub const PHONE_CSS: &str = include_str!("../../../apps/phone-web/styles.css");
pub const PHONE_JS: &str = include_str!("../../../apps/phone-web/app.js");

pub const RECEIVER_HTML: &str = include_str!("../../../apps/receiver-web/index.html");
pub const RECEIVER_JS: &str = include_str!("../../../apps/receiver-web/app.js");

pub const PHONECAM_ICON_PNG: &[u8] = include_bytes!("../../../docs/assets/phonecam-icon.png");

pub const PHONE_MANIFEST_JSON: &str = r##"{
  "name": "PhoneCam",
  "short_name": "PhoneCam",
  "description": "Bezprzewodowa kamera iPhone dla Windows 11 (LAN WebRTC)",
  "start_url": "/phone",
  "scope": "/",
  "display": "standalone",
  "orientation": "any",
  "background_color": "#111214",
  "theme_color": "#111214",
  "icons": [
    {
      "src": "/apple-touch-icon.png",
      "sizes": "512x512",
      "type": "image/png",
      "purpose": "any maskable"
    }
  ]
}"##;

pub fn render_ca_setup_html(mdns_host: &str, lan_ip: &str, https_port: u16) -> String {
    let mdns_https = format!("https://{mdns_host}:{https_port}/phone");
    let ip_https = format!("https://{lan_ip}:{https_port}/phone");
    format!(
        r#"<!doctype html>
<html lang="pl">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>PhoneCam — Konfiguracja certyfikatu CA (iPhone)</title>
  <style>
    body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; background: #111214; color: #f2f3f5; margin: 0; padding: 18px; line-height: 1.5; }}
    .card {{ max-width: 540px; margin: 0 auto; background: #18191c; border: 1px solid #26282e; border-radius: 10px; padding: 20px; }}
    h1 {{ margin-top: 0; font-size: 1.2rem; }}
    ol {{ padding-left: 20px; color: #c7ccd4; }}
    li {{ margin-bottom: 12px; }}
    a.btn {{ display: block; text-align: center; padding: 12px 14px; border-radius: 7px; text-decoration: none; font-weight: 600; margin: 8px 0; }}
    a.primary {{ background: #f2f3f5; color: #111214; }}
    a.secondary {{ background: #10241b; border: 1px solid #1f4d38; color: #7ee2b8; }}
    a.ghost {{ background: #202227; border: 1px solid #343740; color: #c7ccd4; font-size: 0.9rem; }}
    code {{ background: #101113; border: 1px solid #26282e; padding: 2px 6px; border-radius: 4px; font-size: 0.85rem; }}
  </style>
</head>
<body>
  <div class="card">
    <h1>PhoneCam — Jednorazowy certyfikat HTTPS dla iPhone'a</h1>
    <p>Safari wymaga zaufanego HTTPS, aby udostępnić kamerę. Nie wyłączaj weryfikacji TLS — zainstaluj lokalny certyfikat CA:</p>
    <ol>
      <li>Pobierz profil konfiguracji w <strong>Safari</strong>:
        <a class="btn primary" href="/ca.mobileconfig">1. Pobierz profil PhoneCam (.mobileconfig)</a>
        <a class="btn ghost" href="/ca.cer">Alternatywnie: certyfikat (.cer)</a>
      </li>
      <li>Dotknij <strong>Pozwól</strong> → <strong>Zamknij</strong>.</li>
      <li>Otwórz <strong>Ustawienia → Pobrano profil</strong> (lub <em>Ogólne → VPN i zarządzanie urządzeniami</em>) → <strong>Zainstaluj</strong>.</li>
      <li>Włącz pełne zaufanie: <strong>Ustawienia → Ogólne → To urządzenie → Zaufanie certyfikatom</strong> → włącz <strong>PhoneCam Local Root CA</strong>.</li>
      <li><strong>Android (Chrome):</strong> Pobierz <code>.cer</code> powyżej i zainstaluj w <em>Ustawienia → Zabezpieczenia → Zainstaluj certyfikat CA</em> (lub otwórz link HTTPS poniżej i wybierz <em>Zaawansowane → Przejdź do strony</em>).</li>
      <li>Wróć na komputer i zeskanuj kod QR z zakładki <strong>Kamera</strong> (lub otwórz bezpośrednio):
        <a class="btn secondary" href="{ip_https}">2. Otwórz PhoneCam ({lan_ip})</a>
        <a class="btn ghost" href="{mdns_https}">Zapasowo przez mDNS: {mdns_https}</a>
      </li>
    </ol>
  </div>
</body>
</html>"#
    )
}

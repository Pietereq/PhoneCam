import fs from 'node:fs';
import http from 'node:http';
import https from 'node:https';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
import QRCode from 'qrcode';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..', '..');
const certDir = path.join(repoRoot, 'certs');
const publicDir = path.join(__dirname, 'public');
const generateCertsScript = path.join(__dirname, 'generate-certs.ps1');

const HTTPS_PORT = Number(process.env.PHONECAM_HTTPS_PORT || 8443);
const SETUP_HTTP_PORT = Number(process.env.PHONECAM_SETUP_PORT || 8080);
const CERT_RENEW_THRESHOLD_DAYS = 30;

function parseArgs(argv) {
  const result = { host: null };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--host' && argv[i + 1]) {
      result.host = argv[i + 1];
      i++;
    }
  }
  return result;
}

function detectLanIps() {
  const interfaces = os.networkInterfaces();
  const ips = [];
  for (const [name, entries] of Object.entries(interfaces)) {
    if (!entries) continue;
    for (const entry of entries) {
      if (
        entry.family === 'IPv4' &&
        !entry.internal &&
        !entry.address.startsWith('169.254.')
      ) {
        ips.push({ name, address: entry.address });
      }
    }
  }
  return ips;
}

function regenerateServerCerts(reason) {
  console.log(`\n[TLS] Automatyczne generowanie/odnowienie certyfikatu serwera (${reason})...`);
  console.log('[TLS] Istniejacy PhoneCam Local Root CA zostanie zachowany (iPhone nie wymaga ponownego zaufania).');
  execFileSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', generateCertsScript], {
    stdio: 'inherit',
  });
}

function ensureAndLoadCertificates(detectedIps, mdnsHost) {
  const keyPath = path.join(certDir, 'server.key');
  const crtPath = path.join(certDir, 'server.crt');
  const caCerPath = path.join(certDir, 'phonecam-root-ca.cer');
  const caMobileConfigPath = path.join(certDir, 'phonecam-root-ca.mobileconfig');

  const requiredFiles = [keyPath, crtPath, caCerPath, caMobileConfigPath];
  const missing = requiredFiles.filter((p) => !fs.existsSync(p));

  if (missing.length > 0) {
    regenerateServerCerts(`brak plikow: ${missing.map((f) => path.basename(f)).join(', ')}`);
  } else {
    // Verify current SANs cover all active LAN IPs + mDNS .local host and expiry > 30 days
    const x509 = new crypto.X509Certificate(fs.readFileSync(crtPath));
    const san = x509.subjectAltName || '';
    const missingIps = detectedIps
      .map((d) => d.address)
      .filter((ip) => !san.includes(`IP Address:${ip}`));
    const missingMdns = !san.toLowerCase().includes(`dns:${mdnsHost.toLowerCase()}`);

    const validToMs = Date.parse(x509.validTo);
    const daysLeft = Number.isFinite(validToMs)
      ? (validToMs - Date.now()) / (1000 * 60 * 60 * 24)
      : 0;

    if (missingIps.length > 0) {
      regenerateServerCerts(`wykryto nowe IP DHCP spoza SAN: ${missingIps.join(', ')}`);
    } else if (missingMdns) {
      regenerateServerCerts(`brak nazwy mDNS ${mdnsHost} w SAN`);
    } else if (daysLeft < CERT_RENEW_THRESHOLD_DAYS) {
      regenerateServerCerts(`certyfikat wygasa za ${Math.floor(daysLeft)} dni`);
    }
  }

  const key = fs.readFileSync(keyPath);
  const cert = fs.readFileSync(crtPath);
  const caCer = fs.readFileSync(caCerPath);
  const caMobileConfig = fs.readFileSync(caMobileConfigPath);
  const x509 = new crypto.X509Certificate(cert);

  return {
    key,
    cert,
    caCer,
    caMobileConfig,
    meta: {
      subject: x509.subject,
      issuer: x509.issuer,
      validFrom: x509.validFrom,
      validTo: x509.validTo,
      subjectAltName: x509.subjectAltName,
    },
  };
}

function checkWindowsNetworkAndFirewall() {
  if (process.platform !== 'win32') return { ok: true, warnings: [] };
  const warnings = [];
  try {
    const psCmd = [
      '$p = Get-NetConnectionProfile | Where-Object { $_.IPv4Connectivity -ne "Disconnected" } | ForEach-Object { @{ Name = $_.Name; InterfaceAlias = $_.InterfaceAlias; NetworkCategory = $_.NetworkCategory.ToString() } };',
      '$r = Get-NetFirewallRule -DisplayName "*PhoneCam*" -ErrorAction SilentlyContinue | ForEach-Object { @{ DisplayName = $_.DisplayName; Enabled = $_.Enabled.ToString(); Profile = $_.Profile.ToString(); Action = $_.Action.ToString() } };',
      '@{ profiles = @($p); rules = @($r) } | ConvertTo-Json -Depth 4 -Compress',
    ].join(' ');
    const out = execFileSync('powershell.exe', ['-NoProfile', '-Command', psCmd], {
      encoding: 'utf8',
      timeout: 5000,
    }).trim();
    const info = JSON.parse(out || '{}');
    const profiles = Array.isArray(info.profiles) ? info.profiles : info.profiles ? [info.profiles] : [];
    const rules = Array.isArray(info.rules) ? info.rules : info.rules ? [info.rules] : [];

    const publicProfiles = profiles.filter((p) => p && p.NetworkCategory === 'Public');
    if (publicProfiles.length > 0) {
      warnings.push(
        `Profil sieci "${publicProfiles.map((p) => p.InterfaceAlias).join(', ')}" to PUBLIC — Windows Firewall moze blokowac polaczenia z iPhone'a.`
      );
    }

    const activeRules = rules.filter((r) => r && (r.Enabled === true || r.Enabled === 'True' || r.Enabled === 1));
    if (activeRules.length === 0) {
      warnings.push(
        `Brak reguly Windows Firewall dla portow TCP ${HTTPS_PORT}/${SETUP_HTTP_PORT}.`
      );
    }

    return { ok: warnings.length === 0, warnings, profiles, rules };
  } catch {
    return { ok: true, warnings: [] };
  }
}

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
};

function sendStatic(req, res, certMeta, primaryIp, mdnsHost, firewallStatus) {
  const urlPath = (req.url || '/').split('?')[0];

  if (urlPath === '/health') {
    const body = JSON.stringify(
      {
        status: 'ok',
        stage: 'stage1-https-camera-spike',
        httpsPort: HTTPS_PORT,
        host: primaryIp,
        mdnsHost,
        hostname: os.hostname(),
        firewallOk: firewallStatus.ok,
        firewallWarnings: firewallStatus.warnings,
        certificate: {
          validFrom: certMeta.validFrom,
          validTo: certMeta.validTo,
          subjectAltName: certMeta.subjectAltName,
        },
      },
      null,
      2
    );
    res.writeHead(200, {
      'Content-Type': 'application/json; charset=utf-8',
      'Cache-Control': 'no-store',
    });
    res.end(body);
    return;
  }

  const safePath = urlPath === '/' ? 'index.html' : urlPath.replace(/^\/+/, '');
  const resolved = path.resolve(publicDir, safePath);
  if (!resolved.startsWith(publicDir) || !fs.existsSync(resolved) || fs.statSync(resolved).isDirectory()) {
    res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
    res.end('404 Not Found');
    return;
  }

  const ext = path.extname(resolved);
  res.writeHead(200, {
    'Content-Type': MIME_TYPES[ext] || 'application/octet-stream',
    'Cache-Control': 'no-store',
    'X-Content-Type-Options': 'nosniff',
  });
  fs.createReadStream(resolved).pipe(res);
}

function renderCaSetupHtml(primaryIp, mdnsHost) {
  const mdnsHttpsUrl = `https://${mdnsHost}:${HTTPS_PORT}/`;
  const ipHttpsUrl = `https://${primaryIp}:${HTTPS_PORT}/`;
  return `<!doctype html>
<html lang="pl">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>PhoneCam — Konfiguracja certyfikatu CA (iPhone)</title>
  <style>
    body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; background: #0f172a; color: #f8fafc; margin: 0; padding: 20px; line-height: 1.5; }
    .card { max-width: 560px; margin: 0 auto; background: #1e293b; border: 1px solid #334155; border-radius: 14px; padding: 20px; }
    h1 { margin-top: 0; font-size: 1.35rem; }
    ol { padding-left: 20px; }
    li { margin-bottom: 12px; }
    a.btn { display: block; text-align: center; padding: 14px 16px; border-radius: 10px; text-decoration: none; font-weight: 600; margin: 10px 0; }
    a.primary { background: #2563eb; color: #ffffff; }
    a.secondary { background: #0f766e; color: #ffffff; }
    a.ghost { background: #0f172a; border: 1px solid #475569; color: #cbd5e1; font-size: 0.9rem; padding: 10px 14px; }
    .note { background: #0f172a; border-left: 4px solid #38bdf8; padding: 12px; border-radius: 6px; font-size: 0.9rem; color: #cbd5e1; }
    code { background: #0f172a; padding: 2px 6px; border-radius: 4px; color: #7dd3fc; }
  </style>
</head>
<body>
  <div class="card">
    <h1>PhoneCam — Jednorazowe zaufanie certyfikatowi CA</h1>
    <p>Safari wymaga zaufanego połączenia HTTPS, aby udostępnić kamerę iPhone'a. Nie ignoruj ostrzeżeń certyfikatu — zainstaluj lokalny profil PhoneCam:</p>
    <ol>
      <li>Pobierz profil konfiguracji iOS w <strong>Safari</strong>:
        <a class="btn primary" href="/ca.mobileconfig">1. Pobierz profil PhoneCam (.mobileconfig — zalecane)</a>
        <a class="btn ghost" href="/ca.cer">Alternatywnie: surowy certyfikat (.cer)</a>
      </li>
      <li>Zatwierdź komunikat Safari („Czy chcesz pozwolić na pobranie profilu konfiguracji?” → <strong>Pozwól</strong> → <strong>Zamknij</strong>).</li>
      <li>Otwórz <strong>Ustawienia</strong> na iPhonie → <strong>Pobrano profil</strong> → <strong>PhoneCam — Lokalny HTTPS (LAN)</strong> → <strong>Zainstaluj</strong>.</li>
      <li>Włącz pełne zaufanie: <strong>Ustawienia → Ogólne → To urządzenie → Zaufanie certyfikatom</strong> → włącz przełącznik przy <strong>PhoneCam Local Root CA</strong>.</li>
      <li>Otwórz właściwą stronę kamery HTTPS (stały adres mDNS odporny na zmianę IP):
        <a class="btn secondary" href="${mdnsHttpsUrl}">2. Otwórz PhoneCam (HTTPS — ${mdnsHost})</a>
        <a class="btn ghost" href="${ipHttpsUrl}">Zapasowy adres IP: ${ipHttpsUrl}</a>
      </li>
    </ol>
    <div class="note">
      Dzięki nazwie <code>${mdnsHost}</code> (mDNS) i automatycznemu odnawianiu certyfikatu serwera pod tym samym Root CA, nie musisz powtarzać instalacji nawet jeśli router zmieni lokalne IP komputera.
    </div>
  </div>
</body>
</html>`;
}

async function renderPcDashboardHtml(primaryIp, mdnsHost, firewallStatus) {
  const setupMdnsUrl = `http://${mdnsHost}:${SETUP_HTTP_PORT}/`;
  const setupIpUrl = `http://${primaryIp}:${SETUP_HTTP_PORT}/`;
  const cameraMdnsUrl = `https://${mdnsHost}:${HTTPS_PORT}/`;
  const cameraIpUrl = `https://${primaryIp}:${HTTPS_PORT}/`;

  const [qrSetup, qrCamera] = await Promise.all([
    QRCode.toString(setupIpUrl, { type: 'svg', margin: 2, width: 220 }),
    QRCode.toString(cameraMdnsUrl, { type: 'svg', margin: 2, width: 220 }),
  ]);

  const warningHtml = firewallStatus.ok
    ? `<div class="banner ok">Sieć i zapora Windows: skonfigurowane poprawnie.</div>`
    : `<div class="banner warn"><strong>Wymagana konfiguracja Windows Firewall / sieci:</strong><ul>${firewallStatus.warnings
        .map((w) => `<li>${w}</li>`)
        .join('')}</ul>Uruchom raz w PowerShell:<br><code>.\\scripts\\setup-network-firewall.ps1</code></div>`;

  return `<!doctype html>
<html lang="pl">
<head>
  <meta charset="utf-8" />
  <title>PhoneCam — Panel parowania PC (Etap 1)</title>
  <style>
    body { font-family: "Segoe UI", system-ui, sans-serif; background: #0b1120; color: #f8fafc; margin: 0; padding: 28px; }
    .wrap { max-width: 860px; margin: 0 auto; }
    h1 { margin-top: 0; }
    .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; margin-top: 20px; }
    .card { background: #111c33; border: 1px solid #24324d; border-radius: 14px; padding: 20px; text-align: center; }
    .qr { background: #ffffff; display: inline-block; padding: 10px; border-radius: 10px; margin: 12px 0; }
    .qr svg { display: block; width: 210px; height: 210px; }
    code { background: #020617; color: #7dd3fc; padding: 3px 7px; border-radius: 5px; display: inline-block; margin-top: 4px; word-break: break-all; }
    .banner { padding: 14px 16px; border-radius: 10px; margin-bottom: 16px; line-height: 1.5; }
    .ok { background: #052e16; border: 1px solid #16a34a; color: #dcfce7; }
    .warn { background: #451a03; border: 1px solid #d97706; color: #fef3c7; }
    .sub { color: #94a3b8; font-size: 0.9rem; }
  </style>
</head>
<body>
  <div class="wrap">
    <h1>PhoneCam — Etap 1 (Kody QR dla iPhone'a)</h1>
    ${warningHtml}
    <div class="grid">
      <div class="card">
        <h2>Krok 1 (jednorazowo): Certyfikat CA</h2>
        <p class="sub">Zeskanuj aparatem iPhone'a, zainstaluj profil <code>.mobileconfig</code> i włącz zaufanie w Ustawieniach.</p>
        <div class="qr">${qrSetup}</div>
        <div><code>${setupIpUrl}</code></div>
        <div class="sub" style="margin-top:6px;">lub mDNS: <code>${setupMdnsUrl}</code></div>
      </div>
      <div class="card">
        <h2>Krok 2: Test kamery HTTPS</h2>
        <p class="sub">Zeskanuj po włączeniu zaufania CA. Używa stałej nazwy mDNS (odpornej na zmianę IP DHCP).</p>
        <div class="qr">${qrCamera}</div>
        <div><code>${cameraMdnsUrl}</code></div>
        <div class="sub" style="margin-top:6px;">zapasowo po IP: <code>${cameraIpUrl}</code></div>
      </div>
    </div>
  </div>
</body>
</html>`;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const detected = detectLanIps();
  const primaryIp = args.host || detected[0]?.address || '127.0.0.1';
  const mdnsHost = `${os.hostname()}.local`;

  const certs = ensureAndLoadCertificates(detected, mdnsHost);
  const firewallStatus = checkWindowsNetworkAndFirewall();

  const bindHosts = Array.from(new Set([primaryIp, '127.0.0.1']));
  const httpsServers = [];
  const httpServers = [];

  for (const host of bindHosts) {
    const srv = https.createServer({ key: certs.key, cert: certs.cert }, (req, res) => {
      console.log(`[HTTPS] ${req.socket.remoteAddress} -> ${req.method} ${req.url}`);
      sendStatic(req, res, certs.meta, primaryIp, mdnsHost, firewallStatus);
    });

    srv.listen(HTTPS_PORT, host, () => {
      console.log(`[OK] HTTPS nasluchuje na: https://${host}:${HTTPS_PORT}/`);
    });
    httpsServers.push(srv);

    const setupSrv = http.createServer(async (req, res) => {
      const urlPath = (req.url || '/').split('?')[0];
      console.log(`[SETUP] ${req.socket.remoteAddress} -> ${req.method} ${urlPath}`);
      if (urlPath === '/ca.mobileconfig') {
        res.writeHead(200, {
          'Content-Type': 'application/x-apple-aspen-config',
          'Content-Disposition': 'attachment; filename="phonecam-root-ca.mobileconfig"',
          'Cache-Control': 'no-store',
        });
        res.end(certs.caMobileConfig);
        return;
      }
      if (urlPath === '/ca.cer') {
        res.writeHead(200, {
          'Content-Type': 'application/x-x509-ca-cert',
          'Content-Disposition': 'attachment; filename="phonecam-root-ca.cer"',
          'Cache-Control': 'no-store',
        });
        res.end(certs.caCer);
        return;
      }
      if (urlPath === '/pc') {
        const html = await renderPcDashboardHtml(primaryIp, mdnsHost, firewallStatus);
        res.writeHead(200, {
          'Content-Type': 'text/html; charset=utf-8',
          'Cache-Control': 'no-store',
        });
        res.end(html);
        return;
      }
      res.writeHead(200, {
        'Content-Type': 'text/html; charset=utf-8',
        'Cache-Control': 'no-store',
      });
      res.end(renderCaSetupHtml(primaryIp, mdnsHost));
    });

    setupSrv.listen(SETUP_HTTP_PORT, host, () => {
      console.log(`[OK] Setup CA / QR nasluchuje na: http://${host}:${SETUP_HTTP_PORT}/`);
    });
    httpServers.push(setupSrv);
  }

  console.log('\n=== PhoneCam Etap 1 — Spike HTTPS + kamera iPhone ===');
  console.log(`Wykryte interfejsy LAN: ${detected.map((d) => `${d.name}=${d.address}`).join(', ') || 'brak'}`);
  console.log(`Adres mDNS (staly):     https://${mdnsHost}:${HTTPS_PORT}/`);
  console.log(`Adres IP (zapasowy):    https://${primaryIp}:${HTTPS_PORT}/`);
  console.log(`Panel QR w przegladarce PC: http://127.0.0.1:${SETUP_HTTP_PORT}/pc`);
  console.log(`Certyfikat wazny do:    ${certs.meta.validTo}`);

  if (!firewallStatus.ok) {
    console.log('\n[UWAGA — WINDOWS FIREWALL / PROFIL SIECI]');
    for (const w of firewallStatus.warnings) {
      console.log(`  ! ${w}`);
    }
    console.log('  Napraw jednym poleceniem: .\\scripts\\setup-network-firewall.ps1');
  } else {
    console.log('\n[OK] Siec prywatna i regula Windows Firewall aktywne.');
  }

  const setupUrl = `http://${primaryIp}:${SETUP_HTTP_PORT}/`;
  const cameraUrl = `https://${mdnsHost}:${HTTPS_PORT}/`;

  const qrSetupTerm = await QRCode.toString(setupUrl, { type: 'terminal', small: true });
  const qrCameraTerm = await QRCode.toString(cameraUrl, { type: 'terminal', small: true });

  console.log(`\n--- QR KROK 1 (jednorazowa instalacja CA): ${setupUrl} ---`);
  console.log(qrSetupTerm);
  console.log(`--- QR KROK 2 (strona kamery HTTPS mDNS): ${cameraUrl} ---`);
  console.log(qrCameraTerm);
  console.log('Zatrzymanie serwera: Ctrl+C\n');

  const shutdown = () => {
    console.log('\nZamykanie serwerow...');
    for (const s of [...httpsServers, ...httpServers]) s.close();
    process.exit(0);
  };
  process.on('SIGINT', shutdown);
  process.on('SIGTERM', shutdown);
}

main().catch((err) => {
  console.error('[BLAD KRYTYCZNY]', err);
  process.exit(1);
});

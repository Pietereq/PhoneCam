let state = null;
let qrMode = 'pair'; // 'pair' | 'ca'
let receiverLoadedToken = null;
let localPreviewManuallyResumed = false;
let localEffects = {
  mirror: false,
  rotation: 0,
  zoom: 1.0,
  fill_crop: true,
  aspect_mode: '16:9',
  pan_x: 0,
  pan_y: 0,
  brightness: 100,
  contrast: 100,
  saturation: 100,
  warmth: 0,
  gamma: 100,
  sharpen: 0,
  vignette: 0,
  portrait_blur: 0,
  grid_overlay: false,
  use_custom_brb: false,
  preset: 'natural',
  privacy_mode: false,
  freeze_frame: false,
};
let effectsHydrated = false;
let themeHydrated = false;
let langHydrated = false;
let wizardPrompted = false;
let currentLang = 'pl';
let effectsSaveTimer = null;
const fpsHistory = [];
let detectedUsbIp = null;
let hotkeysHydrated = false;
let draftHotkeys = { privacy: 'Ctrl+Alt+P', freeze: 'Ctrl+Alt+F', snapshot: 'Ctrl+Alt+S' };
let recordingHotkeyField = null; // 'privacy' | 'freeze' | 'snapshot' | null

const I18N = {
  pl: {
    tab_monitor: 'Podgląd',
    tab_network: 'Sieć i Firewall',
    tab_obs: 'Kamera Win i OBS',
    btn_wizard: 'Kreator',
    btn_updates: 'Aktualizacje',
    lbl_pan_x: 'Pan X',
    lbl_pan_y: 'Pan Y',
    lbl_brightness: 'Jasność',
    lbl_contrast: 'Kontrast',
    lbl_saturation: 'Nasycenie',
    lbl_warmth: 'Temperatura',
    lbl_gamma: 'Ekspozycja',
    lbl_sharpen: 'Ostrość',
    lbl_vignette: 'Winieta',
    lbl_blur: 'Blur tła',
    btn_save_preset: 'Zapisz preset',
    hk_title: 'Globalne skróty klawiszowe Windows',
    hk_sub: 'Kliknij przycisk skrótu, wciśnij dowolny klawisz lub kombinację na klawiaturze (np. F9, Ctrl+Shift+B, Numpad1), a potem kliknij „Zapisz skróty”.',
    chk_title: 'Checklista połączenia i diagnostyka (1-klik per funkcja)',
    chk_sub: 'Sprawdź każdy krok po kolei jednym kliknięciem — od razu zobaczysz, czy blokuje zapora, VPN, router czy certyfikat CA na telefonie.',
    trusted_title: 'Zaufane urządzenia iPhone (1-klik PWA bez QR)',
    set_pause_obs: 'Wstrzymaj podgląd w oknie, gdy OBS jest aktywny',
    set_tray: 'Minimalizuj do zasobnika (System Tray) przy zamknięciu okna',
    set_startup: 'Uruchamiaj PhoneCam automatycznie z Windows',
    set_quit: 'Zamknij całkowicie aplikację i proces w tle',
    btn_quit: 'Zakończ PhoneCam',
    wiz_title: 'Kreator pierwszego uruchomienia PhoneCam v1.1',
    wiz_sub: '3 szybkie kroki, aby uruchomić bezprzewodową kamerę iPhone w Windows 11.',
    wiz_s1_title: 'Sieć lokalna i zapora Windows',
    wiz_s1_btn: 'Napraw sieć i zaporę (UAC)',
    wiz_s1_open: 'Otwórz Ustawienia sieci',
    wiz_s2_title: 'Jednorazowy certyfikat HTTPS na iPhonie',
    wiz_s2_desc: "Zeskanuj QR aparatem iPhone'a, zainstaluj profil .mobileconfig, a następnie włącz zaufanie w: Ustawienia → Ogólne → To urządzenie → Zaufanie certyfikatom.",
    wiz_s3_title: 'Połącz kamerę iPhone i używaj w Discordzie / Zoomie',
    wiz_s3_desc: 'Zeskanuj kod QR poniżej w Safari, kliknij „Uruchom kamerę” i wybierz kamerę PhoneCam w swojej aplikacji.',
    wiz_done: 'Gotowe — przejdź do aplikacji',
  },
  en: {
    tab_monitor: 'Monitor',
    tab_network: 'Network & Firewall',
    tab_obs: 'Win Cam & OBS',
    btn_wizard: 'Setup Wizard',
    btn_updates: 'Updates',
    lbl_pan_x: 'Pan X',
    lbl_pan_y: 'Pan Y',
    lbl_brightness: 'Brightness',
    lbl_contrast: 'Contrast',
    lbl_saturation: 'Saturation',
    lbl_warmth: 'Warmth',
    lbl_gamma: 'Exposure',
    lbl_sharpen: 'Sharpen',
    lbl_vignette: 'Vignette',
    lbl_blur: 'Bg Blur',
    btn_save_preset: 'Save Preset',
    hk_title: 'Global Windows Keyboard Shortcuts',
    hk_sub: 'Click a keybind button, press any key or combo on your keyboard (e.g. F9, Ctrl+Shift+B, Numpad1), then click Save Shortcuts.',
    chk_title: 'Connection Checklist & 1-Click Diagnostics',
    chk_sub: 'Verify and fix every requirement step by step to pinpoint Firewall, VPN, Router, or CA certificate issues.',
    trusted_title: 'Trusted iPhone Devices (1-Tap PWA without QR)',
    set_pause_obs: 'Pause window preview when OBS is active',
    set_tray: 'Minimize to System Tray when closing window',
    set_startup: 'Launch PhoneCam automatically with Windows',
    set_quit: 'Quit PhoneCam completely (stop background server)',
    btn_quit: 'Quit PhoneCam',
    wiz_title: 'PhoneCam v1.1 First-Run Setup Wizard',
    wiz_sub: '3 quick steps to start your wireless iPhone camera on Windows 11.',
    wiz_s1_title: 'Local Network & Windows Firewall',
    wiz_s1_btn: 'Fix Network & Firewall (UAC)',
    wiz_s1_open: 'Open Windows Network Settings',
    wiz_s2_title: 'One-Time HTTPS CA Certificate on iPhone',
    wiz_s2_desc: 'Scan this QR with iPhone Camera, install the .mobileconfig profile, then enable full trust in: Settings → General → About → Certificate Trust Settings.',
    wiz_s3_title: 'Connect iPhone Camera & Use in Discord / Zoom',
    wiz_s3_desc: 'Scan the QR below in Safari, tap Start Camera, and select PhoneCam in your desktop app.',
    wiz_done: 'Done — Open PhoneCam',
  },
};

function applyLanguage(lang) {
  currentLang = lang === 'en' ? 'en' : 'pl';
  $('langPl').classList.toggle('active', currentLang === 'pl');
  $('langEn').classList.toggle('active', currentLang === 'en');
  const dict = I18N[currentLang];
  for (const el of document.querySelectorAll('[data-i18n]')) {
    const k = el.getAttribute('data-i18n');
    if (dict[k]) el.textContent = dict[k];
  }
}

function applyTheme(themeName) {
  const valid = ['graphite', 'oled', 'daylight', 'nord', 'amber'];
  const chosen = valid.includes(themeName) ? themeName : 'graphite';
  document.documentElement.setAttribute('data-theme', chosen);
  const sel = $('themeSelect');
  if (sel && sel.value !== chosen) sel.value = chosen;
}
let receiverTelemetry = {
  state: 'disconnected',
  width: 0,
  height: 0,
  fps: 0,
  bitrateMbps: 0,
  iceState: '—',
  candidateType: '—',
};
let toastTimer = null;

const $ = (id) => document.getElementById(id);

function showToast(msg, duration = 3400) {
  const el = $('toast');
  el.textContent = msg;
  el.classList.remove('hidden');
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add('hidden'), duration);
}

async function api(path, options = {}) {
  const res = await fetch(path, {
    headers: { 'Content-Type': 'application/json', ...(options.headers || {}) },
    ...options,
  });
  const text = await res.text();
  let data = null;
  try { data = JSON.parse(text); } catch { data = text; }
  if (!res.ok) {
    throw new Error(data?.error || data?.message || `HTTP ${res.status}`);
  }
  return data;
}

function switchTab(tabName) {
  for (const btn of document.querySelectorAll('.tab')) {
    btn.classList.toggle('active', btn.dataset.tab === tabName);
  }
  for (const view of document.querySelectorAll('.view')) {
    view.classList.toggle('hidden', view.id !== `tab-${tabName}`);
  }
  if (tabName === 'obs') {
    refreshLogs();
  }
}

function formatCountdown(secs) {
  const s = Math.max(0, Number(secs) || 0);
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${m}:${String(rem).padStart(2, '0')}`;
}

function syncReceiverFrame() {
  if (!state) return;
  const frame = $('receiverFrame');
  const pausedCover = $('previewPausedCover');
  const stoppedCover = $('serverStoppedCover');

  if (!state.https_running) {
    stoppedCover.classList.remove('hidden');
    pausedCover.classList.add('hidden');
    if (frame.src !== 'about:blank') frame.src = 'about:blank';
    receiverLoadedToken = null;
    return;
  }
  stoppedCover.classList.add('hidden');

  const shouldPauseForObs =
    state.config.pause_desktop_preview_when_obs_active &&
    state.signaling.obs_connected &&
    !localPreviewManuallyResumed;

  if (shouldPauseForObs) {
    pausedCover.classList.remove('hidden');
    if (frame.src !== 'about:blank') frame.src = 'about:blank';
    receiverLoadedToken = null;
    return;
  }
  pausedCover.classList.add('hidden');

  if (receiverLoadedToken !== state.receiver_token) {
    receiverLoadedToken = state.receiver_token;
    const vcamFlag = state.config.virtual_camera_enabled ? '1' : '0';
    frame.src = `/receiver?mode=desktop&vcam=${vcamFlag}&token=${encodeURIComponent(state.receiver_token)}`;
  } else if (frame.contentWindow) {
    frame.contentWindow.postMessage(
      { type: 'set-vcam', enabled: Boolean(state.config.virtual_camera_enabled) },
      '*'
    );
    frame.contentWindow.postMessage(
      { type: 'set-fps-mode', fps_mode: state.signaling.fps_mode },
      '*'
    );
    frame.contentWindow.postMessage(
      { type: 'set-effects', effects: localEffects },
      '*'
    );
  }
}

function renderSparkline() {
  const poly = $('fpsSparkPath');
  if (!poly) return;
  if (fpsHistory.length < 2) {
    poly.setAttribute('points', '0,24 120,24');
    return;
  }
  const maxFps = Math.max(60, ...fpsHistory);
  const stepX = 120 / (fpsHistory.length - 1);
  const pts = fpsHistory
    .map((v, i) => {
      const x = (i * stepX).toFixed(1);
      const y = (24 - Math.min(22, (v / maxFps) * 22)).toFixed(1);
      return `${x},${y}`;
    })
    .join(' ');
  poly.setAttribute('points', pts);
}

function renderTelemetry() {
  const pStats = state?.signaling?.phone_stats;
  const connected = Boolean(state?.signaling?.phone_connected);

  if (!connected) {
    $('mRes').textContent = '—';
    $('mFps').textContent = '—';
    $('mBitrate').textContent = '—';
    $('mTransport').textContent = 'Rozłączono';
    $('streamWarning').classList.add('hidden');
    fpsHistory.length = 0;
    renderSparkline();
    return;
  }

  const w = receiverTelemetry.width || pStats?.width || 0;
  const h = receiverTelemetry.height || pStats?.height || 0;
  const fps = receiverTelemetry.fps || pStats?.fps || 0;
  const dropped = receiverTelemetry.framesDropped || 0;
  const codec = receiverTelemetry.codec && receiverTelemetry.codec !== '—' ? ` · ${receiverTelemetry.codec}` : '';
  const rtt = typeof receiverTelemetry.rttMs === 'number' ? ` · ${receiverTelemetry.rttMs} ms` : '';

  $('mRes').textContent = w && h ? `${w}×${h}` : 'Negocjacja...';
  $('mFps').textContent = fps ? `${Number(fps).toFixed(1)} FPS${dropped > 0 ? ` (${dropped} drop)` : ''}` : '—';
  $('mBitrate').textContent =
    receiverTelemetry.bitrateMbps > 0 ? `${receiverTelemetry.bitrateMbps.toFixed(2)} Mbps${codec}` : (codec ? codec.slice(3) : '—');
  $('mTransport').textContent =
    receiverTelemetry.candidateType !== '—'
      ? `${receiverTelemetry.candidateType}${rtt}`
      : `ICE: ${receiverTelemetry.iceState}`;

  if (fps > 0) {
    fpsHistory.push(Number(fps));
    if (fpsHistory.length > 30) fpsHistory.shift();
    renderSparkline();
  }

  if (pStats?.warning) {
    $('streamWarning').textContent = pStats.warning;
    $('streamWarning').classList.remove('hidden');
  } else {
    $('streamWarning').classList.add('hidden');
  }
}

function renderQrSection() {
  if (!state) return;
  const isPair = qrMode === 'pair';
  $('qrModePair').classList.toggle('active', isPair);
  $('qrModeCa').classList.toggle('active', !isPair);
  $('pairMetaBox').classList.toggle('hidden', !isPair);

  if (isPair) {
    $('qrHint').textContent =
      'Zeskanuj aparatem iPhone\'a, aby otworzyć stronę kamery po HTTPS (bezpośrednie IP LAN) z wpisanym kodem parowania.';
    $('qrContainer').innerHTML = state.qr.pair_svg;
    $('qrUrlInput').value = state.urls.phone_ip_url;
    $('fallbackUrlText').textContent = state.urls.phone_mdns_url;
    $('pairCodeVal').textContent = state.signaling.pairing_code;
    $('pairCountdown').textContent = formatCountdown(state.signaling.pairing_expires_in_secs);
  } else {
    $('qrHint').textContent =
      'Krok jednorazowy na nowym iPhonie: zeskanuj, zainstaluj profil .mobileconfig i włącz zaufanie CA w Ustawieniach iOS.';
    $('qrContainer').innerHTML = state.qr.ca_svg;
    $('qrUrlInput').value = state.urls.ca_setup_ip_url;
    $('fallbackUrlText').textContent = state.urls.ca_setup_mdns_url;
  }
}

function renderNetworkSection() {
  if (!state) return;
  const net = state.network;
  const hasWarnings = net.warnings && net.warnings.length > 0;
  $('networkAlertDot').classList.toggle('hidden', !hasWarnings);

  // Quick readiness badges on Monitor tab
  const primaryProfile = net.profiles[0];
  const profBadge = $('quickProfileBadge');
  if (primaryProfile) {
    const isPriv = primaryProfile.category === 'Private';
    profBadge.textContent = isPriv ? `Prywatna (${primaryProfile.interface_alias})` : `Publiczna (${primaryProfile.interface_alias})`;
    profBadge.className = `status-tag ${isPriv ? 'ok' : 'warn'}`;
  } else {
    profBadge.textContent = 'Nie wykryto';
    profBadge.className = 'status-tag err';
  }

  const fwBadge = $('quickFirewallBadge');
  fwBadge.textContent = net.firewall.rule_enabled ? `Aktywna (${net.firewall.profile})` : 'Wyłączona';
  fwBadge.className = `status-tag ${net.firewall.rule_enabled ? 'ok' : 'warn'}`;

  const mdnsBadge = $('quickMdnsBadge');
  mdnsBadge.textContent = net.mdns_host;
  mdnsBadge.className = `status-tag ${net.mdns_allowed ? 'ok' : 'warn'}`;

  // Full Network & Firewall tab
  const banner = $('networkBanner');
  if (hasWarnings) {
    banner.textContent = net.warnings.join(' ');
    banner.classList.remove('hidden');
  } else {
    banner.classList.add('hidden');
  }

  $('toggleFirewall').checked = Boolean(net.firewall.rule_enabled);
  $('toggleAllowPublicFw').checked = (net.firewall.profile || '').includes('Public');
  $('fwDesc').textContent = net.firewall.rule_enabled
    ? `Aktywna reguła TCP ${net.firewall.ports} (tylko podsieć lokalna, profil: ${net.firewall.profile}).`
    : `Brak aktywnej reguły TCP ${net.firewall.ports}. Włącz przełącznik, aby zezwolić na połączenie z iPhone'a.`;

  const profilesHost = $('profilesList');
  profilesHost.innerHTML = '';
  for (const p of net.profiles) {
    const isPriv = p.category === 'Private';
    const row = document.createElement('div');
    row.className = 'setting-row';
    row.innerHTML = `
      <div class="setting-info">
        <div class="setting-title">Sieć prywatna dla „${p.interface_alias}” (${p.name})</div>
        <div class="setting-desc">Aktualny profil Windows: <strong>${p.category}</strong>. Profil Private jest zalecany dla komunikacji LAN.</div>
      </div>
      <label class="switch">
        <input type="checkbox" ${isPriv ? 'checked' : ''} data-if-index="${p.interface_index}" />
        <span class="slider"></span>
      </label>
    `;
    const input = row.querySelector('input');
    input.addEventListener('change', async () => {
      input.disabled = true;
      showToast('Potwierdź okno Windows UAC, aby zmienić profil sieci...');
      try {
        await api('/api/network/profile', {
          method: 'POST',
          body: JSON.stringify({ interface_index: p.interface_index, private: input.checked }),
        });
        showToast(`Zmieniono profil sieci na ${input.checked ? 'Prywatny' : 'Publiczny'}.`);
      } catch (err) {
        showToast(`Nie zmieniono profilu: ${err.message}`);
      } finally {
        input.disabled = false;
        await refreshState(true);
      }
    });
    profilesHost.appendChild(row);
  }

  // LAN interface selector
  $('netMdnsHost').textContent = net.mdns_host;
  const sel = $('selectInterface');
  const currentVal = state.active_lan_ip;
  sel.innerHTML = '';
  if (net.interfaces.length === 0) {
    const opt = document.createElement('option');
    opt.value = '127.0.0.1';
    opt.textContent = 'Brak karty LAN (127.0.0.1)';
    sel.appendChild(opt);
  } else {
    for (const iface of net.interfaces) {
      const opt = document.createElement('option');
      opt.value = iface.ip;
      const tag = iface.is_usb_tethering
        ? '[USB Apple] '
        : iface.is_virtual
          ? '[Wirtualna/VPN] '
          : iface.has_default_gateway
            ? '[LAN Router] '
            : '';
      opt.textContent = `${tag}${iface.alias} — ${iface.ip}`;
      opt.selected = iface.ip === currentVal;
      sel.appendChild(opt);
    }
  }

  // USB Apple Ethernet detection banner (ultra-low latency wired mode!)
  const usbIface = (net.interfaces || []).find((i) => i.is_usb_tethering);
  if (usbIface && usbIface.ip !== currentVal) {
    detectedUsbIp = usbIface.ip;
    $('usbBannerLabel').textContent = `Wykryto połączenie po kablu USB Apple (${usbIface.alias}: ${usbIface.ip}) — ultra-niskie opóźnienie`;
    $('usbBanner').classList.remove('hidden');
  } else {
    detectedUsbIp = null;
    $('usbBanner').classList.add('hidden');
  }

  // Trusted iPhone devices (1-tap PWA without QR)
  const trustedHost = $('trustedDevicesList');
  if (trustedHost) {
    const devs = state.config.trusted_devices || [];
    trustedHost.innerHTML = '';
    if (devs.length === 0) {
      const emp = document.createElement('div');
      emp.className = 'trusted-empty';
      emp.textContent = 'Brak zapamiętanych urządzeń. Podczas skanowania QR zaznacz na iPhonie „Zapamiętaj ten iPhone”.';
      trustedHost.appendChild(emp);
    } else {
      for (const dev of devs) {
        const row = document.createElement('div');
        row.className = 'setting-row';
        row.innerHTML = `
          <div class="setting-info">
            <div class="setting-title">${dev.label}</div>
            <div class="setting-desc">ID: <code>${dev.id}</code> · Token SHA-256: <code>${(dev.token_hash || '').slice(0, 14)}…</code></div>
          </div>
          <button type="button" class="btn btn-sm btn-danger">Odwołaj</button>
        `;
        row.querySelector('button').addEventListener('click', async () => {
          await api('/api/trusted/revoke', { method: 'POST', body: JSON.stringify({ id: dev.id }) });
          await refreshState(false);
          showToast(`Odwołano zaufane urządzenie „${dev.label}”.`);
        });
        trustedHost.appendChild(row);
      }
    }
  }

  $('toggleAutoStart').checked = Boolean(state.config.auto_start_server);
  $('togglePauseOnObs').checked = Boolean(state.config.pause_desktop_preview_when_obs_active);
  $('toggleMinimizeTray').checked = Boolean(state.config.minimize_to_tray);
  $('toggleStartup').checked = Boolean(state.config.launch_at_startup);

  // Sync wizard modal status, live CA onboarding detector & QR codes
  $('wizNetStatus').textContent = hasWarnings
    ? net.warnings.join(' ')
    : (currentLang === 'en' ? 'Network & Firewall are ready!' : 'Sieć prywatna i reguła zapory są gotowe!');
  if (state.onboarding) {
    const dl = Boolean(state.onboarding.ca_profile_downloaded);
    const tlsOk = Boolean(state.onboarding.https_phone_verified);
    const dlEl = $('wizCaDlBadge');
    const tlsEl = $('wizHttpsBadge');
    if (dlEl) {
      dlEl.textContent = dl ? '1. Profil .mobileconfig pobrany! Włącz zaufanie w Ustawieniach iOS' : '1. Pobieranie profilu: oczekuje';
      dlEl.className = `status-tag ${dl ? 'ok' : ''}`;
    }
    if (tlsEl) {
      tlsEl.textContent = tlsOk ? '2. Zaufanie TLS (HTTPS): ZWERYFIKOWANE!' : '2. Zaufanie TLS (HTTPS): oczekuje';
      tlsEl.className = `status-tag ${tlsOk ? 'ok' : (dl ? 'warn' : '')}`;
    }
  }
  $('wizCaQr').innerHTML = state.qr.ca_svg;
  $('wizCaUrl').textContent = state.urls.ca_setup_ip_url;
  $('wizPairQr').innerHTML = state.qr.pair_svg;
  $('wizPairUrl').textContent = state.urls.phone_ip_url;

  // Cert details
  $('certValidTo').textContent = state.certificate.valid_to;
  $('certSan').textContent = [...state.certificate.san_hosts, ...state.certificate.san_ips].join(', ');
  $('certFp').textContent = state.certificate.ca_fingerprint_sha256;

  renderDiagnosticChecklist();
}

function getChecklistItems() {
  if (!state) return [];
  const net = state.network || {};
  const diag = state.diagnostics || {};
  const vc = state.virtual_camera || {};
  const sig = state.signaling || {};
  const ifaces = net.interfaces || [];
  const activeIface = ifaces.find((i) => i.ip === state.active_lan_ip) || ifaces[0];
  const bestPhysical = ifaces.find((i) => i.has_default_gateway && !i.is_virtual) || ifaces.find((i) => !i.is_virtual);
  const publicProfiles = (net.profiles || []).filter((p) => p.category === 'Public');
  const thirdPartyFw = net.third_party_firewalls || [];
  const vpns = net.active_vpn_adapters || [];

  // 1. Server & local port probes
  const serverOk = Boolean(state.https_running && diag.https_port_local_ok && diag.ca_http_port_local_ok);
  const itemServer = {
    status: serverOk ? 'ok' : state.https_running ? 'warn' : 'err',
    title: `1. Serwer lokalny HTTPS (:${state.config.https_port}) i strona CA (:${state.config.setup_http_port})`,
    detail: serverOk
      ? `Nasłuchuje i odpowiada lokalnie na ${state.active_lan_ip}:${state.config.https_port} oraz :${state.config.setup_http_port}.`
      : state.https_running
        ? `Serwer działa, ale lokalny test portu (${state.active_lan_ip}) nie odpowiedział — kliknij „Testuj porty”.`
        : 'Serwer jest zatrzymany — telefon nie może się połączyć.',
    actionLabel: state.https_running ? 'Testuj porty' : 'Uruchom serwer',
    actionPrimary: !state.https_running,
    onAction: async () => {
      if (!state.https_running) {
        await api('/api/server/start', { method: 'POST' });
      }
      state = await api('/api/diagnostics/probe', { method: 'POST' });
      renderState();
      showToast('Wykonano test portów serwera.');
    },
  };

  // 2. Physical LAN adapter (no VPN/WSL hijack)
  const lanGood = Boolean(activeIface && !activeIface.is_virtual && activeIface.has_default_gateway);
  const vpnNote = vpns.length > 0 ? ` Aktywne karty wirtualne/VPN: ${vpns.slice(0, 2).join(', ')} (jeśli VPN jest włączony, wyłącz go na próbę).` : '';
  const itemLan = {
    status: lanGood ? (vpns.length > 0 ? 'warn' : 'ok') : 'err',
    title: '2. Karta sieciowa LAN (router) i brak konfliktu VPN',
    detail: activeIface
      ? (lanGood
          ? `Wybrano fizyczną kartę „${activeIface.alias}” (${activeIface.ip}) z bramą routera.${vpnNote}`
          : `UWAGA: Wybrano kartę „${activeIface.alias}” (${activeIface.ip}), która wygląda na wirtualną/VPN lub bez routera!${vpnNote}`)
      : 'Nie wykryto żadnej aktywnej karty IPv4 LAN.',
    actionLabel: (!lanGood && bestPhysical) ? `Przełącz na ${bestPhysical.alias}` : 'Odśwież karty',
    actionPrimary: !lanGood && Boolean(bestPhysical),
    onAction: async () => {
      if (!lanGood && bestPhysical) {
        await api('/api/config', { method: 'POST', body: JSON.stringify({ preferred_ip: bestPhysical.ip }) });
        showToast(`Przełączono na fizyczną kartę ${bestPhysical.alias} (${bestPhysical.ip}).`);
      }
      state = await api('/api/diagnostics/probe', { method: 'POST' });
      renderState();
    },
  };

  // 3. Windows Network Profile (Private vs Public)
  const profOk = publicProfiles.length === 0 && (net.profiles || []).length > 0;
  const itemProf = {
    status: profOk ? 'ok' : 'warn',
    title: '3. Profil sieci Windows (Sieć prywatna)',
    detail: profOk
      ? `Wszystkie aktywne połączenia (${(net.profiles || []).map((p) => p.interface_alias).join(', ')}) mają profil Private.`
      : `Karta w profilu Public: ${publicProfiles.map((p) => p.interface_alias).join(', ')} — Windows może domyślnie blokować telefony w sieci lokalnej.`,
    actionLabel: profOk ? 'Otwórz Ustawienia' : 'Przełącz na Private (UAC)',
    actionPrimary: !profOk,
    onAction: async () => {
      if (!profOk && publicProfiles[0]) {
        showToast('Potwierdź okno Windows UAC, aby przełączyć sieć na Prywatną...');
        try {
          await api('/api/network/profile', {
            method: 'POST',
            body: JSON.stringify({ interface_index: publicProfiles[0].interface_index, private: true }),
          });
          showToast('Przełączono profil sieci na Private!');
        } catch (err) {
          showToast(`Nie udało się (${err.message}) — otwieram Ustawienia Windows.`);
          await api('/api/network/open-settings', { method: 'POST' });
        }
        state = await api('/api/diagnostics/probe', { method: 'POST' });
        renderState();
      } else {
        await api('/api/network/open-settings', { method: 'POST' });
      }
    },
  };

  // 4. Windows Firewall + 3rd-party Antivirus Firewall detection
  const fwOk = Boolean(net.firewall?.rule_enabled) && thirdPartyFw.length === 0;
  const itemFw = {
    status: !net.firewall?.rule_enabled ? 'err' : thirdPartyFw.length > 0 ? 'warn' : 'ok',
    title: '4. Zapora Windows (TCP + UDP WebRTC) i antywirus',
    detail: !net.firewall?.rule_enabled
      ? `Brak aktywnej reguły Windows Firewall dla portów ${state.config.https_port}/${state.config.setup_http_port}! Kliknij przycisk obok.`
      : thirdPartyFw.length > 0
        ? `Reguła Windows aktywna (${net.firewall.profile}), ALE wykryto zewnętrzny firewall: ${thirdPartyFw.join(', ')}! Dodaj tam wyjątek dla PhoneCam.exe i portów ${state.config.https_port}/${state.config.setup_http_port}.`
        : `Aktywna reguła LocalSubnet (${net.firewall.profile}) dla portów ${net.firewall.ports} + WebRTC UDP.`,
    actionLabel: net.firewall?.rule_enabled ? 'Napraw / odśwież (UAC)' : 'Włącz zaporę (UAC)',
    actionPrimary: !net.firewall?.rule_enabled,
    onAction: async () => {
      showToast('Potwierdź UAC, aby dodać reguły TCP + UDP + PhoneCam.exe w Zaporze Windows...');
      try {
        await api('/api/network/quick-fix', { method: 'POST' });
        showToast('Dodano reguły Zapory Windows (Private + Public, LocalSubnet)!');
      } catch (err) {
        showToast(`Błąd zapory: ${err.message}`);
      }
      state = await api('/api/diagnostics/probe', { method: 'POST' });
      renderState();
    },
  };

  // 5. TLS Certificate SAN covers current LAN IP
  const certOk = Boolean(diag.cert_covers_active_ip);
  const itemCert = {
    status: certOk ? 'ok' : 'err',
    title: '5. Lokalny certyfikat TLS (SAN zawiera obecne IP)',
    detail: certOk
      ? `Certyfikat zawiera adres ${state.active_lan_ip} (ważny do ${state.certificate.valid_to}).`
      : `Certyfikat NIE zawiera bieżącego adresu ${state.active_lan_ip} — kliknij „Odnów certyfikat”.`,
    actionLabel: 'Odnów certyfikat',
    actionPrimary: !certOk,
    onAction: async () => {
      await api('/api/certs/renew', { method: 'POST' });
      state = await api('/api/diagnostics/probe', { method: 'POST' });
      renderState();
      showToast('Odnowiono certyfikat serwera TLS.');
    },
  };

  // 6. Live Phone Reachability Test (Did ANY packet from phone reach PC?)
  const reached = (diag.http_ca_hits || 0) > 0 || (diag.https_tcp_hits || 0) > 0 || sig.phone_connected;
  const itemReach = {
    status: reached ? 'ok' : 'idle',
    title: '6. Test na żywo: czy telefon dociera do tego PC w sieci LAN?',
    detail: reached
      ? `TAK! Wykryto ruch z telefonu (${diag.last_peer_ip || 'LAN'}): strona CA = ${diag.http_ca_hits || 0}, TCP HTTPS = ${diag.https_tcp_hits || 0}. Router i firewall przepuszczają ruch!`
      : `Brak połączeń z telefonu (0). Otwórz na telefonie ${state.urls.ca_setup_ip_url} — jeśli licznik dalej wynosi 0, blokuje router (AP Isolation / Wi-Fi dla gości), inna podsieć, VPN lub zewnętrzny antywirus.`,
    actionLabel: reached ? 'Resetuj licznik' : 'Pokaż QR (CA)',
    actionPrimary: false,
    onAction: async () => {
      if (reached) {
        await api('/api/diagnostics/reset', { method: 'POST' });
        await refreshState(false);
        showToast('Wyzerowano liczniki ruchu z telefonu.');
      } else {
        qrMode = 'ca';
        switchTab('monitor');
        renderQrSection();
      }
    },
  };

  // 7. Live HTTPS / CA Trust Verification
  const httpsOk = (diag.https_ok_hits || 0) > 0 || sig.phone_connected;
  const hasTlsErr = (diag.tls_errors || 0) > 0 && !httpsOk;
  const itemTls = {
    status: httpsOk ? 'ok' : hasTlsErr ? 'err' : 'idle',
    title: '7. Test zaufania HTTPS / Certyfikatu CA na telefonie',
    detail: httpsOk
      ? `Zweryfikowano HTTPS z telefonu (${diag.https_ok_hits || 1} poprawnych otwarć /phone${sig.phone_connected ? ' · POŁĄCZONO' : ''}).`
      : hasTlsErr
        ? `Telefon DOTARŁ do PC (${diag.last_peer_ip || 'LAN'}), ale odrzucił certyfikat TLS (${diag.tls_errors}×)! Na iPhonie włącz: Ustawienia → Ogólne → To urządzenie → Zaufanie certyfikatom → PhoneCam Local Root CA.`
        : 'Oczekuje na otwarcie strony HTTPS na telefonie (krok 2 Kreatora).',
    actionLabel: 'Otwórz Kreator CA',
    actionPrimary: hasTlsErr,
    onAction: () => $('wizardModal').classList.remove('hidden'),
  };

  // 8. Virtual Camera + App Browser Window
  const browserName = diag.app_browser_detected;
  const vcamOk = Boolean(vc.driver_installed && state.config.virtual_camera_enabled);
  const itemApp = {
    status: (vcamOk && browserName) ? 'ok' : 'warn',
    title: '8. Wirtualna kamera Windows i okno aplikacji',
    detail: `Kamera Win: ${vc.driver_installed ? (state.config.virtual_camera_enabled ? `Gotowa (${vc.device_name})` : 'Wyłączona') : 'Brak sterownika'} · Okno aplikacji: ${browserName ? `Wykryto ${browserName}` : 'Brak Edge/Chrome/Brave (używa zwykłej przeglądarki)'}.`,
    actionLabel: !vc.driver_installed ? 'Zarejestruj (UAC)' : (!state.config.virtual_camera_enabled ? 'Włącz kamerę' : 'Otwórz zakładkę'),
    actionPrimary: !vc.driver_installed,
    onAction: async () => {
      if (!vc.driver_installed) {
        $('btnInstallVcam').click();
      } else if (!state.config.virtual_camera_enabled) {
        await api('/api/vcam/toggle', { method: 'POST', body: JSON.stringify({ enabled: true }) });
        await refreshState(false);
        showToast('Włączono wirtualną kamerę Windows.');
      } else {
        switchTab('obs');
      }
    },
  };

  return [itemServer, itemLan, itemProf, itemFw, itemCert, itemReach, itemTls, itemApp];
}

function renderDiagnosticChecklist() {
  const host = $('diagnosticChecklist');
  const badge = $('checklistScoreBadge');
  if (!host || !state) return;
  const items = getChecklistItems();
  const okCount = items.filter((i) => i.status === 'ok').length;
  const hasErr = items.some((i) => i.status === 'err');

  if (badge) {
    badge.textContent = `${okCount} / ${items.length} OK`;
    badge.className = `status-tag ${okCount === items.length ? 'ok' : hasErr ? 'err' : 'warn'}`;
  }

  host.innerHTML = '';
  for (const item of items) {
    const row = document.createElement('div');
    row.className = `chk-row chk-${item.status}`;
    const iconChar = item.status === 'ok' ? '✓' : item.status === 'err' ? '✕' : item.status === 'warn' ? '!' : '○';
    row.innerHTML = `
      <div class="chk-icon">${iconChar}</div>
      <div class="chk-main">
        <div class="chk-title">${item.title}</div>
        <div class="chk-detail">${item.detail}</div>
      </div>
      <div class="chk-actions">
        <button type="button" class="btn btn-sm ${item.actionPrimary ? 'btn-primary' : ''}">${item.actionLabel}</button>
      </div>
    `;
    row.querySelector('button').addEventListener('click', item.onAction);
    host.appendChild(row);
  }
}

function buildDiagnosticReportText() {
  if (!state) return 'Brak danych diagnostycznych.';
  const items = getChecklistItems();
  const net = state.network || {};
  const diag = state.diagnostics || {};
  const lines = [
    `=== PhoneCam v${state.version || '?'} — Raport diagnostyczny (bez sekretów) ===`,
    `Host: ${net.hostname || '?'} | Aktywne IP LAN: ${state.active_lan_ip} | Porty: HTTPS :${state.config.https_port}, CA HTTP :${state.config.setup_http_port}`,
    `Interfejsy: ${(net.interfaces || []).map((i) => `${i.alias}=${i.ip}${i.has_default_gateway ? '[GW]' : ''}${i.is_virtual ? '[VIRT]' : ''}`).join(', ') || 'brak'}`,
    `Zewnętrzne firewalle: ${(net.third_party_firewalls || []).join(', ') || 'brak'}`,
    `Ruch z telefonu: CA_HTTP=${diag.http_ca_hits || 0}, HTTPS_TCP=${diag.https_tcp_hits || 0}, HTTPS_OK=${diag.https_ok_hits || 0}, TLS_ERR=${diag.tls_errors || 0}, LastPeer=${diag.last_peer_ip || 'brak'}`,
    diag.last_tls_error ? `Ostatni błąd TLS: ${diag.last_tls_error}` : null,
    '--- Checklista ---',
    ...items.map((i) => `[${i.status.toUpperCase()}] ${i.title} — ${i.detail}`),
  ].filter(Boolean);
  return lines.join('\n');
}

function renderState() {
  if (!state) return;

  // Top bar server status & GitHub update banner
  $('serverDot').className = `dot ${state.https_running ? 'ok' : ''}`;
  $('serverLabel').textContent = state.https_running
    ? `HTTPS :${state.config.https_port} · ${state.active_lan_ip}`
    : 'Serwer zatrzymany';
  $('btnToggleServer').textContent = state.https_running ? 'Zatrzymaj serwer' : 'Uruchom serwer';

  if (state.update) {
    $('appVersionTag').textContent = `v${state.update.current_version}`;
    if (state.update.update_available && state.update.latest_version) {
      $('updateBannerLabel').textContent =
        `Dostępna aktualizacja PhoneCam v${state.update.latest_version} (obecna: v${state.update.current_version})`;
      $('btnInstallUpdate').classList.toggle('hidden', !state.update.installer_download_url);
      $('updateBanner').classList.remove('hidden');
    } else {
      $('updateBanner').classList.add('hidden');
    }
  }

  // Phone connection state
  const sig = state.signaling;
  $('phoneDot').className = `dot ${sig.phone_connected ? 'live' : ''}`;
  $('phoneStateLabel').textContent = sig.phone_connected
    ? `NA ŻYWO · ${sig.phone_device_label || 'iPhone Safari'}`
    : 'Oczekiwanie na iPhone';
  $('btnDisconnectPhone').disabled = !sig.phone_connected;

  // OBS badge
  const obsChip = $('obsStatusChip');
  obsChip.textContent = sig.obs_connected ? 'OBS: POŁĄCZONO' : 'OBS: NIEAKTYWNY';
  obsChip.classList.toggle('active', sig.obs_connected);
  const obsTabBadge = $('obsTabBadge');
  obsTabBadge.textContent = sig.obs_connected ? 'OBS połączony' : 'Oczekuje na OBS';
  obsTabBadge.className = `status-tag ${sig.obs_connected ? 'ok' : ''}`;
  $('obsUrlInput').value = state.urls.obs_receiver_url;

  // Quality, FPS, Bitrate, Codec & phone-only facing readout
  $('btnQ4k').classList.toggle('active', sig.quality === '4k');
  $('btnQ1080').classList.toggle('active', sig.quality === '1080p');
  $('btnQ720').classList.toggle('active', sig.quality === '720p');
  $('btnFps30').classList.toggle('active', sig.fps_mode === '30');
  $('btnFps60').classList.toggle('active', sig.fps_mode === '60');
  $('btnFpsMax').classList.toggle('active', sig.fps_mode === 'unlocked');

  const brSel = $('selectBitrate');
  if (brSel && state.config.target_bitrate_mbps && document.activeElement !== brSel) {
    brSel.value = String(state.config.target_bitrate_mbps);
  }
  const codecSel = $('selectCodec');
  if (codecSel && state.config.preferred_codec && document.activeElement !== codecSel) {
    codecSel.value = state.config.preferred_codec;
  }
  $('btnClearBrb').classList.toggle('hidden', !state.has_custom_brb_image);
  $('btnUploadBrb').classList.toggle('btn-toggle-on', Boolean(state.has_custom_brb_image && localEffects.use_custom_brb));

  const reportedFacing = sig.phone_stats?.facing || sig.facing;
  const reportedZoom =
    typeof sig.phone_stats?.zoom === 'number' ? ` · ${sig.phone_stats.zoom.toFixed(1)}×` : '';
  $('phoneFacingReadout').textContent =
    (reportedFacing === 'user' ? 'Przedni' : 'Tylny') + reportedZoom + ' (iPhone)';

  if (!themeHydrated && state.config.theme) {
    applyTheme(state.config.theme);
    themeHydrated = true;
  }
  if (!langHydrated && state.config.language) {
    applyLanguage(state.config.language);
    langHydrated = true;
  }
  if (!hotkeysHydrated && state.config.hotkeys) {
    draftHotkeys = { ...draftHotkeys, ...state.config.hotkeys };
    hotkeysHydrated = true;
    renderHotkeysUi();
  }
  updateStudioHotkeysSummary(state.config.hotkeys || draftHotkeys);
  if (!wizardPrompted) {
    wizardPrompted = true;
    if (!state.config.onboarding_completed && (state.network.warnings?.length > 0)) {
      $('wizardModal').classList.remove('hidden');
    }
  }
  renderSavedPresets();

  const torchBtn = $('btnTorchPc');
  torchBtn.disabled = !sig.phone_connected || reportedFacing === 'user';
  torchBtn.classList.toggle('btn-toggle-on', Boolean(sig.torch_enabled));
  torchBtn.textContent = sig.torch_enabled ? 'Latarka: WŁ.' : 'Latarka LED';

  if (state.config.effects) {
    if (!effectsHydrated) {
      localEffects = { ...localEffects, ...state.config.effects };
      effectsHydrated = true;
      renderEffectsUi();
    } else if (
      localEffects.privacy_mode !== state.config.effects.privacy_mode ||
      localEffects.freeze_frame !== state.config.effects.freeze_frame
    ) {
      // Sync live toggles initiated from Win32 System Tray or Global Hotkeys (Ctrl+Alt+P / F)
      localEffects.privacy_mode = state.config.effects.privacy_mode;
      localEffects.freeze_frame = state.config.effects.freeze_frame;
      renderEffectsUi();
    }
  }

  // Windows Virtual Camera status & controls
  const vc = state.virtual_camera;
  const vcEnabled = Boolean(state.config.virtual_camera_enabled);
  $('toggleVcamDeck').checked = vcEnabled;
  $('toggleVcamTab').checked = vcEnabled;
  $('vcamDeviceName').textContent = vc.device_name || 'PhoneCam';
  $('vcamDeckLabel').textContent = vc.active
    ? `${vc.device_name} (${vc.width}×${vc.height}@${vc.target_fps || 30})`
    : vcEnabled
      ? `Gotowa (${vc.device_name})`
      : 'Wyłączona';

  const vcChip = $('vcamStatusChip');
  if (vc.active) {
    vcChip.textContent = `KAMERA WIN: ${vc.device_name} (${vc.width}×${vc.height} · ${vc.target_fps || 30} FPS)`;
    vcChip.classList.add('active');
  } else if (vcEnabled && vc.driver_installed) {
    vcChip.textContent = `KAMERA WIN: GOTOWA (${vc.device_name})`;
    vcChip.classList.remove('active');
  } else {
    vcChip.textContent = 'KAMERA WIN: WYŁ.';
    vcChip.classList.remove('active');
  }

  const vcBadge = $('vcamTabBadge');
  if (!vc.driver_installed) {
    vcBadge.textContent = 'Brak sterownika';
    vcBadge.className = 'status-tag warn';
    $('vcamInstallRow').classList.remove('hidden');
  } else if (vc.active) {
    vcBadge.textContent = `Nadaje · ${vc.width}×${vc.height} (${vc.frames_sent} kl.)`;
    vcBadge.className = 'status-tag ok';
    $('vcamInstallRow').classList.add('hidden');
  } else if (vcEnabled) {
    vcBadge.textContent = 'Włączona (czeka na telefon)';
    vcBadge.className = 'status-tag ok';
    $('vcamInstallRow').classList.add('hidden');
  } else {
    vcBadge.textContent = 'Wyłączona';
    vcBadge.className = 'status-tag';
    $('vcamInstallRow').classList.add('hidden');
  }

  if (vc.last_error) {
    $('vcamErrorBox').textContent = vc.last_error;
    $('vcamErrorBox').classList.remove('hidden');
  } else {
    $('vcamErrorBox').classList.add('hidden');
  }

  renderQrSection();
  renderTelemetry();
  renderNetworkSection();
  syncReceiverFrame();
}

async function refreshState(refreshSystem = false) {
  try {
    state = await api(`/api/state${refreshSystem ? '?refresh_network=1' : ''}`);
    renderState();
  } catch (err) {
    $('serverLabel').textContent = 'Brak połączenia z backendem';
    $('serverDot').className = 'dot';
  }
}

function renderEffectsUi() {
  $('btnMirror').classList.toggle('btn-toggle-on', Boolean(localEffects.mirror));
  $('btnRotate').textContent = `Obrót: ${localEffects.rotation || 0}°`;
  $('btnFillCrop').textContent = localEffects.fill_crop ? 'Kadr: Wypełnij' : 'Kadr: Dopasuj';
  $('btnFillCrop').classList.toggle('btn-toggle-on', Boolean(localEffects.fill_crop));
  const isVert = localEffects.aspect_mode === '9:16';
  $('btnAspectMode').textContent = isVert ? 'Format: 9:16 Pion' : 'Format: 16:9';
  $('btnAspectMode').classList.toggle('btn-toggle-on', isVert);
  $('btnGridOverlay').classList.toggle('btn-toggle-on', Boolean(localEffects.grid_overlay));
  $('btnPrivacy').classList.toggle('btn-toggle-warn', Boolean(localEffects.privacy_mode));
  $('btnPrivacy').textContent = localEffects.privacy_mode ? 'Prywatność: AKTYWNA' : 'Prywatność / BRB';
  $('btnFreeze').classList.toggle('btn-toggle-warn', Boolean(localEffects.freeze_frame));
  $('btnFreeze').textContent = localEffects.freeze_frame ? 'Odmroź obraz' : 'Zamroź';

  for (const btn of document.querySelectorAll('.preset-btn')) {
    btn.classList.toggle('active', btn.dataset.preset === localEffects.preset);
  }

  $('rngPanX').value = String(localEffects.pan_x ?? 0);
  $('valPanX').textContent = `${localEffects.pan_x ?? 0}%`;
  $('rngPanY').value = String(localEffects.pan_y ?? 0);
  $('valPanY').textContent = `${localEffects.pan_y ?? 0}%`;
  $('rngBrightness').value = String(localEffects.brightness ?? 100);
  $('valBrightness').textContent = `${localEffects.brightness ?? 100}%`;
  $('rngContrast').value = String(localEffects.contrast ?? 100);
  $('valContrast').textContent = `${localEffects.contrast ?? 100}%`;
  $('rngSaturation').value = String(localEffects.saturation ?? 100);
  $('valSaturation').textContent = `${localEffects.saturation ?? 100}%`;
  $('rngWarmth').value = String(localEffects.warmth ?? 0);
  $('valWarmth').textContent = String(localEffects.warmth ?? 0);
  $('rngGamma').value = String(localEffects.gamma ?? 100);
  $('valGamma').textContent = `${localEffects.gamma ?? 100}%`;
  $('rngSharpen').value = String(localEffects.sharpen ?? 0);
  $('valSharpen').textContent = `${localEffects.sharpen ?? 0}%`;
  $('rngVignette').value = String(localEffects.vignette ?? 0);
  $('valVignette').textContent = `${localEffects.vignette ?? 0}%`;
  $('rngPortraitBlur').value = String(localEffects.portrait_blur ?? 0);
  $('valPortraitBlur').textContent = `${localEffects.portrait_blur ?? 0}%`;
}

function updateStudioHotkeysSummary(hk) {
  const host = $('studioHotkeysSummary');
  if (!host || !hk) return;
  const fmt = (v) => (v && v.trim() ? `<code>${v}</code>` : '<code>wył.</code>');
  host.innerHTML = `${fmt(hk.privacy)} (BRB), ${fmt(hk.freeze)} (Zamroź), ${fmt(hk.snapshot)} (PNG)`;
}

function renderHotkeysUi() {
  const map = [
    ['privacy', 'hkBtnPrivacy'],
    ['freeze', 'hkBtnFreeze'],
    ['snapshot', 'hkBtnSnapshot'],
  ];
  for (const [field, btnId] of map) {
    const btn = $(btnId);
    if (!btn) continue;
    const isRec = recordingHotkeyField === field;
    const val = (draftHotkeys[field] || '').trim();
    btn.classList.toggle('recording', isRec);
    btn.classList.toggle('empty', !isRec && !val);
    if (isRec) {
      btn.textContent = 'Wciśnij klawisz... (Esc)';
    } else {
      btn.textContent = val || 'Brak (kliknij, aby ustawić)';
    }
  }
}

function keyEventToHotkeyString(ev) {
  // Ignore bare modifier presses until user presses the actual trigger key
  if (['Control', 'Alt', 'Shift', 'Meta', 'OS'].includes(ev.key)) {
    return null;
  }
  const parts = [];
  if (ev.ctrlKey) parts.push('Ctrl');
  if (ev.altKey) parts.push('Alt');
  if (ev.shiftKey) parts.push('Shift');

  let keyName = '';
  const code = ev.code || '';
  if (/^Key[A-Z]$/.test(code)) {
    keyName = code.slice(3);
  } else if (/^Digit[0-9]$/.test(code)) {
    keyName = code.slice(5);
  } else if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) {
    keyName = code;
  } else if (/^Numpad[0-9]$/.test(code)) {
    keyName = code;
  } else if (
    ['Space', 'Insert', 'Delete', 'Home', 'End', 'PageUp', 'PageDown', 'Pause', 'ScrollLock',
      'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Tab', 'Backspace',
      'NumpadMultiply', 'NumpadAdd', 'NumpadSubtract', 'NumpadDecimal', 'NumpadDivide',
      'Minus', 'Equal', 'BracketLeft', 'BracketRight', 'Semicolon', 'Quote',
      'Comma', 'Period', 'Slash', 'Backslash', 'Backquote'].includes(code)
  ) {
    keyName = code;
  } else if (ev.key && ev.key.length === 1 && /[a-zA-Z0-9]/.test(ev.key)) {
    keyName = ev.key.toUpperCase();
  } else {
    return null;
  }

  parts.push(keyName);
  return parts.join('+');
}

function renderSavedPresets() {
  const host = $('savedPresetsList');
  if (!host || !state) return;
  const presets = state.config.saved_presets || [];
  host.innerHTML = '';
  for (const p of presets) {
    const chip = document.createElement('span');
    chip.className = 'saved-chip';
    const applyBtn = document.createElement('button');
    applyBtn.type = 'button';
    applyBtn.textContent = p.name;
    applyBtn.addEventListener('click', () => {
      localEffects = { ...localEffects, ...p.effects };
      pushEffects(true);
      showToast(`Załadowano preset „${p.name}”.`);
    });
    const delBtn = document.createElement('button');
    delBtn.type = 'button';
    delBtn.textContent = '×';
    delBtn.title = 'Usuń preset';
    delBtn.addEventListener('click', async () => {
      await api('/api/presets/delete', { method: 'POST', body: JSON.stringify({ name: p.name }) });
      await refreshState(false);
    });
    chip.appendChild(applyBtn);
    chip.appendChild(delBtn);
    host.appendChild(chip);
  }
}

function pushEffects(immediate = false) {
  renderEffectsUi();
  const frame = $('receiverFrame');
  if (frame && frame.contentWindow) {
    frame.contentWindow.postMessage({ type: 'set-effects', effects: localEffects }, '*');
  }
  if (effectsSaveTimer) clearTimeout(effectsSaveTimer);
  const save = () => {
    api('/api/camera/effects', { method: 'POST', body: JSON.stringify(localEffects) }).catch(() => {});
  };
  if (immediate) save();
  else effectsSaveTimer = setTimeout(save, 180);
}

async function refreshLogs() {
  try {
    const data = await api('/api/logs');
    $('logsPre').textContent = data.text || 'Brak wpisów w dzienniku.';
  } catch {}
}

function wireEvents() {
  for (const btn of document.querySelectorAll('.tab')) {
    btn.addEventListener('click', () => switchTab(btn.dataset.tab));
  }
  $('btnGoNetwork').addEventListener('click', async () => {
    switchTab('network');
    $('checklistCard')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    try {
      state = await api('/api/diagnostics/probe', { method: 'POST' });
      renderState();
    } catch {}
  });

  $('btnRunDiagProbe').addEventListener('click', async () => {
    const btn = $('btnRunDiagProbe');
    btn.disabled = true;
    try {
      state = await api('/api/diagnostics/probe', { method: 'POST' });
      renderState();
      showToast('Zakończono sprawdzanie wszystkich punktów checklisty.');
    } catch (err) {
      showToast(`Błąd diagnostyki: ${err.message}`);
    } finally {
      btn.disabled = false;
    }
  });

  $('btnAutoFixAll').addEventListener('click', async () => {
    const btn = $('btnAutoFixAll');
    btn.disabled = true;
    showToast('Naprawiam serwer, kartę LAN, profil Private i Zaporę Windows (potwierdź UAC)...');
    try {
      const ifaces = state?.network?.interfaces || [];
      const bestPhys = ifaces.find((i) => i.has_default_gateway && !i.is_virtual);
      if (bestPhys && bestPhys.ip !== state.active_lan_ip) {
        await api('/api/config', { method: 'POST', body: JSON.stringify({ preferred_ip: bestPhys.ip }) });
      }
      if (!state?.https_running) {
        await api('/api/server/start', { method: 'POST' });
      }
      await api('/api/network/quick-fix', { method: 'POST' });
      if (!state?.diagnostics?.cert_covers_active_ip) {
        await api('/api/certs/renew', { method: 'POST' });
      }
      state = await api('/api/diagnostics/probe', { method: 'POST' });
      renderState();
      showToast('Gotowe! Wszystkie automatyczne poprawki sieciowe zostały zastosowane.');
    } catch (err) {
      showToast(`Część napraw nie powiodła się: ${err.message}`);
    } finally {
      btn.disabled = false;
    }
  });

  $('btnCopyDiagReport').addEventListener('click', async () => {
    const report = buildDiagnosticReportText();
    await navigator.clipboard.writeText(report);
    showToast('Skopiowano raport diagnostyczny (bez sekretów) — możesz go wkleić na Discorda.');
  });
  $('btnEditHotkeysLink').addEventListener('click', () => {
    switchTab('network');
    $('hotkeysCard')?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  });

  // Interactive Click-to-Record Global Keybinds
  for (const btn of document.querySelectorAll('.hotkey-bind-btn')) {
    btn.addEventListener('click', () => {
      const field = btn.dataset.hk;
      recordingHotkeyField = recordingHotkeyField === field ? null : field;
      renderHotkeysUi();
    });
  }
  for (const btn of document.querySelectorAll('[data-hk-clear]')) {
    btn.addEventListener('click', () => {
      const field = btn.getAttribute('data-hk-clear');
      if (recordingHotkeyField === field) recordingHotkeyField = null;
      draftHotkeys[field] = '';
      renderHotkeysUi();
    });
  }
  window.addEventListener('keydown', (ev) => {
    if (!recordingHotkeyField) return;
    ev.preventDefault();
    ev.stopPropagation();
    if (ev.key === 'Escape') {
      recordingHotkeyField = null;
      renderHotkeysUi();
      return;
    }
    const combo = keyEventToHotkeyString(ev);
    if (!combo) return;
    draftHotkeys[recordingHotkeyField] = combo;
    recordingHotkeyField = null;
    renderHotkeysUi();
    showToast(`Przypisano „${combo}” — kliknij „Zapisz skróty”, aby aktywować w Windows.`);
  }, true);

  $('btnSaveHotkeys').addEventListener('click', async () => {
    recordingHotkeyField = null;
    try {
      await api('/api/hotkeys', { method: 'POST', body: JSON.stringify(draftHotkeys) });
      await refreshState(false);
      renderHotkeysUi();
      showToast('Zapisano i aktywowano nowe globalne skróty klawiszowe!');
    } catch (err) {
      showToast(`Błąd zapisu skrótów: ${err.message}`);
    }
  });

  $('btnResetHotkeys').addEventListener('click', async () => {
    recordingHotkeyField = null;
    draftHotkeys = { privacy: 'Ctrl+Alt+P', freeze: 'Ctrl+Alt+F', snapshot: 'Ctrl+Alt+S' };
    await api('/api/hotkeys', { method: 'POST', body: JSON.stringify(draftHotkeys) });
    await refreshState(false);
    renderHotkeysUi();
    showToast('Przywrócono domyślne skróty klawiszowe (Ctrl+Alt+P/F/S).');
  });

  $('qrModePair').addEventListener('click', () => { qrMode = 'pair'; renderQrSection(); });
  $('qrModeCa').addEventListener('click', () => { qrMode = 'ca'; renderQrSection(); });

  $('btnCopyQrUrl').addEventListener('click', async () => {
    await navigator.clipboard.writeText($('qrUrlInput').value);
    showToast('Skopiowano adres do schowka.');
  });

  $('btnCopyObsUrl').addEventListener('click', async () => {
    await navigator.clipboard.writeText($('obsUrlInput').value);
    showToast('Skopiowano adres OBS Browser Source.');
  });

  $('btnRegenCode').addEventListener('click', async () => {
    await api('/api/pairing/regenerate', { method: 'POST' });
    await refreshState(false);
    showToast('Wygenerowano nowy kod parowania i QR.');
  });

  $('btnCheckUpdate').addEventListener('click', async () => {
    const btn = $('btnCheckUpdate');
    btn.disabled = true;
    try {
      const upd = await api('/api/update/check', { method: 'POST' });
      await refreshState(false);
      if (upd.update_available && upd.latest_version) {
        showToast(`Dostępna nowa wersja PhoneCam v${upd.latest_version}! Kliknij „Pobierz i zainstaluj” na pasku u góry.`);
      } else if (upd.error) {
        showToast(`Nie udało się sprawdzić GitHub: ${upd.error}`);
      } else {
        showToast(`Masz najnowszą wersję PhoneCam (v${upd.current_version}).`);
      }
    } catch (err) {
      showToast(`Błąd sprawdzania aktualizacji: ${err.message}`);
    } finally {
      btn.disabled = false;
    }
  });

  $('btnInstallUpdate').addEventListener('click', async () => {
    const btn = $('btnInstallUpdate');
    btn.disabled = true;
    showToast('Pobieranie instalatora nowej wersji z GitHub...');
    try {
      await api('/api/update/install', { method: 'POST' });
      showToast('Uruchomiono instalator aktualizacji! Możesz zamknąć bieżące okno PhoneCam.');
    } catch (err) {
      showToast(`Błąd pobierania aktualizacji: ${err.message}`);
    } finally {
      btn.disabled = false;
    }
  });

  $('btnOpenRelease').addEventListener('click', async () => {
    await api('/api/update/open', { method: 'POST' });
  });

  $('btnToggleServer').addEventListener('click', async () => {
    const action = state?.https_running ? 'stop' : 'start';
    await api(`/api/server/${action}`, { method: 'POST' });
    await refreshState(false);
    showToast(action === 'start' ? 'Uruchomiono serwer HTTPS.' : 'Zatrzymano serwer HTTPS.');
  });

  $('btnStartFromCover').addEventListener('click', async () => {
    await api('/api/server/start', { method: 'POST' });
    await refreshState(false);
  });

  $('btnResumeLocalPreview').addEventListener('click', () => {
    localPreviewManuallyResumed = true;
    syncReceiverFrame();
  });

  $('btnQ4k').addEventListener('click', async () => {
    await api('/api/camera/quality', { method: 'POST', body: JSON.stringify({ quality: '4k' }) });
    await refreshState(false);
    showToast('Ustawiono docelowy profil: 4K (2160p).');
  });
  $('btnQ1080').addEventListener('click', async () => {
    await api('/api/camera/quality', { method: 'POST', body: JSON.stringify({ quality: '1080p' }) });
    await refreshState(false);
  });
  $('btnQ720').addEventListener('click', async () => {
    await api('/api/camera/quality', { method: 'POST', body: JSON.stringify({ quality: '720p' }) });
    await refreshState(false);
  });

  $('selectBitrate').addEventListener('change', async (ev) => {
    const mbps = Number(ev.target.value);
    await api('/api/camera/bitrate', { method: 'POST', body: JSON.stringify({ target_bitrate_mbps: mbps }) });
    await refreshState(false);
    showToast(`Ustawiono docelowy bitrate wideo: ${mbps} Mbps.`);
  });
  $('selectCodec').addEventListener('change', async (ev) => {
    const codec = ev.target.value;
    await api('/api/camera/codec', { method: 'POST', body: JSON.stringify({ preferred_codec: codec }) });
    await refreshState(false);
    showToast(`Preferowany kodek: ${codec.toUpperCase()}.`);
  });

  $('btnSwitchUsb').addEventListener('click', async () => {
    if (!detectedUsbIp) return;
    await api('/api/config', { method: 'POST', body: JSON.stringify({ preferred_ip: detectedUsbIp }) });
    await refreshState(true);
    showToast(`Przełączono na połączenie po kablu USB (${detectedUsbIp}).`);
  });

  $('btnClearTrusted').addEventListener('click', async () => {
    await api('/api/trusted/clear', { method: 'POST' });
    await refreshState(false);
    showToast('Odwołano dostęp wszystkich zapamiętanych iPhone\'ów.');
  });

  const setFps = async (fps_mode) => {
    await api('/api/camera/fps', { method: 'POST', body: JSON.stringify({ fps_mode }) });
    await refreshState(false);
    showToast(
      fps_mode === 'unlocked'
        ? 'Odblokowano limit FPS (maksymalna płynność dostępna dla iPhone/Safari).'
        : `Ustawiono docelową płynność: ${fps_mode} FPS.`
    );
  };
  $('btnFps30').addEventListener('click', () => setFps('30'));
  $('btnFps60').addEventListener('click', () => setFps('60'));
  $('btnFpsMax').addEventListener('click', () => setFps('unlocked'));

  $('btnTorchPc').addEventListener('click', async () => {
    const next = !Boolean(state?.signaling?.torch_enabled);
    await api('/api/camera/torch', { method: 'POST', body: JSON.stringify({ enabled: next }) });
    await refreshState(false);
  });

  $('btnMirror').addEventListener('click', () => {
    localEffects.mirror = !localEffects.mirror;
    pushEffects(true);
  });
  $('btnRotate').addEventListener('click', () => {
    localEffects.rotation = ((localEffects.rotation || 0) + 90) % 360;
    pushEffects(true);
  });
  $('btnFillCrop').addEventListener('click', () => {
    localEffects.fill_crop = !localEffects.fill_crop;
    pushEffects(true);
  });
  $('btnAspectMode').addEventListener('click', () => {
    localEffects.aspect_mode = localEffects.aspect_mode === '9:16' ? '16:9' : '9:16';
    pushEffects(true);
    showToast(localEffects.aspect_mode === '9:16' ? 'Tryb pionowy 9:16 (TikTok / Shorts / Reels).' : 'Tryb panoramiczny 16:9.');
  });
  $('btnGridOverlay').addEventListener('click', () => {
    localEffects.grid_overlay = !localEffects.grid_overlay;
    pushEffects(true);
  });
  $('btnUploadBrb').addEventListener('click', () => $('brbFileInput').click());
  $('brbFileInput').addEventListener('change', async (ev) => {
    const file = ev.target.files?.[0];
    if (!file) return;
    try {
      const res = await fetch('/api/brb-image', { method: 'POST', body: file });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      localEffects.use_custom_brb = true;
      const frame = $('receiverFrame');
      if (frame && frame.contentWindow) {
        frame.contentWindow.postMessage({ type: 'reload-brb-image' }, '*');
      }
      await refreshState(false);
      showToast('Zapisano własny obrazek dla zasłony Prywatność / BRB!');
    } catch (err) {
      showToast(`Błąd wgrywania obrazka BRB: ${err.message}`);
    } finally {
      ev.target.value = '';
    }
  });
  $('btnClearBrb').addEventListener('click', async () => {
    await api('/api/brb-image/clear', { method: 'POST' });
    localEffects.use_custom_brb = false;
    await refreshState(false);
    showToast('Przywrócono domyślną planszę Prywatność / BRB.');
  });
  $('btnPrivacy').addEventListener('click', () => {
    localEffects.privacy_mode = !localEffects.privacy_mode;
    pushEffects(true);
    showToast(localEffects.privacy_mode ? 'Włączono zasłonę prywatności / BRB.' : 'Wyłączono zasłonę prywatności.');
  });
  $('btnFreeze').addEventListener('click', () => {
    localEffects.freeze_frame = !localEffects.freeze_frame;
    pushEffects(true);
  });
  $('btnSnapshot').addEventListener('click', () => {
    const frame = $('receiverFrame');
    if (frame && frame.contentWindow) {
      frame.contentWindow.postMessage({ type: 'capture-snapshot' }, '*');
    }
  });
  $('btnResetFx').addEventListener('click', () => {
    localEffects = {
      mirror: false,
      rotation: 0,
      zoom: 1.0,
      fill_crop: true,
      aspect_mode: '16:9',
      pan_x: 0,
      pan_y: 0,
      brightness: 100,
      contrast: 100,
      saturation: 100,
      warmth: 0,
      gamma: 100,
      sharpen: 0,
      vignette: 0,
      portrait_blur: 0,
      grid_overlay: false,
      use_custom_brb: Boolean(state?.has_custom_brb_image),
      preset: 'natural',
      privacy_mode: false,
      freeze_frame: false,
    };
    pushEffects(true);
    showToast('Zresetowano ustawienia kadru i kolorów.');
  });

  $('btnSavePreset').addEventListener('click', async () => {
    const name = $('presetNameInput').value.trim();
    if (!name) {
      showToast('Wpisz nazwę presetu przed zapisaniem.');
      return;
    }
    await api('/api/presets/save', {
      method: 'POST',
      body: JSON.stringify({ name, effects: localEffects }),
    });
    $('presetNameInput').value = '';
    await refreshState(false);
    showToast(`Zapisano preset „${name}”.`);
  });

  $('langPl').addEventListener('click', async () => {
    applyLanguage('pl');
    await api('/api/config', { method: 'POST', body: JSON.stringify({ language: 'pl' }) });
  });
  $('langEn').addEventListener('click', async () => {
    applyLanguage('en');
    await api('/api/config', { method: 'POST', body: JSON.stringify({ language: 'en' }) });
  });

  $('btnOpenWizard').addEventListener('click', () => $('wizardModal').classList.remove('hidden'));
  const closeWizard = async () => {
    $('wizardModal').classList.add('hidden');
    await api('/api/config', { method: 'POST', body: JSON.stringify({ onboarding_completed: true }) });
  };
  $('btnCloseWizard').addEventListener('click', closeWizard);
  $('btnFinishWizard').addEventListener('click', closeWizard);
  $('wizBtnFixNet').addEventListener('click', () => $('btnQuickFixLan').click());
  $('wizBtnWinNet').addEventListener('click', () => $('btnOpenWinNetSettings').click());

  $('rngPanX').addEventListener('input', (ev) => {
    localEffects.pan_x = Number(ev.target.value);
    pushEffects(false);
  });
  $('rngPanY').addEventListener('input', (ev) => {
    localEffects.pan_y = Number(ev.target.value);
    pushEffects(false);
  });

  $('toggleMinimizeTray').addEventListener('change', async (ev) => {
    await api('/api/config', { method: 'POST', body: JSON.stringify({ minimize_to_tray: ev.target.checked }) });
    await refreshState(false);
  });
  $('toggleStartup').addEventListener('change', async (ev) => {
    try {
      await api('/api/config', { method: 'POST', body: JSON.stringify({ launch_at_startup: ev.target.checked }) });
      showToast(ev.target.checked ? 'Włączono autostart PhoneCam z Windows.' : 'Wyłączono autostart z Windows.');
    } catch (err) {
      showToast(`Błąd autostartu: ${err.message}`);
    }
    await refreshState(false);
  });
  $('btnQuitApp').addEventListener('click', async () => {
    await api('/api/app/quit', { method: 'POST' });
    window.close();
  });

  for (const btn of document.querySelectorAll('.preset-btn')) {
    btn.addEventListener('click', () => {
      localEffects.preset = btn.dataset.preset;
      pushEffects(true);
    });
  }

  $('themeSelect').addEventListener('change', async (ev) => {
    const theme = ev.target.value;
    applyTheme(theme);
    await api('/api/config', { method: 'POST', body: JSON.stringify({ theme }) });
  });

  $('rngBrightness').addEventListener('input', (ev) => {
    localEffects.brightness = Number(ev.target.value);
    pushEffects(false);
  });
  $('rngContrast').addEventListener('input', (ev) => {
    localEffects.contrast = Number(ev.target.value);
    pushEffects(false);
  });
  $('rngSaturation').addEventListener('input', (ev) => {
    localEffects.saturation = Number(ev.target.value);
    pushEffects(false);
  });
  $('rngWarmth').addEventListener('input', (ev) => {
    localEffects.warmth = Number(ev.target.value);
    pushEffects(false);
  });
  $('rngGamma').addEventListener('input', (ev) => {
    localEffects.gamma = Number(ev.target.value);
    pushEffects(false);
  });
  $('rngSharpen').addEventListener('input', (ev) => {
    localEffects.sharpen = Number(ev.target.value);
    pushEffects(false);
  });
  $('rngVignette').addEventListener('input', (ev) => {
    localEffects.vignette = Number(ev.target.value);
    pushEffects(false);
  });
  $('rngPortraitBlur').addEventListener('input', (ev) => {
    localEffects.portrait_blur = Number(ev.target.value);
    pushEffects(false);
  });

  const handleVcamToggle = async (enabled) => {
    await api('/api/vcam/toggle', { method: 'POST', body: JSON.stringify({ enabled }) });
    await refreshState(false);
    showToast(
      enabled
        ? `Włączono wirtualną kamerę Windows („${state?.virtual_camera?.device_name || 'PhoneCam'}”).`
        : 'Wyłączono wirtualną kamerę Windows.'
    );
  };
  $('toggleVcamDeck').addEventListener('change', (ev) => handleVcamToggle(ev.target.checked));
  $('toggleVcamTab').addEventListener('change', (ev) => handleVcamToggle(ev.target.checked));

  $('btnRenameVcam').addEventListener('click', async () => {
    const newName = $('vcamRenameInput').value.trim() || 'PhoneCam';
    $('btnRenameVcam').disabled = true;
    showToast(`Potwierdź okno Windows UAC, aby zmienić nazwę kamery na „${newName}”...`);
    try {
      await api('/api/vcam/rename', { method: 'POST', body: JSON.stringify({ name: newName }) });
      await refreshState(false);
      showToast(`Zmieniono nazwę kamery w Windows na „${newName}”. Uruchom ponownie Discorda/przeglądarkę, aby ją zobaczyć.`);
    } catch (err) {
      showToast(`Nie zmieniono nazwy: ${err.message}`);
    } finally {
      $('btnRenameVcam').disabled = false;
    }
  });

  $('btnInstallVcam').addEventListener('click', async () => {
    $('btnInstallVcam').disabled = true;
    showToast('Potwierdź okno Windows UAC, aby zarejestrować sterownik kamery wirtualnej...');
    try {
      await api('/api/vcam/install', { method: 'POST' });
      await refreshState(false);
      showToast('Zarejestrowano sterownik kamery wirtualnej Windows!');
    } catch (err) {
      showToast(`Błąd rejestracji sterownika: ${err.message}`);
    } finally {
      $('btnInstallVcam').disabled = false;
    }
  });

  $('btnDisconnectPhone').addEventListener('click', async () => {
    await api('/api/camera/disconnect', { method: 'POST' });
    await refreshState(false);
    showToast('Rozłączono telefon i zamknięto sesję.');
  });

  $('btnRefreshNetwork').addEventListener('click', async () => {
    await refreshState(true);
    showToast('Odświeżono stan sieci i zapory Windows.');
  });

  $('btnQuickFixLan').addEventListener('click', async () => {
    const btn = $('btnQuickFixLan');
    btn.disabled = true;
    showToast('Potwierdź okno Windows UAC, aby przełączyć sieć na Prywatną i dodać regułę zapory...');
    try {
      await api('/api/network/quick-fix', { method: 'POST' });
      showToast('Gotowe! Sieć przełączona na Prywatną i reguła zapory aktywna.');
    } catch (err) {
      showToast(`Nie udało się automatycznie (${err.message}) — użyj przycisku „Otwórz Ustawienia sieci Windows”.`);
      $('winSettingsGuide').classList.remove('hidden');
    } finally {
      btn.disabled = false;
      await refreshState(true);
    }
  });

  $('btnOpenWinNetSettings').addEventListener('click', async () => {
    $('winSettingsGuide').classList.remove('hidden');
    try {
      await api('/api/network/open-settings', { method: 'POST' });
      showToast('Otwarto Ustawienia Ethernet w Windows — postępuj wg instrukcji poniżej.');
    } catch (err) {
      showToast(`Nie udało się otworzyć Ustawień: ${err.message}`);
    }
  });

  const handleFirewallToggle = async () => {
    const enable = $('toggleFirewall').checked;
    const allowPublic = $('toggleAllowPublicFw').checked;
    $('toggleFirewall').disabled = true;
    $('toggleAllowPublicFw').disabled = true;
    showToast('Potwierdź okno Windows UAC, aby zaktualizować zaporę Windows...');
    try {
      await api('/api/network/firewall', {
        method: 'POST',
        body: JSON.stringify({ enable, allow_public_profile: allowPublic }),
      });
      showToast(enable ? 'Włączono regułę Windows Firewall dla PhoneCam.' : 'Usunięto regułę Windows Firewall.');
    } catch (err) {
      showToast(`Błąd zapory Windows: ${err.message}`);
    } finally {
      $('toggleFirewall').disabled = false;
      $('toggleAllowPublicFw').disabled = false;
      await refreshState(true);
    }
  };

  $('toggleFirewall').addEventListener('change', handleFirewallToggle);
  $('toggleAllowPublicFw').addEventListener('change', () => {
    if ($('toggleFirewall').checked) handleFirewallToggle();
  });

  $('selectInterface').addEventListener('change', async (ev) => {
    await api('/api/config', {
      method: 'POST',
      body: JSON.stringify({ preferred_ip: ev.target.value }),
    });
    await refreshState(true);
    showToast(`Przełączono interfejs LAN na ${ev.target.value}.`);
  });

  $('toggleAutoStart').addEventListener('change', async (ev) => {
    await api('/api/config', {
      method: 'POST',
      body: JSON.stringify({ auto_start_server: ev.target.checked }),
    });
    await refreshState(false);
  });

  $('togglePauseOnObs').addEventListener('change', async (ev) => {
    localPreviewManuallyResumed = false;
    await api('/api/config', {
      method: 'POST',
      body: JSON.stringify({ pause_desktop_preview_when_obs_active: ev.target.checked }),
    });
    await refreshState(false);
  });

  $('btnRenewCert').addEventListener('click', async () => {
    await api('/api/certs/renew', { method: 'POST' });
    await refreshState(false);
    showToast('Odnowiono certyfikat serwera (Root CA bez zmian — iPhone dalej ufa).');
  });

  $('btnOpenCertDir').addEventListener('click', async () => {
    await api('/api/certs/open-folder', { method: 'POST' });
  });

  $('btnRefreshLogs').addEventListener('click', refreshLogs);
  $('btnExportLogs').addEventListener('click', () => {
    window.location.href = '/api/logs/download';
  });

  window.addEventListener('message', (ev) => {
    if (ev.data && ev.data.source === 'phonecam-receiver') {
      receiverTelemetry = { ...receiverTelemetry, ...ev.data };
      renderTelemetry();
    } else if (ev.data && ev.data.source === 'phonecam-snapshot' && ev.data.dataUrl) {
      const a = document.createElement('a');
      const stamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
      a.href = ev.data.dataUrl;
      a.download = `phonecam-${stamp}.png`;
      a.click();
      showToast('Zapisano zrzut klatki PNG.');
    }
  });
}

wireEvents();
refreshState(true);
setInterval(() => refreshState(false), 1500);

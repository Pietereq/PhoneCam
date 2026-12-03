let state = null;
let qrMode = 'pair'; // 'pair' | 'ca'
let receiverLoadedToken = null;
let localPreviewManuallyResumed = false;
let localEffects = {
  mirror: false,
  rotation: 0,
  zoom: 1.0,
  fill_crop: true,
  pan_x: 0,
  pan_y: 0,
  brightness: 100,
  contrast: 100,
  saturation: 100,
  warmth: 0,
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

const I18N = {
  pl: {
    tab_monitor: 'Podgląd',
    tab_network: 'Sieć i Firewall',
    tab_obs: 'Kamera Win i OBS',
    btn_wizard: 'Kreator',
    btn_updates: 'Aktualizacje',
    lbl_pan_x: 'Kadr Poziom (Pan X)',
    lbl_pan_y: 'Kadr Pion (Pan Y)',
    lbl_brightness: 'Jasność',
    lbl_contrast: 'Kontrast',
    lbl_saturation: 'Nasycenie',
    lbl_warmth: 'Temperatura',
    btn_save_preset: 'Zapisz preset',
    set_pause_obs: 'Wstrzymaj podgląd w oknie, gdy OBS jest aktywny',
    set_tray: 'Minimalizuj do zasobnika (System Tray) przy zamknięciu okna',
    set_startup: 'Uruchamiaj PhoneCam automatycznie z Windows',
    set_quit: 'Zamknij całkowicie aplikację i proces w tle',
    btn_quit: 'Zakończ PhoneCam',
    wiz_title: 'Kreator pierwszego uruchomienia PhoneCam v1.0',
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
    lbl_pan_x: 'Frame Pan X',
    lbl_pan_y: 'Frame Pan Y',
    lbl_brightness: 'Brightness',
    lbl_contrast: 'Contrast',
    lbl_saturation: 'Saturation',
    lbl_warmth: 'Warmth',
    btn_save_preset: 'Save Preset',
    set_pause_obs: 'Pause window preview when OBS is active',
    set_tray: 'Minimize to System Tray when closing window',
    set_startup: 'Launch PhoneCam automatically with Windows',
    set_quit: 'Quit PhoneCam completely (stop background server)',
    btn_quit: 'Quit PhoneCam',
    wiz_title: 'PhoneCam v1.0 First-Run Setup Wizard',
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

function renderTelemetry() {
  const pStats = state?.signaling?.phone_stats;
  const connected = Boolean(state?.signaling?.phone_connected);

  if (!connected) {
    $('mRes').textContent = '—';
    $('mFps').textContent = '—';
    $('mBitrate').textContent = '—';
    $('mTransport').textContent = 'Rozłączono';
    $('streamWarning').classList.add('hidden');
    return;
  }

  const w = receiverTelemetry.width || pStats?.width || 0;
  const h = receiverTelemetry.height || pStats?.height || 0;
  const fps = receiverTelemetry.fps || pStats?.fps || 0;
  const dropped = receiverTelemetry.framesDropped || 0;
  $('mRes').textContent = w && h ? `${w}×${h}` : 'Negocjacja...';
  $('mFps').textContent = fps ? `${Number(fps).toFixed(1)} FPS${dropped > 0 ? ` (${dropped} drop)` : ''}` : '—';
  $('mBitrate').textContent =
    receiverTelemetry.bitrateMbps > 0 ? `${receiverTelemetry.bitrateMbps.toFixed(2)} Mbps` : '—';
  $('mTransport').textContent =
    receiverTelemetry.candidateType !== '—'
      ? receiverTelemetry.candidateType
      : `ICE: ${receiverTelemetry.iceState}`;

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
      opt.textContent = `${iface.alias} — ${iface.ip}`;
      opt.selected = iface.ip === currentVal;
      sel.appendChild(opt);
    }
  }

  $('toggleAutoStart').checked = Boolean(state.config.auto_start_server);
  $('togglePauseOnObs').checked = Boolean(state.config.pause_desktop_preview_when_obs_active);
  $('toggleMinimizeTray').checked = Boolean(state.config.minimize_to_tray);
  $('toggleStartup').checked = Boolean(state.config.launch_at_startup);

  // Sync wizard modal status & QR codes
  $('wizNetStatus').textContent = hasWarnings
    ? net.warnings.join(' ')
    : (currentLang === 'en' ? 'Network & Firewall are ready!' : 'Sieć prywatna i reguła zapory są gotowe!');
  $('wizCaQr').innerHTML = state.qr.ca_svg;
  $('wizCaUrl').textContent = state.urls.ca_setup_ip_url;
  $('wizPairQr').innerHTML = state.qr.pair_svg;
  $('wizPairUrl').textContent = state.urls.phone_ip_url;

  // Cert details
  $('certValidTo').textContent = state.certificate.valid_to;
  $('certSan').textContent = [...state.certificate.san_hosts, ...state.certificate.san_ips].join(', ');
  $('certFp').textContent = state.certificate.ca_fingerprint_sha256;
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

  // Quality, FPS & phone-only facing readout
  $('btnQ1080').classList.toggle('active', sig.quality === '1080p');
  $('btnQ720').classList.toggle('active', sig.quality === '720p');
  $('btnFps30').classList.toggle('active', sig.fps_mode === '30');
  $('btnFps60').classList.toggle('active', sig.fps_mode === '60');
  $('btnFpsMax').classList.toggle('active', sig.fps_mode === 'unlocked');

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

  if (!effectsHydrated && state.config.effects) {
    localEffects = { ...localEffects, ...state.config.effects };
    effectsHydrated = true;
    renderEffectsUi();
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
  $('btnFillCrop').textContent = localEffects.fill_crop ? 'Kadr: Wypełnij 16:9' : 'Kadr: Dopasuj';
  $('btnFillCrop').classList.toggle('btn-toggle-on', Boolean(localEffects.fill_crop));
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
  $('btnGoNetwork').addEventListener('click', () => switchTab('network'));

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

  $('btnQ1080').addEventListener('click', async () => {
    await api('/api/camera/quality', { method: 'POST', body: JSON.stringify({ quality: '1080p' }) });
    await refreshState(false);
  });
  $('btnQ720').addEventListener('click', async () => {
    await api('/api/camera/quality', { method: 'POST', body: JSON.stringify({ quality: '720p' }) });
    await refreshState(false);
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
      pan_x: 0,
      pan_y: 0,
      brightness: 100,
      contrast: 100,
      saturation: 100,
      warmth: 0,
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

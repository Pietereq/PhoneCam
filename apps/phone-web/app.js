/** @typedef {'4k' | '1080p' | '720p'} VideoQuality */
/** @typedef {'30' | '60' | 'unlocked'} FpsMode */
/** @typedef {'environment' | 'user'} CameraFacing */

const PROTOCOL_VERSION = 1;

const QUALITY_PROFILES = {
  '4k': { width: 3840, height: 2160, bitrates: { '30': 16_000_000, '60': 20_000_000, unlocked: 24_000_000 } },
  '1080p': { width: 1920, height: 1080, bitrates: { '30': 6_000_000, '60': 10_000_000, unlocked: 14_000_000 } },
  '720p': { width: 1280, height: 720, bitrates: { '30': 3_500_000, '60': 6_000_000, unlocked: 8_500_000 } },
};

/** @type {VideoQuality} */
let selectedQuality = '1080p';
/** @type {FpsMode} */
let selectedFps = '30';
let targetBitrateMbps = 8;
let preferredCodec = 'auto'; // 'auto' | 'h264' | 'vp8' | 'vp9'
let torchEnabled = false;
let gridEnabled = false;
let autoOledEnabled = false;
let autoOledTimer = null;
let tallyState = 'standby'; // 'live' | 'brb' | 'frozen' | 'standby'
/** @type {CameraFacing} */
let selectedFacing = 'environment';
let zoomCap = null;
let currentZoom = 1.0;
let zoomApplyTimer = null;
let isFullscreen = false;
/** @type {MediaStream | null} */
let localStream = null;
/** @type {WebSocket | null} */
let ws = null;
/** @type {string | null} */
let sessionId = null;
/** @type {Map<string, RTCPeerConnection>} */
const peers = new Map();
/** @type {number | null} */
let statsTimer = null;
let wakeLock = null;
let isSwitchingTrack = false;
let userStopped = false;
let reconnectAttempt = 0;
let reconnectTimer = null;
const MAX_RECONNECT_ATTEMPTS = 12;
const TOKEN_STORAGE_KEY = 'phonecam_session_token';
const TRUSTED_TOKEN_KEY = 'phonecam_trusted_token';

function getSavedToken() {
  try { return sessionStorage.getItem(TOKEN_STORAGE_KEY) || ''; } catch { return ''; }
}
function saveToken(token) {
  try {
    if (token) sessionStorage.setItem(TOKEN_STORAGE_KEY, token);
    else sessionStorage.removeItem(TOKEN_STORAGE_KEY);
  } catch {}
}
function getTrustedToken() {
  try { return localStorage.getItem(TRUSTED_TOKEN_KEY) || ''; } catch { return ''; }
}
function saveTrustedToken(token) {
  try {
    if (token) localStorage.setItem(TRUSTED_TOKEN_KEY, token);
    else localStorage.removeItem(TRUSTED_TOKEN_KEY);
  } catch {}
  refreshTrustedUI();
}

const el = {
  viewport: document.getElementById('viewport'),
  video: document.getElementById('localVideo'),
  gridOverlay: document.getElementById('gridOverlay'),
  idleOverlay: document.getElementById('idleOverlay'),
  liveDot: document.getElementById('liveDot'),
  tallyPill: document.getElementById('tallyPill'),
  connState: document.getElementById('connState'),
  envAlert: document.getElementById('envAlert'),
  warnAlert: document.getElementById('warnAlert'),
  pwaTip: document.getElementById('pwaTip'),
  trustedBar: document.getElementById('trustedBar'),
  btnForgetTrusted: document.getElementById('btnForgetTrusted'),
  pairRow: document.getElementById('pairRow'),
  pairCode: document.getElementById('pairCode'),
  chkRememberDevice: document.getElementById('chkRememberDevice'),
  btnStart: document.getElementById('btnStart'),
  btnStop: document.getElementById('btnStop'),
  q4k: document.getElementById('q4k'),
  q1080: document.getElementById('q1080'),
  q720: document.getElementById('q720'),
  fps30: document.getElementById('fps30'),
  fps60: document.getElementById('fps60'),
  fpsMax: document.getElementById('fpsMax'),
  btnTorch: document.getElementById('btnTorch'),
  btnGrid: document.getElementById('btnGrid'),
  btnBlackout: document.getElementById('btnBlackout'),
  chkAutoOled: document.getElementById('chkAutoOled'),
  btnFullscreen: document.getElementById('btnFullscreen'),
  btnFullscreenRow: document.getElementById('btnFullscreenRow'),
  fsBottomHud: document.getElementById('fsBottomHud'),
  fsZoomRow: document.getElementById('fsZoomRow'),
  fsZoomPresets: document.getElementById('fsZoomPresets'),
  fsZoomSlider: document.getElementById('fsZoomSlider'),
  fsBtnFlip: document.getElementById('fsBtnFlip'),
  fsBtnTorch: document.getElementById('fsBtnTorch'),
  fsBtnBlackout: document.getElementById('fsBtnBlackout'),
  fsBtnExit: document.getElementById('fsBtnExit'),
  zoomRangeLabel: document.getElementById('zoomRangeLabel'),
  zoomPresets: document.getElementById('zoomPresets'),
  zoomSlider: document.getElementById('zoomSlider'),
  blackoutOverlay: document.getElementById('blackoutOverlay'),
  blackoutDot: document.getElementById('blackoutDot'),
  blackoutTallyText: document.getElementById('blackoutTallyText'),
  camRear: document.getElementById('camRear'),
  camFront: document.getElementById('camFront'),
  hudQuality: document.getElementById('hudQuality'),
  hudFps: document.getElementById('hudFps'),
  hudZoom: document.getElementById('hudZoom'),
  hudAudio: document.getElementById('hudAudio'),
  teleRes: document.getElementById('teleRes'),
  teleFps: document.getElementById('teleFps'),
  teleZoom: document.getElementById('teleZoom'),
  diagText: document.getElementById('diagText'),
};

const diagLines = [];
function logDiag(msg) {
  const ts = new Date().toLocaleTimeString('pl-PL');
  diagLines.unshift(`[${ts}] ${msg}`);
  if (diagLines.length > 40) diagLines.pop();
  el.diagText.textContent = diagLines.join('\n');
}

function refreshTrustedUI() {
  const hasTrusted = Boolean(getTrustedToken());
  el.trustedBar.classList.toggle('hidden', !hasTrusted);
  if (hasTrusted && !el.pairCode.value.trim()) {
    el.pairRow.classList.add('hidden');
  } else if (!localStream) {
    el.pairRow.classList.remove('hidden');
  }
}

function setTallyState(nextState) {
  tallyState = nextState || 'standby';
  el.viewport.classList.remove('tally-live', 'tally-brb', 'tally-frozen', 'tally-standby');
  el.tallyPill.classList.remove('tally-live', 'tally-brb', 'tally-frozen', 'tally-standby');
  el.blackoutDot.classList.remove('tally-live', 'tally-brb', 'tally-frozen');

  if (!localStream) {
    el.tallyPill.classList.add('hidden');
    return;
  }

  el.tallyPill.classList.remove('hidden');
  el.viewport.classList.add(`tally-${tallyState}`);
  el.tallyPill.classList.add(`tally-${tallyState}`);

  if (tallyState === 'live') {
    el.tallyPill.textContent = 'NA ŻYWO';
    el.blackoutDot.classList.add('tally-live');
    el.blackoutTallyText.textContent = 'PHONECAM · NA ŻYWO';
  } else if (tallyState === 'brb') {
    el.tallyPill.textContent = 'BRB / PRYWATNOŚĆ';
    el.blackoutDot.classList.add('tally-brb');
    el.blackoutTallyText.textContent = 'PHONECAM · ZASŁONA BRB';
  } else if (tallyState === 'frozen') {
    el.tallyPill.textContent = 'ZAMROŻONO';
    el.blackoutDot.classList.add('tally-frozen');
    el.blackoutTallyText.textContent = 'PHONECAM · ZAMROŻONA KLATKA';
  } else {
    el.tallyPill.textContent = 'GOTOWY';
    el.blackoutTallyText.textContent = 'PHONECAM · GOTOWY';
  }
}

function resetAutoOledTimer() {
  if (autoOledTimer) {
    clearTimeout(autoOledTimer);
    autoOledTimer = null;
  }
  if (!autoOledEnabled || !localStream) return;
  autoOledTimer = window.setTimeout(() => {
    if (autoOledEnabled && localStream) {
      el.blackoutOverlay.classList.remove('hidden');
    }
  }, 15000);
}

function setState(label, kind = 'idle') {
  el.connState.textContent = label;
  el.connState.className = `pill pill-${kind}`;
  el.liveDot.classList.toggle('live', kind === 'live');
}

function setWarning(msg) {
  if (!msg) {
    el.warnAlert.classList.add('hidden');
    el.warnAlert.textContent = '';
    return;
  }
  el.warnAlert.textContent = msg;
  el.warnAlert.classList.remove('hidden');
}

function sendSignal(payload) {
  if (!ws || ws.readyState !== WebSocket.OPEN) return;
  ws.send(JSON.stringify({ v: PROTOCOL_VERSION, session_id: sessionId || undefined, ...payload }));
}

function buildVideoConstraints(quality, facing, fpsMode = selectedFps) {
  const p = QUALITY_PROFILES[quality] || QUALITY_PROFILES['1080p'];
  const frameRate =
    fpsMode === 'unlocked'
      ? { ideal: 60, max: 120 }
      : fpsMode === '60'
        ? { ideal: 60 }
        : { ideal: 30 };
  return {
    facingMode: { ideal: facing },
    width: { ideal: p.width },
    height: { ideal: p.height },
    frameRate,
  };
}

function matchesExpectedRes(w, h, targetW, targetH) {
  if (!w || !h) return false;
  return (w === targetW && h === targetH) || (w === targetH && h === targetW);
}

function updateQualityButtons() {
  el.q4k.classList.toggle('active', selectedQuality === '4k');
  el.q1080.classList.toggle('active', selectedQuality === '1080p');
  el.q720.classList.toggle('active', selectedQuality === '720p');
  el.hudQuality.textContent = selectedQuality.toUpperCase();
}

function updateFpsButtons() {
  el.fps30.classList.toggle('active', selectedFps === '30');
  el.fps60.classList.toggle('active', selectedFps === '60');
  el.fpsMax.classList.toggle('active', selectedFps === 'unlocked');
  el.hudFps.textContent = selectedFps === 'unlocked' ? 'MAX FPS' : `${selectedFps} FPS`;
}

function updateTorchButton() {
  el.btnTorch.textContent = torchEnabled ? 'Latarka WŁ.' : 'Latarka';
  el.btnTorch.classList.toggle('active', torchEnabled);
  el.btnTorch.disabled = !localStream || selectedFacing !== 'environment';
  el.fsBtnTorch.textContent = torchEnabled ? 'Latarka WŁ.' : 'Latarka';
}

function renderZoomControls() {
  const containers = [el.zoomPresets, el.fsZoomPresets];
  if (!zoomCap) {
    el.zoomSlider.disabled = true;
    el.fsZoomSlider.disabled = true;
    el.fsZoomRow.classList.add('hidden');
    el.zoomRangeLabel.textContent = localStream
      ? 'Brak sprzętowego zoomu na tym obiektywie'
      : 'Uruchom kamerę';
    for (const c of containers) c.innerHTML = '';
    el.hudZoom.textContent = '1.0×';
    el.teleZoom.textContent = '1.0×';
    return;
  }

  const minZ = zoomCap.min;
  const maxZ = Math.min(zoomCap.max, 10);
  const stepZ = zoomCap.step && zoomCap.step > 0 ? Math.min(zoomCap.step, 0.1) : 0.1;

  el.zoomSlider.disabled = false;
  el.fsZoomSlider.disabled = false;
  el.fsZoomRow.classList.remove('hidden');

  for (const s of [el.zoomSlider, el.fsZoomSlider]) {
    s.min = String(minZ);
    s.max = String(maxZ);
    s.step = String(stepZ);
    s.value = String(currentZoom);
  }

  el.zoomRangeLabel.textContent = `${currentZoom.toFixed(1)}× (zakres ${minZ.toFixed(1)}×–${maxZ.toFixed(1)}×)`;
  el.hudZoom.textContent = `${currentZoom.toFixed(1)}×`;
  el.teleZoom.textContent = `${currentZoom.toFixed(1)}×`;

  const candidates = [0.5, 1, 2, 3, 5, 8];
  const presets = candidates.filter((v) => v >= minZ - 0.05 && v <= maxZ + 0.05);
  if (presets.length === 0) presets.push(Number(minZ.toFixed(1)), Number(maxZ.toFixed(1)));

  for (const container of containers) {
    container.innerHTML = '';
    for (const val of presets) {
      const clamped = Math.max(minZ, Math.min(maxZ, val));
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'zoom-pill' + (Math.abs(currentZoom - clamped) < 0.15 ? ' active' : '');
      btn.textContent = `${val}×`;
      btn.addEventListener('click', (e) => {
        e.stopPropagation();
        applyHardwareZoom(clamped);
      });
      container.appendChild(btn);
    }
  }
}

function syncZoomCapabilitiesFromTrack() {
  zoomCap = null;
  currentZoom = 1.0;
  if (!localStream) {
    renderZoomControls();
    return;
  }
  const track = localStream.getVideoTracks()[0];
  if (!track) {
    renderZoomControls();
    return;
  }
  try {
    const caps = typeof track.getCapabilities === 'function' ? track.getCapabilities() : {};
    const settings = typeof track.getSettings === 'function' ? track.getSettings() : {};
    if (caps && caps.zoom && typeof caps.zoom.min === 'number' && typeof caps.zoom.max === 'number' && caps.zoom.max > caps.zoom.min) {
      zoomCap = {
        min: caps.zoom.min,
        max: caps.zoom.max,
        step: caps.zoom.step || 0.1,
      };
      currentZoom = typeof settings.zoom === 'number' ? settings.zoom : Math.max(zoomCap.min, 1.0);
      logDiag(`Wykryto sprzętowy zoom obiektywu: ${zoomCap.min}× – ${zoomCap.max}× (aktualny: ${currentZoom.toFixed(1)}×)`);
    } else {
      logDiag('Aktywny obiektyw nie zgłasza zakresu zoom w getCapabilities().');
    }
  } catch (e) {
    logDiag(`Błąd odczytu getCapabilities().zoom: ${e?.message || e}`);
  }
  renderZoomControls();
}

async function applyHardwareZoom(nextZoom) {
  if (!zoomCap || !localStream) return;
  const maxZ = Math.min(zoomCap.max, 10);
  const clamped = Math.max(zoomCap.min, Math.min(maxZ, Number(nextZoom)));
  currentZoom = clamped;
  renderZoomControls();

  const track = localStream.getVideoTracks()[0];
  if (!track || !track.applyConstraints) return;

  if (zoomApplyTimer) clearTimeout(zoomApplyTimer);
  zoomApplyTimer = setTimeout(async () => {
    try {
      await track.applyConstraints({ advanced: [{ zoom: clamped }] });
    } catch {
      try {
        await track.applyConstraints({ zoom: clamped });
      } catch (e2) {
        logDiag(`Safari nie przyjęło zoom=${clamped.toFixed(2)}: ${e2?.name || e2}`);
      }
    }
    reportTrackSettings();
  }, 25);
}

function setFullscreenMode(enabled) {
  isFullscreen = Boolean(enabled);
  el.viewport.classList.toggle('fullscreen', isFullscreen);
  el.viewport.classList.remove('hud-hidden');
  document.body.classList.toggle('fs-locked', isFullscreen);
  el.fsBottomHud.classList.toggle('hidden', !isFullscreen);
  el.btnFullscreen.textContent = isFullscreen ? 'Wyjdź' : 'Pełny ekran';
}

function updateFacingButtons() {
  el.camRear.classList.toggle('active', selectedFacing === 'environment');
  el.camFront.classList.toggle('active', selectedFacing === 'user');
}

async function acquireWakeLock() {
  try {
    if ('wakeLock' in navigator) {
      wakeLock = await navigator.wakeLock.request('screen');
      wakeLock.addEventListener('release', () => {
        wakeLock = null;
        if (localStream && document.visibilityState === 'visible') {
          setTimeout(acquireWakeLock, 500);
        }
      });
      logDiag('Aktywowano Screen Wake Lock (ekran nie wyłączy się podczas transmisji).');
    }
  } catch {
    // Optional on older iOS versions
  }
}

async function releaseWakeLock() {
  try {
    if (wakeLock) {
      await wakeLock.release();
      wakeLock = null;
    }
  } catch {}
}

function applyCodecPreference(pc) {
  if (!preferredCodec || preferredCodec === 'auto') return;
  if (typeof RTCRtpSender === 'undefined' || !RTCRtpSender.getCapabilities) return;
  try {
    const caps = RTCRtpSender.getCapabilities('video');
    if (!caps || !caps.codecs) return;
    const wanted = `video/${preferredCodec.toLowerCase()}`;
    const preferred = caps.codecs.filter((c) => c.mimeType.toLowerCase() === wanted);
    const others = caps.codecs.filter((c) => c.mimeType.toLowerCase() !== wanted);
    if (preferred.length === 0) return;
    for (const t of pc.getTransceivers()) {
      if (t.sender && t.sender.track && t.sender.track.kind === 'video' && typeof t.setCodecPreferences === 'function') {
        t.setCodecPreferences([...preferred, ...others]);
        logDiag(`Ustawiono preferowany kodek wideo: ${preferredCodec.toUpperCase()}`);
      }
    }
  } catch (e) {
    logDiag(`Uwaga setCodecPreferences: ${e?.message || e}`);
  }
}

async function applyBitratePreference(pc) {
  const defaultBr = (QUALITY_PROFILES[selectedQuality]?.bitrates?.[selectedFps]) || 6_000_000;
  const targetBitrate = targetBitrateMbps > 0 ? targetBitrateMbps * 1_000_000 : defaultBr;
  const sender = pc.getSenders().find((s) => s.track && s.track.kind === 'video');
  if (!sender || !sender.getParameters || !sender.setParameters) return;
  try {
    const params = sender.getParameters();
    if (!params.encodings || params.encodings.length === 0) {
      params.encodings = [{}];
    }
    params.encodings[0].maxBitrate = targetBitrate;
    if (selectedFps === 'unlocked') {
      delete params.encodings[0].maxFramerate;
    } else {
      params.encodings[0].maxFramerate = Number(selectedFps);
    }
    await sender.setParameters(params);
  } catch (e) {
    logDiag(`Uwaga: Safari nie przyjęło setParameters bitrate (${e?.name || e}).`);
  }
}

async function applyTorch(enabled, notifyServer) {
  torchEnabled = Boolean(enabled);
  if (notifyServer) {
    sendSignal({ type: 'torch_changed', enabled: torchEnabled });
  }
  updateTorchButton();
  if (!localStream || selectedFacing !== 'environment') return;
  const track = localStream.getVideoTracks()[0];
  if (!track || !track.applyConstraints) return;
  try {
    await track.applyConstraints({ advanced: [{ torch: torchEnabled }] });
    logDiag(`Latarka LED: ${torchEnabled ? 'WŁ.' : 'WYŁ.'}`);
  } catch {
    torchEnabled = false;
    updateTorchButton();
    setWarning('Safari na tym obiektywie nie udostępnia sterowania latarką LED przez przeglądarkę.');
  }
}

async function changeFps(nextFps, notifyServer) {
  selectedFps = nextFps;
  updateFpsButtons();
  if (notifyServer) {
    sendSignal({ type: 'fps_changed', fps_mode: nextFps });
  }
  if (!localStream) return;
  const track = localStream.getVideoTracks()[0];
  if (!track) return;

  const constraints = buildVideoConstraints(selectedQuality, selectedFacing, selectedFps);
  logDiag(`Zmiana FPS -> ${selectedFps} (applyConstraints)`);
  try {
    await track.applyConstraints(constraints);
    await new Promise((r) => setTimeout(r, 200));
    for (const pc of peers.values()) {
      await applyBitratePreference(pc);
    }
    reportTrackSettings();
  } catch (e) {
    logDiag(`applyConstraints FPS błąd (${e?.name}), odtwarzam strumień...`);
    try {
      await switchCameraStreamSafely();
    } catch (err2) {
      setWarning(`Nie udało się zmienić FPS na ${selectedFps}: ${err2?.message || err2}`);
    }
  }
}

function reportTrackSettings() {
  if (!localStream) {
    el.teleRes.textContent = '—';
    el.teleFps.textContent = '—';
    el.teleZoom.textContent = '1.0×';
    return;
  }
  const track = localStream.getVideoTracks()[0];
  const audioTracks = localStream.getAudioTracks().length;
  el.hudAudio.textContent = audioTracks === 0 ? 'AUDIO WYŁ.' : `AUDIO: ${audioTracks}`;
  if (!track) return;

  const s = track.getSettings ? track.getSettings() : {};
  const w = s.width || el.video.videoWidth || null;
  const h = s.height || el.video.videoHeight || null;
  const fps = typeof s.frameRate === 'number' ? Number(s.frameRate.toFixed(1)) : null;
  const actualZoom = typeof s.zoom === 'number' ? Number(s.zoom.toFixed(2)) : currentZoom;

  el.teleRes.textContent = w && h ? `${w}×${h}` : '—';
  el.teleFps.textContent = fps ? `${fps} FPS` : '—';
  el.teleZoom.textContent = `${actualZoom.toFixed(1)}×`;
  el.hudZoom.textContent = `${actualZoom.toFixed(1)}×`;

  const target = QUALITY_PROFILES[selectedQuality] || QUALITY_PROFILES['1080p'];
  let warning = null;
  if (w && h && !matchesExpectedRes(w, h, target.width, target.height)) {
    warning = `Wybrano ${selectedQuality.toUpperCase()} (${target.width}×${target.height}), ale Safari zwróciło ${w}×${h}.`;
  }
  setWarning(warning);

  sendSignal({
    type: 'phone_stats',
    width: w,
    height: h,
    fps,
    facing: s.facingMode || selectedFacing,
    zoom: actualZoom,
    requested_quality: selectedQuality,
    audio_tracks: audioTracks,
    warning,
  });
}

async function openCameraStream() {
  const constraints = {
    video: buildVideoConstraints(selectedQuality, selectedFacing),
    audio: false,
  };
  const stream = await navigator.mediaDevices.getUserMedia(constraints);
  const track = stream.getVideoTracks()[0];
  if (track) {
    track.addEventListener('ended', () => {
      if (isSwitchingTrack) return;
      logDiag('Ścieżka kamery została zakończona przez system.');
      stopAll('Ścieżka kamery zakończona przez iOS');
    });
  }
  return stream;
}

async function switchCameraStreamSafely() {
  isSwitchingTrack = true;
  try {
    if (localStream) {
      for (const t of localStream.getTracks()) {
        try { t.stop(); } catch {}
      }
      localStream = null;
      el.video.srcObject = null;
      await new Promise((r) => setTimeout(r, 140));
    }

    const newStream = await openCameraStream();
    const newTrack = newStream.getVideoTracks()[0];
    localStream = newStream;
    el.video.srcObject = newStream;
    try { await el.video.play(); } catch {}

    for (const [receiverId, pc] of peers.entries()) {
      const sender = pc.getSenders().find((s) => !s.track || s.track.kind === 'video');
      if (sender && newTrack) {
        try {
          await sender.replaceTrack(newTrack);
          await applyBitratePreference(pc);
        } catch (e) {
          logDiag(`Błąd replaceTrack dla ${receiverId}: ${e?.message || e}`);
        }
      }
    }

    syncZoomCapabilitiesFromTrack();
    reportTrackSettings();
  } finally {
    isSwitchingTrack = false;
  }
}

async function changeQuality(nextQuality, notifyServer) {
  selectedQuality = nextQuality;
  updateQualityButtons();
  if (notifyServer) {
    sendSignal({ type: 'quality_changed', quality: nextQuality });
  }
  if (!localStream) return;

  const track = localStream.getVideoTracks()[0];
  if (!track) return;

  const constraints = buildVideoConstraints(selectedQuality, selectedFacing);
  logDiag(`Zmiana jakości -> ${selectedQuality} (applyConstraints)`);
  try {
    await track.applyConstraints(constraints);
    await new Promise((r) => setTimeout(r, 250));
    const s = track.getSettings ? track.getSettings() : {};
    const target = QUALITY_PROFILES[selectedQuality] || QUALITY_PROFILES['1080p'];
    if (matchesExpectedRes(s.width, s.height, target.width, target.height)) {
      for (const pc of peers.values()) {
        await applyBitratePreference(pc);
      }
      reportTrackSettings();
      logDiag(`applyConstraints() OK: ${s.width}×${s.height}`);
      return;
    }
    logDiag(`applyConstraints() zwróciło ${s.width}×${s.height}, przechodzę na replaceTrack()...`);
    await switchCameraStreamSafely();
  } catch (e) {
    logDiag(`applyConstraints() błąd (${e?.name}), używam replaceTrack()...`);
    try {
      await switchCameraStreamSafely();
    } catch (err2) {
      setWarning(`Nie udało się zmienić jakości na ${selectedQuality}: ${err2?.message || err2}`);
    }
  }
}

async function changeFacing(nextFacing, notifyServer) {
  if (selectedFacing === nextFacing && localStream) return;
  selectedFacing = nextFacing;
  updateFacingButtons();
  if (notifyServer) {
    sendSignal({ type: 'camera_switch', facing: nextFacing });
  }
  if (!localStream) return;

  logDiag(`Przełączanie aparatu na telefonie -> ${nextFacing}`);
  try {
    await switchCameraStreamSafely();
  } catch (e) {
    setWarning(`Nie udało się przełączyć aparatu: ${e?.message || e}`);
  }
}

async function createPeerForReceiver(receiverId, kind) {
  closePeer(receiverId);
  if (!localStream) return;

  const pc = new RTCPeerConnection({ iceServers: [] });
  peers.set(receiverId, pc);

  const videoTrack = localStream.getVideoTracks()[0];
  if (videoTrack) {
    pc.addTrack(videoTrack, localStream);
  }
  applyCodecPreference(pc);

  pc.onicecandidate = (ev) => {
    if (ev.candidate) {
      sendSignal({
        type: 'ice_candidate',
        receiver_id: receiverId,
        candidate: ev.candidate.toJSON(),
      });
    }
  };

  pc.oniceconnectionstatechange = () => {
    const st = pc.iceConnectionState;
    logDiag(`ICE [${kind}:${receiverId}]: ${st}`);
    if (st === 'connected' || st === 'completed') {
      setState('Połączono (LAN)', 'live');
      setWarning('');
      applyBitratePreference(pc);
    } else if (st === 'failed') {
      setWarning(
        'Połączenie bezpośrednie WebRTC (LAN) nie powiodło się. Sprawdź czy telefon i PC są w tej samej sieci Wi-Fi/LAN oraz czy router nie blokuje komunikacji między urządzeniami (AP Isolation).'
      );
      setState('Błąd ICE', 'err');
    }
  };

  try {
    const offer = await pc.createOffer({ offerToReceiveAudio: false, offerToReceiveVideo: false });
    await pc.setLocalDescription(offer);
    sendSignal({
      type: 'offer',
      receiver_id: receiverId,
      sdp: pc.localDescription,
    });
    logDiag(`Wysłano ofertę SDP do odbiornika ${kind}:${receiverId}`);
  } catch (e) {
    logDiag(`Błąd tworzenia oferty SDP: ${e?.message || e}`);
  }
}

function closePeer(receiverId) {
  const existing = peers.get(receiverId);
  if (existing) {
    try { existing.close(); } catch {}
    peers.delete(receiverId);
  }
}

function closeAllPeers() {
  for (const id of Array.from(peers.keys())) {
    closePeer(id);
  }
}

function connectSignaling(code) {
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
  const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  const wsUrl = `${wsProto}//${window.location.host}/ws?role=phone`;
  setState(reconnectAttempt > 0 ? `Wznawianie (${reconnectAttempt}/${MAX_RECONNECT_ATTEMPTS})...` : 'Parowanie...', 'warn');
  logDiag(`Łączenie z serwerem sygnalizacyjnym: ${wsUrl}`);

  ws = new WebSocket(wsUrl);
  ws.onopen = () => {
    const isStandalone = window.matchMedia?.('(display-mode: standalone)').matches || window.navigator.standalone;
    const ua = navigator.userAgent.includes('iPhone')
      ? (isStandalone ? 'iPhone PWA' : 'iPhone Safari')
      : 'Przeglądarka mobilna';
    const savedToken = getSavedToken();
    const trustedToken = getTrustedToken();
    if (savedToken) {
      logDiag('Używam zapisanego tokena sesji do ponownego połączenia...');
      sendSignal({ type: 'reconnect_request', token: savedToken, device_label: ua });
    } else if (trustedToken) {
      logDiag('Używam zapamiętanego zaufanego urządzenia (1-klik bez QR)...');
      sendSignal({ type: 'trusted_pair_request', trusted_token: trustedToken, device_label: ua });
    } else {
      sendSignal({
        type: 'pair_request',
        code: code.trim().toUpperCase(),
        device_label: ua,
        remember_device: Boolean(el.chkRememberDevice?.checked),
      });
    }
  };

  ws.onmessage = async (ev) => {
    let msg;
    try { msg = JSON.parse(ev.data); } catch { return; }

    switch (msg.type) {
      case 'pair_accepted':
        reconnectAttempt = 0;
        sessionId = msg.session_id || null;
        if (msg.token) saveToken(msg.token);
        if (msg.trusted_token) {
          saveTrustedToken(msg.trusted_token);
          logDiag('Zapisano zaufane urządzenie — następne połączenia bez skanowania QR!');
        }
        if (msg.quality) {
          selectedQuality = msg.quality;
          updateQualityButtons();
        }
        if (msg.fps_mode) {
          selectedFps = msg.fps_mode;
          updateFpsButtons();
        }
        if (typeof msg.target_bitrate_mbps === 'number') {
          targetBitrateMbps = msg.target_bitrate_mbps;
        }
        if (msg.preferred_codec) {
          preferredCodec = msg.preferred_codec;
        }
        setTallyState(msg.tally_state || 'standby');
        setState('Połączono', 'live');
        el.pairRow.classList.add('hidden');
        logDiag(`Parowanie zaakceptowane (docelowy bitrate: ${targetBitrateMbps} Mbps, kodek: ${preferredCodec}).`);
        reportTrackSettings();
        if (statsTimer) clearInterval(statsTimer);
        statsTimer = window.setInterval(reportTrackSettings, 2000);
        resetAutoOledTimer();
        break;

      case 'receiver_ready':
        await createPeerForReceiver(msg.receiver_id, msg.kind);
        break;

      case 'receiver_gone':
        closePeer(msg.receiver_id);
        logDiag(`Odbiornik ${msg.receiver_id} rozłączył się.`);
        break;

      case 'answer': {
        const pc = peers.get(msg.receiver_id);
        if (pc && msg.sdp) {
          await pc.setRemoteDescription(new RTCSessionDescription(msg.sdp));
          logDiag(`Odebrano SDP answer od ${msg.receiver_id}`);
        }
        break;
      }

      case 'ice_candidate': {
        const pc = peers.get(msg.receiver_id);
        if (pc && msg.candidate) {
          try { await pc.addIceCandidate(new RTCIceCandidate(msg.candidate)); } catch {}
        }
        break;
      }

      case 'quality_changed':
        if (msg.quality && msg.quality !== selectedQuality) {
          await changeQuality(msg.quality, false);
        }
        break;

      case 'fps_changed':
        if (msg.fps_mode && msg.fps_mode !== selectedFps) {
          await changeFps(msg.fps_mode, false);
        }
        break;

      case 'bitrate_changed':
        if (typeof msg.target_bitrate_mbps === 'number') {
          targetBitrateMbps = msg.target_bitrate_mbps;
          logDiag(`Zmieniono docelowy bitrate na ${targetBitrateMbps} Mbps.`);
          for (const pc of peers.values()) {
            await applyBitratePreference(pc);
          }
        }
        break;

      case 'codec_changed':
        if (msg.preferred_codec) {
          preferredCodec = msg.preferred_codec;
          logDiag(`Ustawiono preferowany kodek na ${preferredCodec.toUpperCase()} (zostanie użyty przy kolejnej negocjacji).`);
        }
        break;

      case 'tally_state':
        setTallyState(msg.state || 'standby');
        break;

      case 'torch_changed':
        if (typeof msg.enabled === 'boolean' && msg.enabled !== torchEnabled) {
          await applyTorch(msg.enabled, false);
        }
        break;

      case 'camera_switch':
        break;

      case 'session_close':
        logDiag(`Sesja zamknięta przez komputer: ${msg.reason || ''}`);
        saveToken('');
        stopAll(msg.reason || 'Rozłączono przez komputer', false);
        break;

      case 'error':
        logDiag(`Błąd serwera [${msg.code}]: ${msg.message}`);
        if (msg.code === 'TOKEN_EXPIRED') {
          saveToken('');
          const trustedToken = getTrustedToken();
          if (trustedToken && ws && ws.readyState === WebSocket.OPEN) {
            sendSignal({ type: 'trusted_pair_request', trusted_token: trustedToken, device_label: 'iPhone Safari' });
            break;
          }
          const fallbackCode = el.pairCode.value.trim().toUpperCase();
          if (fallbackCode.length >= 4 && ws && ws.readyState === WebSocket.OPEN) {
            sendSignal({
              type: 'pair_request',
              code: fallbackCode,
              device_label: 'iPhone Safari',
              remember_device: Boolean(el.chkRememberDevice?.checked),
            });
            break;
          }
        }
        if (msg.code === 'TRUSTED_TOKEN_REVOKED') {
          saveTrustedToken('');
          const fallbackCode = el.pairCode.value.trim().toUpperCase();
          if (fallbackCode.length >= 4 && ws && ws.readyState === WebSocket.OPEN) {
            sendSignal({
              type: 'pair_request',
              code: fallbackCode,
              device_label: 'iPhone Safari',
              remember_device: Boolean(el.chkRememberDevice?.checked),
            });
            break;
          }
        }
        setWarning(`${msg.message || 'Błąd połączenia'} (${msg.code || 'ERROR'})`);
        setState('Błąd', 'err');
        if (
          msg.code === 'INVALID_CODE' ||
          msg.code === 'CODE_EXPIRED' ||
          msg.code === 'SESSION_ACTIVE' ||
          msg.code === 'TOKEN_EXPIRED' ||
          msg.code === 'TRUSTED_TOKEN_REVOKED'
        ) {
          saveToken('');
          el.pairRow.classList.remove('hidden');
          stopAll(msg.message, false);
        }
        break;
    }
  };

  ws.onerror = () => {
    logDiag('Błąd połączenia WebSocket.');
  };

  ws.onclose = () => {
    ws = null;
    if (
      localStream &&
      !userStopped &&
      (getSavedToken() || getTrustedToken()) &&
      reconnectAttempt < MAX_RECONNECT_ATTEMPTS
    ) {
      closeAllPeers();
      reconnectAttempt += 1;
      const delayMs = Math.min(8000, 1000 + reconnectAttempt * 800);
      setState(`Wznawianie (${reconnectAttempt}/${MAX_RECONNECT_ATTEMPTS})...`, 'warn');
      logDiag(`Utracono połączenie z PC — automatyczna próba wznowienia za ${(delayMs / 1000).toFixed(1)} s...`);
      reconnectTimer = window.setTimeout(() => {
        if (localStream && !userStopped) {
          connectSignaling(el.pairCode.value);
        }
      }, delayMs);
      return;
    }
    if (localStream) {
      setState('Rozłączono', 'idle');
      logDiag('Połączenie z serwerem zostało przerwane.');
      stopAll('Utracono połączenie z serwerem PC', false);
    }
  };
}

async function startCameraAndPair() {
  const code = el.pairCode.value.trim().toUpperCase();
  const savedToken = getSavedToken();
  const trustedToken = getTrustedToken();
  if (!savedToken && !trustedToken && code.length < 4) {
    setWarning('Wpisz 6-znakowy kod parowania z ekranu komputera lub zeskanuj nowy kod QR.');
    el.pairRow.classList.remove('hidden');
    return;
  }

  userStopped = false;
  reconnectAttempt = 0;
  setWarning('');
  el.btnStart.disabled = true;
  setState('Uruchamianie...', 'warn');

  try {
    localStream = await openCameraStream();
    el.video.srcObject = localStream;
    try { await el.video.play(); } catch (playErr) {
      logDiag(`Uwaga video.play(): ${playErr?.message || playErr}`);
    }
    el.idleOverlay.classList.add('hidden');
    el.btnStop.disabled = false;
    updateTorchButton();
    syncZoomCapabilitiesFromTrack();
    setTallyState('standby');
    await acquireWakeLock();
    reportTrackSettings();
    connectSignaling(code);
  } catch (err) {
    el.btnStart.disabled = false;
    setState('Błąd kamery', 'err');
    setWarning(`Brak dostępu do kamery (${err?.name || 'Error'}): ${err?.message || err}`);
    logDiag(`Błąd getUserMedia: ${err?.name} — ${err?.message}`);
  }
}

function stopAll(reason = 'Zatrzymano przez użytkownika', notify = true) {
  userStopped = true;
  reconnectAttempt = 0;
  if (reconnectTimer) { clearTimeout(reconnectTimer); reconnectTimer = null; }
  if (autoOledTimer) { clearTimeout(autoOledTimer); autoOledTimer = null; }
  if (statsTimer) { clearInterval(statsTimer); statsTimer = null; }
  if (notify && ws && ws.readyState === WebSocket.OPEN) {
    sendSignal({ type: 'session_close', reason });
  }
  closeAllPeers();
  if (ws) {
    try { ws.onclose = null; ws.close(); } catch {}
    ws = null;
  }
  if (localStream) {
    const tracks = localStream.getTracks();
    for (const t of tracks) t.stop();
    localStream = null;
    logDiag(`Zamknięto wszystkie ścieżki kamery (${tracks.length} via track.stop()).`);
  }
  sessionId = null;
  el.video.srcObject = null;
  el.idleOverlay.classList.remove('hidden');
  el.btnStart.disabled = false;
  el.btnStop.disabled = true;
  torchEnabled = false;
  updateTorchButton();
  setTallyState('standby');
  refreshTrustedUI();
  setState('Rozłączono', 'idle');
  el.teleRes.textContent = '—';
  el.teleFps.textContent = '—';
  el.teleZoom.textContent = '1.0×';
  zoomCap = null;
  currentZoom = 1.0;
  renderZoomControls();
  if (isFullscreen) setFullscreenMode(false);
  el.blackoutOverlay.classList.add('hidden');
  releaseWakeLock();
}

function init() {
  window.addEventListener('error', (ev) => {
    setWarning(`Błąd strony: ${ev.message || 'Nieznany błąd JS'}`);
    logDiag(`window.error: ${ev.message}`);
  });
  window.addEventListener('unhandledrejection', (ev) => {
    setWarning(`Błąd operacji: ${ev.reason?.message || ev.reason || 'Promise rejected'}`);
    logDiag(`unhandledrejection: ${ev.reason}`);
  });

  if (!window.isSecureContext || !navigator.mediaDevices?.getUserMedia) {
    el.envAlert.textContent =
      'Ta strona wymaga zaufanego połączenia HTTPS. Zainstaluj lokalny profil CA PhoneCam i otwórz adres https://.';
    el.envAlert.classList.remove('hidden');
    el.btnStart.disabled = true;
  }

  // Show PWA hint in normal Safari (hidden once installed as standalone PWA)
  const isStandalone = window.matchMedia?.('(display-mode: standalone)').matches || window.navigator.standalone;
  if (!isStandalone && /iPhone|iPad/i.test(navigator.userAgent)) {
    el.pwaTip.classList.remove('hidden');
  }

  const params = new URLSearchParams(window.location.search);
  const pairFromQr = params.get('pair');
  if (pairFromQr) {
    el.pairCode.value = pairFromQr.toUpperCase();
  }
  refreshTrustedUI();

  el.btnForgetTrusted.addEventListener('click', () => {
    saveTrustedToken('');
    el.pairRow.classList.remove('hidden');
  });

  el.btnStart.addEventListener('click', startCameraAndPair);
  el.btnStop.addEventListener('click', () => stopAll('Przycisk Zatrzymaj kamerę', true));
  el.q4k.addEventListener('click', () => changeQuality('4k', true));
  el.q1080.addEventListener('click', () => changeQuality('1080p', true));
  el.q720.addEventListener('click', () => changeQuality('720p', true));
  el.fps30.addEventListener('click', () => changeFps('30', true));
  el.fps60.addEventListener('click', () => changeFps('60', true));
  el.fpsMax.addEventListener('click', () => changeFps('unlocked', true));
  el.btnTorch.addEventListener('click', () => applyTorch(!torchEnabled, true));
  el.btnGrid.addEventListener('click', () => {
    gridEnabled = !gridEnabled;
    el.btnGrid.classList.toggle('active', gridEnabled);
    el.gridOverlay.classList.toggle('hidden', !gridEnabled);
  });
  el.chkAutoOled.addEventListener('change', () => {
    autoOledEnabled = el.chkAutoOled.checked;
    resetAutoOledTimer();
  });

  el.camRear.addEventListener('click', () => {
    torchEnabled = false;
    changeFacing('environment', true).then(updateTorchButton);
  });
  el.camFront.addEventListener('click', () => {
    torchEnabled = false;
    changeFacing('user', true).then(updateTorchButton);
  });

  el.btnFullscreen.addEventListener('click', (e) => {
    e.stopPropagation();
    setFullscreenMode(!isFullscreen);
  });
  el.btnFullscreenRow.addEventListener('click', () => setFullscreenMode(!isFullscreen));
  el.fsBtnExit.addEventListener('click', (e) => {
    e.stopPropagation();
    setFullscreenMode(false);
  });
  el.fsBtnFlip.addEventListener('click', (e) => {
    e.stopPropagation();
    torchEnabled = false;
    const next = selectedFacing === 'environment' ? 'user' : 'environment';
    changeFacing(next, true).then(updateTorchButton);
  });
  el.fsBtnTorch.addEventListener('click', (e) => {
    e.stopPropagation();
    applyTorch(!torchEnabled, true);
  });
  el.fsBtnBlackout.addEventListener('click', (e) => {
    e.stopPropagation();
    el.blackoutOverlay.classList.remove('hidden');
  });

  el.video.addEventListener('click', () => {
    if (isFullscreen) el.viewport.classList.toggle('hud-hidden');
    resetAutoOledTimer();
  });

  el.zoomSlider.addEventListener('input', (e) => applyHardwareZoom(Number(e.target.value)));
  el.fsZoomSlider.addEventListener('input', (e) => {
    e.stopPropagation();
    applyHardwareZoom(Number(e.target.value));
  });

  let pinchStartDist = 0;
  let pinchStartZoom = 1.0;
  el.viewport.addEventListener('touchstart', (e) => {
    resetAutoOledTimer();
    if (e.touches.length === 2 && zoomCap) {
      const dx = e.touches[0].clientX - e.touches[1].clientX;
      const dy = e.touches[0].clientY - e.touches[1].clientY;
      pinchStartDist = Math.hypot(dx, dy);
      pinchStartZoom = currentZoom;
    }
  }, { passive: true });
  el.viewport.addEventListener('touchmove', (e) => {
    if (e.touches.length === 2 && zoomCap && pinchStartDist > 10) {
      e.preventDefault();
      const dx = e.touches[0].clientX - e.touches[1].clientX;
      const dy = e.touches[0].clientY - e.touches[1].clientY;
      const ratio = Math.hypot(dx, dy) / pinchStartDist;
      applyHardwareZoom(pinchStartZoom * ratio);
    }
  }, { passive: false });

  let lastTapMs = 0;
  el.btnBlackout.addEventListener('click', () => el.blackoutOverlay.classList.remove('hidden'));
  el.blackoutOverlay.addEventListener('click', () => {
    const now = Date.now();
    if (now - lastTapMs < 450) {
      el.blackoutOverlay.classList.add('hidden');
      lastTapMs = 0;
      resetAutoOledTimer();
    } else {
      lastTapMs = now;
    }
  });

  document.addEventListener('touchstart', resetAutoOledTimer, { passive: true });
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible' && localStream) {
      acquireWakeLock();
    }
  });
  window.addEventListener('online', () => {
    if (localStream && !userStopped && (!ws || ws.readyState !== WebSocket.OPEN) && (getSavedToken() || getTrustedToken())) {
      logDiag('Sieć Wi-Fi wróciła — natychmiastowe wznawianie połączenia...');
      connectSignaling(el.pairCode.value);
    }
  });

  updateQualityButtons();
  updateFpsButtons();
  updateTorchButton();
  renderZoomControls();

  el.video.addEventListener('loadedmetadata', reportTrackSettings);
  el.video.addEventListener('resize', reportTrackSettings);
  window.addEventListener('pagehide', () => stopAll('Zamknięcie karty Safari', true));
}

init();

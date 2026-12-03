/** @typedef {'1080p' | '720p'} VideoQuality */
/** @typedef {'environment' | 'user'} CameraFacing */

const QUALITY_PROFILES = {
  '1080p': { width: 1920, height: 1080, frameRate: 30, label: '1080p (1920×1080 @ 30 FPS)' },
  '720p': { width: 1280, height: 720, frameRate: 30, label: '720p (1280×720 @ 30 FPS)' },
};

/** @type {VideoQuality} */
let selectedQuality = '1080p';
/** @type {CameraFacing} */
let selectedFacing = 'environment';
/** @type {MediaStream | null} */
let currentStream = null;

const el = {
  video: document.getElementById('preview'),
  placeholder: document.getElementById('videoPlaceholder'),
  statusBadge: document.getElementById('statusBadge'),
  securityBanner: document.getElementById('securityBanner'),
  warningBox: document.getElementById('warningBox'),
  btnStart: document.getElementById('btnStart'),
  btnStop: document.getElementById('btnStop'),
  btn1080p: document.getElementById('btn1080p'),
  btn720p: document.getElementById('btn720p'),
  btnRear: document.getElementById('btnRear'),
  btnFront: document.getElementById('btnFront'),
  metricTarget: document.getElementById('metricTarget'),
  metricSettings: document.getElementById('metricSettings'),
  metricVideo: document.getElementById('metricVideo'),
  metricFps: document.getElementById('metricFps'),
  metricFacing: document.getElementById('metricFacing'),
  metricAudio: document.getElementById('metricAudio'),
  rawSettings: document.getElementById('rawSettings'),
  eventLog: document.getElementById('eventLog'),
};

function logEvent(message) {
  const ts = new Date().toLocaleTimeString('pl-PL');
  el.eventLog.textContent = `[${ts}] ${message}\n` + el.eventLog.textContent;
}

function setStatus(text, kind) {
  el.statusBadge.textContent = text;
  el.statusBadge.className = `badge badge-${kind}`;
}

function showWarning(message) {
  if (!message) {
    el.warningBox.classList.add('hidden');
    el.warningBox.textContent = '';
    return;
  }
  el.warningBox.textContent = message;
  el.warningBox.classList.remove('hidden');
}

function buildVideoConstraints(quality, facing) {
  const profile = QUALITY_PROFILES[quality];
  return {
    facingMode: { ideal: facing },
    width: { ideal: profile.width },
    height: { ideal: profile.height },
    frameRate: { ideal: profile.frameRate },
  };
}

function checkEnvironment() {
  const isSecure = window.isSecureContext;
  const hasMediaDevices = Boolean(navigator.mediaDevices && navigator.mediaDevices.getUserMedia);

  if (isSecure && hasMediaDevices) {
    el.securityBanner.className = 'banner banner-ok';
    el.securityBanner.textContent = `Bezpieczny kontekst HTTPS aktywny (${window.location.origin}). Safari udostępnia navigator.mediaDevices.getUserMedia().`;
    logEvent(`HTTPS OK: ${window.location.origin}`);
  } else {
    el.securityBanner.className = 'banner banner-error';
    el.securityBanner.textContent =
      `Brak bezpiecznego kontekstu HTTPS lub getUserMedia (isSecureContext=${isSecure}, origin=${window.location.origin}). ` +
      'Otwórz stronę po zaufanym HTTPS po zainstalowaniu certyfikatu PhoneCam Local Root CA.';
    el.btnStart.disabled = true;
    logEvent(`BLAD: isSecureContext=${isSecure}, mediaDevices=${hasMediaDevices}`);
  }
}

function matchesExpectedResolution(actualW, actualH, targetW, targetH) {
  if (!actualW || !actualH) return false;
  // iOS Safari may report portrait orientation (e.g. 1080x1920 instead of 1920x1080)
  const landscapeMatch = actualW === targetW && actualH === targetH;
  const portraitMatch = actualW === targetH && actualH === targetW;
  return landscapeMatch || portraitMatch;
}

function updateMetricsFromStream() {
  const profile = QUALITY_PROFILES[selectedQuality];
  el.metricTarget.textContent = profile.label;

  if (!currentStream) {
    el.metricSettings.textContent = '—';
    el.metricVideo.textContent = '—';
    el.metricFps.textContent = '—';
    el.metricFacing.textContent = '—';
    el.metricAudio.textContent = '0 (wyłączony)';
    el.rawSettings.textContent = '{}';
    return;
  }

  const videoTrack = currentStream.getVideoTracks()[0];
  const audioCount = currentStream.getAudioTracks().length;
  el.metricAudio.textContent = audioCount === 0 ? '0 (wyłączony)' : `UWAGA: ${audioCount}`;

  if (!videoTrack) {
    el.metricSettings.textContent = 'Brak ścieżki wideo';
    return;
  }

  const settings = videoTrack.getSettings ? videoTrack.getSettings() : {};
  const w = settings.width ?? null;
  const h = settings.height ?? null;
  const fps = typeof settings.frameRate === 'number' ? settings.frameRate.toFixed(1) : 'n/d';

  el.metricSettings.textContent = w && h ? `${w} × ${h}` : 'n/d';
  el.metricFps.textContent = `${fps} FPS`;
  el.metricFacing.textContent = `${settings.facingMode || 'n/d'} (${videoTrack.label || 'kamera'})`;
  el.metricVideo.textContent =
    el.video.videoWidth && el.video.videoHeight
      ? `${el.video.videoWidth} × ${el.video.videoHeight}`
      : 'oczekiwanie...';

  const safeSettings = { ...settings };
  if (safeSettings.deviceId) {
    safeSettings.deviceId = `${String(safeSettings.deviceId).slice(0, 8)}...`;
  }
  el.rawSettings.textContent = JSON.stringify(safeSettings, null, 2);

  if (w && h && !matchesExpectedResolution(w, h, profile.width, profile.height)) {
    showWarning(
      `Uwaga: wybrano ${selectedQuality} (${profile.width}×${profile.height}), ale Safari zwróciło rzeczywistą rozdzielczość ${w}×${h}. ` +
      'Rozdzielczość zależy od urządzenia, orientacji telefonu i wersji Safari.'
    );
  } else {
    showWarning('');
  }
}

function stopCamera(reason = 'Zatrzymano przez użytkownika') {
  if (currentStream) {
    const tracks = currentStream.getTracks();
    for (const track of tracks) {
      track.stop();
    }
    currentStream = null;
    logEvent(`Zatrzymano kamerę (${tracks.length} ścieżek zamkniętych via track.stop()). Powód: ${reason}`);
  }

  el.video.srcObject = null;
  el.placeholder.classList.remove('hidden');
  el.btnStart.disabled = false;
  el.btnStop.disabled = true;
  setStatus('Rozłączono', 'idle');
  showWarning('');
  updateMetricsFromStream();
}

async function startCamera() {
  showWarning('');
  el.btnStart.disabled = true;

  if (currentStream) {
    stopCamera('Ponowne uruchomienie kamery');
  }

  const videoConstraints = buildVideoConstraints(selectedQuality, selectedFacing);
  logEvent(`Żądanie getUserMedia: quality=${selectedQuality}, facing=${selectedFacing}, audio=false`);

  try {
    // STRICTLY NO AUDIO (microphone disabled per PhoneCam v1.1 spec)
    const stream = await navigator.mediaDevices.getUserMedia({
      video: videoConstraints,
      audio: false,
    });

    currentStream = stream;
    el.video.srcObject = stream;
    el.placeholder.classList.add('hidden');
    el.btnStop.disabled = false;
    setStatus('Kamera aktywna', 'live');

    const videoTrack = stream.getVideoTracks()[0];
    if (videoTrack) {
      videoTrack.addEventListener('ended', () => {
        logEvent('Zdarzenie track.onended — ścieżka kamery została zakończona przez system.');
        stopCamera('Zakończono przez system/Safari');
      });
    }

    updateMetricsFromStream();
    logEvent(`Uruchomiono kamerę: ${el.metricSettings.textContent}, ${el.metricFps.textContent}`);
  } catch (err) {
    el.btnStart.disabled = false;
    setStatus('Błąd kamery', 'error');
    const name = err?.name || 'Error';
    const msg = err?.message || String(err);
    showWarning(`Nie udało się uruchomić kamery (${name}): ${msg}`);
    logEvent(`BŁĄD getUserMedia [${name}]: ${msg}`);
  }
}

async function applyQualityChange(nextQuality) {
  selectedQuality = nextQuality;
  el.btn1080p.classList.toggle('active', nextQuality === '1080p');
  el.btn720p.classList.toggle('active', nextQuality === '720p');
  el.metricTarget.textContent = QUALITY_PROFILES[nextQuality].label;

  if (!currentStream) {
    logEvent(`Ustawiono profil docelowy przed startem: ${nextQuality}`);
    return;
  }

  const videoTrack = currentStream.getVideoTracks()[0];
  if (!videoTrack) return;

  const constraints = buildVideoConstraints(selectedQuality, selectedFacing);
  logEvent(`Zmiana jakości w trakcie pracy -> ${selectedQuality} (próba track.applyConstraints)`);

  try {
    await videoTrack.applyConstraints(constraints);
    // Give Safari a brief moment to settle new track settings
    await new Promise((r) => setTimeout(r, 250));
    updateMetricsFromStream();

    const s = videoTrack.getSettings ? videoTrack.getSettings() : {};
    const target = QUALITY_PROFILES[selectedQuality];
    if (matchesExpectedResolution(s.width, s.height, target.width, target.height)) {
      logEvent(`applyConstraints() OK: uzyskano ${s.width}×${s.height}`);
      return;
    }

    logEvent(
      `applyConstraints() nie zmieniło rozdzielczości na docelową (${s.width}×${s.height}). ` +
      'Przeprowadzam kontrolowane odtworzenie strumienia kamery...'
    );
    await startCamera();
  } catch (err) {
    logEvent(`applyConstraints() błąd (${err?.name}): ${err?.message}. Odtwarzanie strumienia...`);
    await startCamera();
  }
}

async function applyFacingChange(nextFacing) {
  if (selectedFacing === nextFacing) return;
  selectedFacing = nextFacing;
  el.btnRear.classList.toggle('active', nextFacing === 'environment');
  el.btnFront.classList.toggle('active', nextFacing === 'user');

  if (!currentStream) {
    logEvent(`Wybrano aparat przed startem: ${nextFacing}`);
    return;
  }

  logEvent(`Przełączanie aparatu na: ${nextFacing}`);
  await startCamera();
}

el.video.addEventListener('loadedmetadata', updateMetricsFromStream);
el.video.addEventListener('resize', updateMetricsFromStream);

el.btnStart.addEventListener('click', startCamera);
el.btnStop.addEventListener('click', () => stopCamera('Przycisk Zatrzymaj'));
el.btn1080p.addEventListener('click', () => applyQualityChange('1080p'));
el.btn720p.addEventListener('click', () => applyQualityChange('720p'));
el.btnRear.addEventListener('click', () => applyFacingChange('environment'));
el.btnFront.addEventListener('click', () => applyFacingChange('user'));

window.addEventListener('pagehide', () => stopCamera('Zamknięcie/przeładowanie karty'));

checkEnvironment();
updateMetricsFromStream();

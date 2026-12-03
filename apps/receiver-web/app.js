const PROTOCOL_VERSION = 1;
const params = new URLSearchParams(window.location.search);
const mode = params.get('mode') === 'obs' ? 'obs' : 'desktop';
const token = params.get('token') || '';
const receiverId = `${mode}-${Math.random().toString(36).slice(2, 8)}`;

let vcamEnabled = mode === 'desktop' && params.get('vcam') !== '0';
let fpsMode = '30'; // '30' | '60' | 'unlocked'
let effects = {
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

const video = document.getElementById('remoteVideo');
const canvas = document.getElementById('stageCanvas');
const ctx = canvas.getContext('2d', { willReadFrequently: true, alpha: false });
const standby = document.getElementById('standby');
const standbyTag = document.getElementById('standbyTag');
const standbyDesc = document.getElementById('standbyDesc');

/** @type {WebSocket | null} */
let ws = null;
/** @type {RTCPeerConnection | null} */
let pc = null;
let statsInterval = null;
let lastBytesReceived = 0;
let lastStatsTimestamp = 0;
let reconnectTimer = null;

// Virtual camera binary WebSocket & anti-freeze frame reader
/** @type {WebSocket | null} */
let vcamWs = null;
let vcamPacket = null;
let vcamLastSentMs = 0;
let trackReaderCancel = null;
let fallbackWorker = null;
let privacyTimer = null;
let activeTrack = null;

function postTelemetry(data) {
  if (window.parent && window.parent !== window) {
    window.parent.postMessage({ source: 'phonecam-receiver', ...data }, '*');
  }
}

function setStandby(visible, tag = 'PHONECAM · OCZEKIWANIE NA SYGNAŁ', desc = "Połącz iPhone'a w aplikacji PhoneCam.") {
  standby.classList.toggle('hidden', !visible);
  standbyTag.textContent = tag;
  standbyDesc.textContent = desc;
}

function sendSignal(payload) {
  if (!ws || ws.readyState !== WebSocket.OPEN) return;
  ws.send(JSON.stringify({ v: PROTOCOL_VERSION, ...payload }));
}

function stopVcamSocket() {
  if (vcamWs) {
    try { vcamWs.close(); } catch {}
    vcamWs = null;
  }
}

function ensureVcamSocket() {
  if (!vcamEnabled || mode !== 'desktop') {
    stopVcamSocket();
    return;
  }
  if (vcamWs && (vcamWs.readyState === WebSocket.OPEN || vcamWs.readyState === WebSocket.CONNECTING)) {
    return;
  }
  const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  vcamWs = new WebSocket(`${wsProto}//${window.location.host}/ws-vcam?token=${encodeURIComponent(token)}`);
  vcamWs.binaryType = 'arraybuffer';
  vcamWs.onclose = () => { vcamWs = null; };
}

function ensureCanvasResolution(srcW, srcH) {
  const maxDim = Math.max(srcW || 1280, srcH || 720);
  const outW = maxDim >= 1600 ? 1920 : 1280;
  const outH = maxDim >= 1600 ? 1080 : 720;
  if (canvas.width !== outW || canvas.height !== outH) {
    canvas.width = outW;
    canvas.height = outH;
    vcamPacket = null;
  }
  if (!vcamPacket) {
    vcamPacket = new Uint8Array(12 + outW * outH * 4);
    vcamPacket[0] = 0x50; // 'P'
    vcamPacket[1] = 0x43; // 'C'
    vcamPacket[2] = 0x56; // 'V'
    vcamPacket[3] = 0x43; // 'C'
    vcamPacket[4] = outW & 0xff;
    vcamPacket[5] = (outW >> 8) & 0xff;
    vcamPacket[6] = outH & 0xff;
    vcamPacket[7] = (outH >> 8) & 0xff;
    vcamPacket[8] = 2; // RGBA -> Rust fast 2x2 NV12
  }
}

function buildCanvasFilterString() {
  let b = effects.brightness ?? 100;
  let c = effects.contrast ?? 100;
  let s = effects.saturation ?? 100;
  let sepia = 0;
  let hue = 0;

  if (effects.preset === 'crisp') {
    c = Math.round(c * 1.12);
    s = Math.round(s * 1.08);
  } else if (effects.preset === 'cinematic') {
    c = Math.round(c * 1.15);
    s = Math.round(s * 0.92);
    sepia = 14;
  } else if (effects.preset === 'noir') {
    s = 0;
    c = Math.round(c * 1.28);
  } else if (effects.preset === 'night') {
    b = Math.round(b * 1.28);
    c = Math.round(c * 1.08);
  }

  const warmth = effects.warmth || 0;
  if (warmth > 0) sepia = Math.min(45, sepia + warmth);
  if (warmth < 0) hue = warmth * 0.6;

  if (b === 100 && c === 100 && s === 100 && sepia === 0 && hue === 0) {
    return 'none';
  }
  return `brightness(${b}%) contrast(${c}%) saturate(${s}%) sepia(${sepia}%) hue-rotate(${hue}deg)`;
}

function drawPrivacySlate() {
  const w = canvas.width;
  const h = canvas.height;
  ctx.save();
  ctx.filter = 'none';
  ctx.fillStyle = '#111214';
  ctx.fillRect(0, 0, w, h);

  ctx.strokeStyle = '#26282e';
  ctx.lineWidth = 2;
  const pad = Math.round(Math.min(w, h) * 0.06);
  ctx.strokeRect(pad, pad, w - pad * 2, h - pad * 2);

  ctx.fillStyle = '#e5484d';
  ctx.beginPath();
  ctx.arc(w / 2 - 120, h / 2 - 22, 7, 0, Math.PI * 2);
  ctx.fill();

  ctx.fillStyle = '#f2f3f5';
  ctx.font = `600 ${Math.round(h * 0.042)}px "Segoe UI", system-ui, sans-serif`;
  ctx.textAlign = 'center';
  ctx.fillText('PHONECAM · PRYWATNOŚĆ / BRB', w / 2 + 10, h / 2 - 12);

  ctx.fillStyle = '#8f95a0';
  ctx.font = `400 ${Math.round(h * 0.024)}px "Segoe UI", system-ui, sans-serif`;
  ctx.fillText('Kamera jest chwilowo zasłonięta — zaraz wracam', w / 2, h / 2 + 28);
  ctx.restore();
}

function flushCanvasToVcam() {
  if (!vcamEnabled || mode !== 'desktop') return;
  const now = performance.now();
  const minInterval = fpsMode === '30' ? 31 : fpsMode === '60' ? 14 : 0;
  if (minInterval > 0 && now - vcamLastSentMs < minInterval) return;

  ensureVcamSocket();
  if (!vcamWs || vcamWs.readyState !== WebSocket.OPEN) return;
  // Backpressure guard so latency never builds up even at 60 FPS 1080p
  if (vcamWs.bufferedAmount > 8_500_000) return;

  const img = ctx.getImageData(0, 0, canvas.width, canvas.height);
  vcamPacket.set(img.data, 12);
  vcamWs.send(vcamPacket.buffer);
  vcamLastSentMs = now;
}

function renderSourceFrame(source, srcW, srcH) {
  if (!srcW || !srcH) return;
  ensureCanvasResolution(srcW, srcH);

  if (effects.privacy_mode) {
    drawPrivacySlate();
    flushCanvasToVcam();
    return;
  }

  if (effects.freeze_frame) {
    // Keep existing frozen canvas pixels and continue pumping them to virtual camera
    flushCanvasToVcam();
    return;
  }

  const outW = canvas.width;
  const outH = canvas.height;
  const rotDeg = ((effects.rotation || 0) % 360 + 360) % 360;
  const rotated90 = rotDeg === 90 || rotDeg === 270;
  const effSrcW = rotated90 ? srcH : srcW;
  const effSrcH = rotated90 ? srcW : srcH;

  const baseScale = effects.fill_crop
    ? Math.max(outW / effSrcW, outH / effSrcH)
    : Math.min(outW / effSrcW, outH / effSrcH);
  const scale = baseScale;

  const drawW = srcW * scale;
  const drawH = srcH * scale;
  const panXRange = Math.max(Math.abs(drawW - outW) / 2, outW * 0.28);
  const panYRange = Math.max(Math.abs(drawH - outH) / 2, outH * 0.28);
  const shiftX = ((Number(effects.pan_x) || 0) / 50) * panXRange;
  const shiftY = ((Number(effects.pan_y) || 0) / 50) * panYRange;

  ctx.save();
  ctx.fillStyle = '#000000';
  ctx.fillRect(0, 0, outW, outH);
  ctx.translate(outW / 2 + shiftX, outH / 2 + shiftY);
  if (effects.mirror) ctx.scale(-1, 1);
  if (rotDeg !== 0) ctx.rotate((rotDeg * Math.PI) / 180);
  ctx.filter = buildCanvasFilterString();
  ctx.drawImage(source, -drawW / 2, -drawH / 2, drawW, drawH);
  ctx.restore();

  flushCanvasToVcam();
}

function stopFramePipeline() {
  if (trackReaderCancel) {
    try { trackReaderCancel(); } catch {}
    trackReaderCancel = null;
  }
  if (fallbackWorker) {
    try { fallbackWorker.terminate(); } catch {}
    fallbackWorker = null;
  }
  if (privacyTimer) {
    clearInterval(privacyTimer);
    privacyTimer = null;
  }
  activeTrack = null;
}

/**
 * Anti-freeze frame pipeline:
 * 1) Prefers Chromium's MediaStreamTrackProcessor, which pulls decoded WebRTC VideoFrames
 *    directly from the MediaStreamTrack even when the window is minimized or covered!
 * 2) Falls back to an unthrottled Blob Web Worker timer + <video> element if unsupported.
 */
function startFramePipeline(track) {
  stopFramePipeline();
  activeTrack = track;

  // Keep privacy/freeze slate pumping smoothly at 15Hz even if camera paused
  privacyTimer = window.setInterval(() => {
    if (effects.privacy_mode || effects.freeze_frame) {
      ensureCanvasResolution(canvas.width, canvas.height);
      if (effects.privacy_mode) drawPrivacySlate();
      flushCanvasToVcam();
    }
  }, 66);

  if (typeof window.MediaStreamTrackProcessor === 'function') {
    try {
      const processor = new window.MediaStreamTrackProcessor({ track });
      const reader = processor.readable.getReader();
      let cancelled = false;
      trackReaderCancel = () => {
        cancelled = true;
        try { reader.cancel(); } catch {}
      };

      (async () => {
        while (!cancelled) {
          const { value: frame, done } = await reader.read();
          if (done || !frame) break;
          try {
            const fw = frame.displayWidth || frame.codedWidth;
            const fh = frame.displayHeight || frame.codedHeight;
            renderSourceFrame(frame, fw, fh);
          } finally {
            frame.close();
          }
        }
      })().catch(() => {});
      return;
    } catch {
      // Fall through to Worker clock fallback
    }
  }

  // Fallback: dedicated Web Worker clock (not throttled when window is hidden/minimized)
  const workerCode = `
    let id = setInterval(() => postMessage(0), 16);
    onmessage = (e) => {
      if (e.data === 'stop') clearInterval(id);
    };
  `;
  const blobUrl = URL.createObjectURL(new Blob([workerCode], { type: 'application/javascript' }));
  fallbackWorker = new Worker(blobUrl);
  URL.revokeObjectURL(blobUrl);
  fallbackWorker.onmessage = () => {
    if (video.readyState >= 2 && video.videoWidth >= 16) {
      renderSourceFrame(video, video.videoWidth, video.videoHeight);
    }
  };
}

window.addEventListener('message', (ev) => {
  if (!ev.data) return;
  if (ev.data.type === 'set-vcam') {
    vcamEnabled = Boolean(ev.data.enabled);
    if (!vcamEnabled) stopVcamSocket();
  } else if (ev.data.type === 'set-effects' && ev.data.effects) {
    effects = { ...effects, ...ev.data.effects };
    if (effects.privacy_mode) {
      drawPrivacySlate();
      flushCanvasToVcam();
    }
  } else if (ev.data.type === 'set-fps-mode' && ev.data.fps_mode) {
    fpsMode = ev.data.fps_mode;
  } else if (ev.data.type === 'capture-snapshot') {
    try {
      const dataUrl = canvas.toDataURL('image/png');
      window.parent.postMessage({ source: 'phonecam-snapshot', dataUrl }, '*');
    } catch {}
  }
});

function closePeer() {
  stopFramePipeline();
  stopVcamSocket();
  if (statsInterval) {
    clearInterval(statsInterval);
    statsInterval = null;
  }
  if (pc) {
    try { pc.close(); } catch {}
    pc = null;
  }
  lastBytesReceived = 0;
  lastStatsTimestamp = 0;
  video.srcObject = null;
  setStandby(true);
  postTelemetry({ state: 'disconnected', width: 0, height: 0, fps: 0, bitrateMbps: 0, iceState: 'closed', candidateType: '—' });
}

function ensurePeer() {
  closePeer();
  pc = new RTCPeerConnection({ iceServers: [] });

  pc.ontrack = (ev) => {
    const stream = ev.streams[0] || new MediaStream([ev.track]);
    video.srcObject = stream;
    video.play().catch(() => {});
    setStandby(false);
    startFramePipeline(ev.track);
    startStatsLoop();
  };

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
    const st = pc ? pc.iceConnectionState : 'closed';
    postTelemetry({ iceState: st });
    if (st === 'disconnected' || st === 'failed' || st === 'closed') {
      setStandby(
        true,
        st === 'failed' ? 'BŁĄD POŁĄCZENIA LAN (ICE)' : 'UTRATA SYGNAŁU',
        st === 'failed'
          ? 'Sprawdź profil sieci prywatnej i zaporę Windows.'
          : "Oczekiwanie na ponowne połączenie z iPhone'em..."
      );
    }
  };
}

function startStatsLoop() {
  if (statsInterval) clearInterval(statsInterval);
  statsInterval = window.setInterval(async () => {
    if (!pc) return;
    try {
      const stats = await pc.getStats();
      let bitrateMbps = 0;
      let fps = 0;
      let width = video.videoWidth || canvas.width || 0;
      let height = video.videoHeight || canvas.height || 0;
      let candidateType = '—';
      let framesDropped = 0;

      stats.forEach((report) => {
        if (report.type === 'inbound-rtp' && report.kind === 'video') {
          if (typeof report.framesPerSecond === 'number') fps = report.framesPerSecond;
          if (typeof report.framesDropped === 'number') framesDropped = report.framesDropped;
          if (report.frameWidth) width = report.frameWidth;
          if (report.frameHeight) height = report.frameHeight;
          if (typeof report.bytesReceived === 'number' && typeof report.timestamp === 'number') {
            if (lastStatsTimestamp > 0 && report.timestamp > lastStatsTimestamp) {
              const dtSec = (report.timestamp - lastStatsTimestamp) / 1000;
              const dBytes = Math.max(0, report.bytesReceived - lastBytesReceived);
              bitrateMbps = (dBytes * 8) / (dtSec * 1_000_000);
            }
            lastBytesReceived = report.bytesReceived;
            lastStatsTimestamp = report.timestamp;
          }
        }
        if (report.type === 'candidate-pair' && report.state === 'succeeded' && report.nominated) {
          const remote = stats.get(report.remoteCandidateId);
          if (remote && remote.candidateType) {
            candidateType = remote.candidateType === 'host' ? 'LAN (host)' : remote.candidateType;
          }
        }
      });

      postTelemetry({
        state: 'connected',
        width,
        height,
        fps: Number(fps.toFixed(1)),
        bitrateMbps: Number(bitrateMbps.toFixed(2)),
        framesDropped,
        iceState: pc.iceConnectionState,
        candidateType,
      });
    } catch {}
  }, 1000);
}

function connect() {
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
  const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  const wsUrl = `${wsProto}//${window.location.host}/ws?role=receiver&kind=${mode}`;
  ws = new WebSocket(wsUrl);

  ws.onopen = () => {
    sendSignal({
      type: 'receiver_hello',
      receiver_id: receiverId,
      kind: mode,
      token,
    });
  };

  ws.onmessage = async (ev) => {
    let msg;
    try { msg = JSON.parse(ev.data); } catch { return; }

    switch (msg.type) {
      case 'receiver_ack':
        if (msg.fps_mode) fpsMode = msg.fps_mode;
        if (msg.effects) effects = { ...effects, ...msg.effects };
        if (!msg.phone_connected) {
          setStandby(true);
        }
        break;

      case 'fps_changed':
        if (msg.fps_mode) fpsMode = msg.fps_mode;
        break;

      case 'effects_changed':
        if (msg.effects) {
          effects = { ...effects, ...msg.effects };
          if (effects.privacy_mode) {
            drawPrivacySlate();
            flushCanvasToVcam();
          }
        }
        break;

      case 'offer':
        if (msg.receiver_id === receiverId && msg.sdp) {
          ensurePeer();
          await pc.setRemoteDescription(new RTCSessionDescription(msg.sdp));
          const answer = await pc.createAnswer();
          await pc.setLocalDescription(answer);
          sendSignal({
            type: 'answer',
            receiver_id: receiverId,
            sdp: pc.localDescription,
          });
        }
        break;

      case 'ice_candidate':
        if (msg.receiver_id === receiverId && pc && msg.candidate) {
          try { await pc.addIceCandidate(new RTCIceCandidate(msg.candidate)); } catch {}
        }
        break;

      case 'session_close':
        closePeer();
        break;

      case 'error':
        setStandby(true, 'BŁĄD ODBIORNIKA', msg.message || msg.code);
        break;
    }
  };

  ws.onclose = () => {
    closePeer();
    reconnectTimer = window.setTimeout(connect, 2000);
  };
}

window.addEventListener('beforeunload', () => {
  if (ws) ws.close();
  closePeer();
});

connect();

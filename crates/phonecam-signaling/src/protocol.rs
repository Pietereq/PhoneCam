use phonecam_core::{CameraFacing, FpsMode, StudioEffects, VideoQuality};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL_VERSION: u8 = 1;
pub const MAX_WS_MESSAGE_BYTES: usize = 64 * 1024; // 64 KiB max signaling message

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReceiverKind {
    Desktop,
    Obs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalMessage {
    pub v: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(flatten)]
    pub payload: SignalPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SignalPayload {
    PairRequest {
        code: String,
        #[serde(default)]
        device_label: Option<String>,
        #[serde(default)]
        remember_device: bool,
    },
    ReconnectRequest {
        token: String,
        #[serde(default)]
        device_label: Option<String>,
    },
    TrustedPairRequest {
        trusted_token: String,
        #[serde(default)]
        device_label: Option<String>,
    },
    PairAccepted {
        token: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        trusted_token: Option<String>,
        quality: VideoQuality,
        fps_mode: FpsMode,
        target_bitrate_mbps: u8,
        preferred_codec: String,
        facing: CameraFacing,
        tally_state: String,
    },
    ReceiverHello {
        receiver_id: String,
        kind: ReceiverKind,
        token: String,
    },
    ReceiverAck {
        receiver_id: String,
        phone_connected: bool,
        quality: VideoQuality,
        fps_mode: FpsMode,
        target_bitrate_mbps: u8,
        preferred_codec: String,
        facing: CameraFacing,
        effects: StudioEffects,
    },
    ReceiverReady {
        receiver_id: String,
        kind: ReceiverKind,
    },
    ReceiverGone {
        receiver_id: String,
    },
    Offer {
        receiver_id: String,
        sdp: Value,
    },
    Answer {
        receiver_id: String,
        sdp: Value,
    },
    IceCandidate {
        receiver_id: String,
        candidate: Value,
    },
    QualityChanged {
        quality: VideoQuality,
    },
    FpsChanged {
        fps_mode: FpsMode,
    },
    BitrateChanged {
        target_bitrate_mbps: u8,
    },
    CodecChanged {
        preferred_codec: String,
    },
    TorchChanged {
        enabled: bool,
    },
    EffectsChanged {
        effects: StudioEffects,
    },
    TallyState {
        state: String, // "live" | "brb" | "frozen" | "standby"
    },
    SnapshotRequest {},
    CameraSwitch {
        facing: CameraFacing,
    },
    PhoneStats {
        width: Option<u32>,
        height: Option<u32>,
        fps: Option<f64>,
        facing: Option<String>,
        #[serde(default)]
        zoom: Option<f64>,
        requested_quality: VideoQuality,
        audio_tracks: u32,
        #[serde(default)]
        warning: Option<String>,
    },
    SessionClose {
        #[serde(default)]
        reason: Option<String>,
    },
    Error {
        code: String,
        message: String,
    },
    Ping {},
    Pong {},
}

impl SignalMessage {
    pub fn new(session_id: Option<String>, payload: SignalPayload) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            session_id,
            payload,
        }
    }

    pub fn error(
        session_id: Option<String>,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(
            session_id,
            SignalPayload::Error {
                code: code.into(),
                message: message.into(),
            },
        )
    }

    pub fn parse_and_validate(raw: &str) -> Result<Self, (String, String)> {
        if raw.len() > MAX_WS_MESSAGE_BYTES {
            return Err((
                "MESSAGE_TOO_LARGE".to_string(),
                format!("Wiadomość przekracza limit {MAX_WS_MESSAGE_BYTES} bajtów."),
            ));
        }
        let msg: Self = serde_json::from_str(raw).map_err(|_| {
            (
                "INVALID_JSON".to_string(),
                "Nieprawidłowy format wiadomości JSON.".to_string(),
            )
        })?;
        if msg.v != PROTOCOL_VERSION {
            return Err((
                "UNSUPPORTED_VERSION".to_string(),
                format!(
                    "Nieobsługiwana wersja protokołu: {} (wymagana: {PROTOCOL_VERSION}).",
                    msg.v
                ),
            ));
        }
        Ok(msg)
    }
}

use crate::protocol::{ReceiverKind, SignalMessage, SignalPayload};
use phonecam_core::{CameraFacing, FpsMode, LogRing, StudioEffects, VideoQuality};
use phonecam_security::{
    PairingTicket, SessionToken, generate_pairing_ticket, generate_session_token,
};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};

pub type OutboundTx = mpsc::UnboundedSender<String>;

#[derive(Debug, Clone, Serialize, Default)]
pub struct PhoneStats {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub facing: Option<String>,
    pub zoom: Option<f64>,
    pub requested_quality: VideoQuality,
    pub audio_tracks: u32,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReceiverSummary {
    pub receiver_id: String,
    pub kind: ReceiverKind,
}

#[derive(Debug, Clone, Serialize)]
pub struct SignalingStatusSnapshot {
    pub state: String,
    pub phone_connected: bool,
    pub phone_device_label: Option<String>,
    pub quality: VideoQuality,
    pub fps_mode: FpsMode,
    pub torch_enabled: bool,
    pub facing: CameraFacing,
    pub pairing_code: String,
    pub pairing_expires_in_secs: i64,
    pub pairing_valid: bool,
    pub receivers: Vec<ReceiverSummary>,
    pub obs_connected: bool,
    pub desktop_preview_connected: bool,
    pub phone_stats: Option<PhoneStats>,
}

struct ActivePhone {
    session_id: String,
    #[allow(dead_code)]
    token: SessionToken,
    device_label: Option<String>,
    tx: OutboundTx,
}

struct ActiveReceiver {
    receiver_id: String,
    kind: ReceiverKind,
    tx: OutboundTx,
}

struct HubInner {
    pairing: PairingTicket,
    /// Dedicated high-entropy token for local loopback receivers (Desktop preview & OBS Browser Source).
    receiver_token: SessionToken,
    /// Remembered 256-bit token of the currently paired iPhone so tapping Stop -> Start on the phone
    /// reconnects cleanly without INVALID_CODE. Revoked immediately on Desktop Disconnect or New Code.
    last_paired_token: Option<SessionToken>,
    phone: Option<ActivePhone>,
    receivers: HashMap<String, ActiveReceiver>,
    quality: VideoQuality,
    fps_mode: FpsMode,
    torch_enabled: bool,
    effects: StudioEffects,
    facing: CameraFacing,
    phone_stats: Option<PhoneStats>,
}

#[derive(Clone)]
pub struct SignalingHub {
    inner: Arc<Mutex<HubInner>>,
    logs: LogRing,
}

impl SignalingHub {
    pub fn new(
        default_quality: VideoQuality,
        default_fps: FpsMode,
        default_facing: CameraFacing,
        default_effects: StudioEffects,
        logs: LogRing,
    ) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HubInner {
                pairing: generate_pairing_ticket(),
                receiver_token: generate_session_token(),
                last_paired_token: None,
                phone: None,
                receivers: HashMap::new(),
                quality: default_quality,
                fps_mode: default_fps,
                torch_enabled: false,
                effects: default_effects,
                facing: default_facing,
                phone_stats: None,
            })),
            logs,
        }
    }

    pub async fn receiver_token(&self) -> String {
        self.inner.lock().await.receiver_token.as_str().to_string()
    }

    pub async fn regenerate_pairing_code(&self) -> PairingTicket {
        let mut inner = self.inner.lock().await;
        inner.pairing = generate_pairing_ticket();
        inner.last_paired_token = None;
        self.logs.info("signaling", "Wygenerowano nowy jednorazowy kod parowania (unieważniono poprzedni token).");
        inner.pairing.clone()
    }

    pub async fn status(&self) -> SignalingStatusSnapshot {
        let mut inner = self.inner.lock().await;
        if inner.phone.is_none() && !inner.pairing.is_valid() {
            inner.pairing = generate_pairing_ticket();
        }
        let receivers: Vec<ReceiverSummary> = inner
            .receivers
            .values()
            .map(|r| ReceiverSummary {
                receiver_id: r.receiver_id.clone(),
                kind: r.kind,
            })
            .collect();
        let obs_connected = receivers.iter().any(|r| r.kind == ReceiverKind::Obs);
        let desktop_preview_connected = receivers.iter().any(|r| r.kind == ReceiverKind::Desktop);
        let phone_connected = inner.phone.is_some();

        let state = if phone_connected {
            if receivers.is_empty() {
                "connected_no_receiver"
            } else {
                "connected"
            }
        } else {
            "disconnected"
        };

        SignalingStatusSnapshot {
            state: state.to_string(),
            phone_connected,
            phone_device_label: inner.phone.as_ref().and_then(|p| p.device_label.clone()),
            quality: inner.quality,
            fps_mode: inner.fps_mode,
            torch_enabled: inner.torch_enabled,
            facing: inner.facing,
            pairing_code: inner.pairing.code.clone(),
            pairing_expires_in_secs: inner.pairing.seconds_remaining(),
            pairing_valid: inner.pairing.is_valid(),
            receivers,
            obs_connected,
            desktop_preview_connected,
            phone_stats: inner.phone_stats.clone(),
        }
    }

    fn send_msg(tx: &OutboundTx, msg: &SignalMessage) {
        if let Ok(json) = serde_json::to_string(msg) {
            let _ = tx.send(json);
        }
    }

    /// Attempts to pair a phone using a one-time short-lived pairing code.
    /// Enforces MVP single-active-phone policy.
    pub async fn handle_pair_request(
        &self,
        code: &str,
        device_label: Option<String>,
        tx: OutboundTx,
    ) -> Result<String, (String, String)> {
        let mut inner = self.inner.lock().await;

        if inner.phone.is_some() {
            self.logs
                .warn("signaling", "Odrzucono próbę parowania — inna sesja telefonu jest już aktywna.");
            return Err((
                "SESSION_ACTIVE".to_string(),
                "Inny telefon jest już połączony. Najpierw rozłącz obecną sesję w panelu PhoneCam.".to_string(),
            ));
        }

        if !inner.pairing.is_valid() {
            return Err((
                "CODE_EXPIRED".to_string(),
                "Kod parowania wygasł lub został już zużyty. Zeskanuj nowy kod QR na komputerze.".to_string(),
            ));
        }

        if !inner.pairing.code.eq_ignore_ascii_case(code.trim()) {
            return Err((
                "INVALID_CODE".to_string(),
                "Nieprawidłowy kod parowania.".to_string(),
            ));
        }

        // Consume pairing code immediately (single-use)
        inner.pairing.used = true;
        let session_id = format!("sess-{}", &generate_session_token().as_str()[..12]);
        let token = generate_session_token();
        let token_plain = token.as_str().to_string();

        let accepted = SignalMessage::new(
            Some(session_id.clone()),
            SignalPayload::PairAccepted {
                token: token_plain,
                quality: inner.quality,
                fps_mode: inner.fps_mode,
                facing: inner.facing,
            },
        );
        Self::send_msg(&tx, &accepted);

        // Notify newly paired phone about all currently waiting local receivers (Desktop / OBS)
        for recv in inner.receivers.values() {
            let ready = SignalMessage::new(
                Some(session_id.clone()),
                SignalPayload::ReceiverReady {
                    receiver_id: recv.receiver_id.clone(),
                    kind: recv.kind,
                },
            );
            Self::send_msg(&tx, &ready);
        }

        inner.last_paired_token = Some(token.clone());
        inner.phone = Some(ActivePhone {
            session_id: session_id.clone(),
            token,
            device_label,
            tx,
        });
        inner.phone_stats = None;
        self.logs
            .info("signaling", "Sparowano telefon i nawiązano sesję sygnalizacyjną.");

        Ok(session_id)
    }

    /// Reconnects a previously paired phone using its high-entropy 256-bit session token
    /// (prevents INVALID_CODE when user taps Stop -> Start or Safari reloads).
    pub async fn handle_reconnect_request(
        &self,
        provided_token: &str,
        device_label: Option<String>,
        tx: OutboundTx,
    ) -> Result<String, (String, String)> {
        let mut inner = self.inner.lock().await;

        let matches = inner
            .last_paired_token
            .as_ref()
            .map(|t| t.as_str() == provided_token)
            .unwrap_or(false);

        if !matches {
            return Err((
                "TOKEN_EXPIRED".to_string(),
                "Poprzednia sesja została zakończona. Zeskanuj aktualny kod QR z komputera.".to_string(),
            ));
        }

        // If the same phone is reconnecting after an abrupt Wi-Fi drop, replace stale socket cleanly
        if let Some(old_phone) = inner.phone.take() {
            let close_msg = SignalMessage::new(
                Some(old_phone.session_id),
                SignalPayload::SessionClose {
                    reason: Some("Ponowne połączenie tego samego telefonu".to_string()),
                },
            );
            Self::send_msg(&old_phone.tx, &close_msg);
        }

        let session_id = format!("sess-{}", &generate_session_token().as_str()[..12]);
        let token = inner.last_paired_token.clone().unwrap();

        let accepted = SignalMessage::new(
            Some(session_id.clone()),
            SignalPayload::PairAccepted {
                token: token.as_str().to_string(),
                quality: inner.quality,
                fps_mode: inner.fps_mode,
                facing: inner.facing,
            },
        );
        Self::send_msg(&tx, &accepted);

        for recv in inner.receivers.values() {
            let ready = SignalMessage::new(
                Some(session_id.clone()),
                SignalPayload::ReceiverReady {
                    receiver_id: recv.receiver_id.clone(),
                    kind: recv.kind,
                },
            );
            Self::send_msg(&tx, &ready);
        }

        inner.phone = Some(ActivePhone {
            session_id: session_id.clone(),
            token,
            device_label,
            tx,
        });
        inner.phone_stats = None;
        self.logs
            .info("signaling", "Ponownie połączono sparowany telefon (token sesji).");

        Ok(session_id)
    }

    pub async fn register_receiver(
        &self,
        receiver_id: String,
        kind: ReceiverKind,
        provided_token: &str,
        tx: OutboundTx,
    ) -> Result<(), (String, String)> {
        let mut inner = self.inner.lock().await;

        if provided_token != inner.receiver_token.as_str() {
            return Err((
                "UNAUTHORIZED_RECEIVER".to_string(),
                "Nieprawidłowy token odbiornika lokalnego.".to_string(),
            ));
        }

        let phone_connected = inner.phone.is_some();
        let ack = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::ReceiverAck {
                receiver_id: receiver_id.clone(),
                phone_connected,
                quality: inner.quality,
                fps_mode: inner.fps_mode,
                facing: inner.facing,
                effects: inner.effects.clone(),
            },
        );
        Self::send_msg(&tx, &ack);

        // Replace any previous receiver with the same ID cleanly
        inner.receivers.insert(
            receiver_id.clone(),
            ActiveReceiver {
                receiver_id: receiver_id.clone(),
                kind,
                tx,
            },
        );

        if let Some(phone) = &inner.phone {
            let ready = SignalMessage::new(
                Some(phone.session_id.clone()),
                SignalPayload::ReceiverReady {
                    receiver_id: receiver_id.clone(),
                    kind,
                },
            );
            Self::send_msg(&phone.tx, &ready);
        }

        self.logs.info(
            "signaling",
            format!("Podłączono lokalny odbiornik ({kind:?}: {receiver_id})."),
        );
        Ok(())
    }

    pub async fn unregister_receiver(&self, receiver_id: &str) {
        let mut inner = self.inner.lock().await;
        if let Some(removed) = inner.receivers.remove(receiver_id) {
            if let Some(phone) = &inner.phone {
                let gone = SignalMessage::new(
                    Some(phone.session_id.clone()),
                    SignalPayload::ReceiverGone {
                        receiver_id: removed.receiver_id.clone(),
                    },
                );
                Self::send_msg(&phone.tx, &gone);
            }
            self.logs.info(
                "signaling",
                format!("Odłączono lokalny odbiornik ({:?}: {}).", removed.kind, removed.receiver_id),
            );
        }
    }

    pub async fn relay_phone_to_receiver(&self, session_id: &str, receiver_id: &str, payload: SignalPayload) {
        let inner = self.inner.lock().await;
        if inner.phone.as_ref().map(|p| p.session_id.as_str()) != Some(session_id) {
            return;
        }
        if let Some(recv) = inner.receivers.get(receiver_id) {
            let msg = SignalMessage::new(Some(session_id.to_string()), payload);
            Self::send_msg(&recv.tx, &msg);
        }
    }

    pub async fn relay_receiver_to_phone(&self, payload: SignalPayload) {
        let inner = self.inner.lock().await;
        if let Some(phone) = &inner.phone {
            let msg = SignalMessage::new(Some(phone.session_id.clone()), payload);
            Self::send_msg(&phone.tx, &msg);
        }
    }

    pub async fn update_phone_stats(&self, session_id: &str, stats: PhoneStats) {
        let mut inner = self.inner.lock().await;
        if inner.phone.as_ref().map(|p| p.session_id.as_str()) != Some(session_id) {
            return;
        }
        inner.phone_stats = Some(stats);
    }

    pub async fn set_quality(&self, quality: VideoQuality) {
        let mut inner = self.inner.lock().await;
        inner.quality = quality;
        let msg = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::QualityChanged { quality },
        );
        if let Some(phone) = &inner.phone {
            Self::send_msg(&phone.tx, &msg);
        }
        for recv in inner.receivers.values() {
            Self::send_msg(&recv.tx, &msg);
        }
        self.logs.info("signaling", format!("Zmieniono docelowy profil jakości na {}.", quality.as_str()));
    }

    pub async fn set_fps_mode(&self, fps_mode: FpsMode) {
        let mut inner = self.inner.lock().await;
        inner.fps_mode = fps_mode;
        let msg = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::FpsChanged { fps_mode },
        );
        if let Some(phone) = &inner.phone {
            Self::send_msg(&phone.tx, &msg);
        }
        for recv in inner.receivers.values() {
            Self::send_msg(&recv.tx, &msg);
        }
        self.logs
            .info("signaling", format!("Zmieniono tryb płynności (FPS) na {}.", fps_mode.as_str()));
    }

    pub async fn set_torch(&self, enabled: bool) {
        let mut inner = self.inner.lock().await;
        inner.torch_enabled = enabled;
        let msg = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::TorchChanged { enabled },
        );
        if let Some(phone) = &inner.phone {
            Self::send_msg(&phone.tx, &msg);
        }
    }

    pub async fn set_effects(&self, effects: StudioEffects) {
        let mut inner = self.inner.lock().await;
        inner.effects = effects.clone();
        let msg = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::EffectsChanged { effects },
        );
        for recv in inner.receivers.values() {
            Self::send_msg(&recv.tx, &msg);
        }
    }

    pub async fn set_facing(&self, facing: CameraFacing) {
        let mut inner = self.inner.lock().await;
        inner.facing = facing;
        let msg = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::CameraSwitch { facing },
        );
        if let Some(phone) = &inner.phone {
            Self::send_msg(&phone.tx, &msg);
        }
        for recv in inner.receivers.values() {
            Self::send_msg(&recv.tx, &msg);
        }
        self.logs.info("signaling", format!("Zmieniono aparat na {:?}.", facing));
    }

    pub async fn disconnect_phone(&self, reason: &str, expected_session_id: Option<&str>) {
        let mut inner = self.inner.lock().await;
        if let Some(exp) = expected_session_id {
            if inner.phone.as_ref().map(|p| p.session_id.as_str()) != Some(exp) {
                return;
            }
        } else {
            // Explicit disconnect initiated by Desktop revokes the saved reconnect token
            inner.last_paired_token = None;
        }
        if let Some(phone) = inner.phone.take() {
            let close_msg = SignalMessage::new(
                Some(phone.session_id),
                SignalPayload::SessionClose {
                    reason: Some(reason.to_string()),
                },
            );
            Self::send_msg(&phone.tx, &close_msg);
            for recv in inner.receivers.values() {
                Self::send_msg(&recv.tx, &close_msg);
            }
            inner.phone_stats = None;
            inner.pairing = generate_pairing_ticket();
            self.logs
                .info("signaling", format!("Zamknięto sesję telefonu ({reason}). Wygenerowano nowy kod parowania."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn enforces_single_session_and_single_use_pairing_code() {
        let hub = SignalingHub::new(
            VideoQuality::P1080,
            FpsMode::Fps30,
            CameraFacing::Rear,
            StudioEffects::default(),
            LogRing::new(),
        );
        let code = hub.status().await.pairing_code;
        let (tx1, _rx1) = mpsc::unbounded_channel();
        let (tx2, _rx2) = mpsc::unbounded_channel();

        let sess = hub
            .handle_pair_request(&code, Some("iPhone 16 Pro".into()), tx1)
            .await
            .expect("first pairing succeeds");
        assert!(hub.status().await.phone_connected);

        // Second phone rejected while active
        let err = hub
            .handle_pair_request(&code, Some("Second phone".into()), tx2)
            .await
            .unwrap_err();
        assert_eq!(err.0, "SESSION_ACTIVE");

        // Disconnect generates fresh code; old code cannot be reused
        hub.disconnect_phone("test", Some(&sess)).await;
        assert!(!hub.status().await.phone_connected);
        let (tx3, _rx3) = mpsc::unbounded_channel();
        let err2 = hub.handle_pair_request(&code, None, tx3).await.unwrap_err();
        assert_eq!(err2.0, "INVALID_CODE");
    }
}

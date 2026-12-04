use crate::protocol::{ReceiverKind, SignalMessage, SignalPayload};
use phonecam_core::{
    CameraFacing, FpsMode, LogRing, StudioEffects, VideoQuality, hash_trusted_token,
};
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
    pub target_bitrate_mbps: u8,
    pub preferred_codec: String,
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
    /// Remembered 256-bit token of the currently paired iPhone for session reconnect.
    last_paired_token: Option<SessionToken>,
    /// SHA-256 hashes of persistently trusted devices ("Zapamiętaj ten iPhone").
    trusted_token_hashes: Vec<String>,
    phone: Option<ActivePhone>,
    receivers: HashMap<String, ActiveReceiver>,
    quality: VideoQuality,
    fps_mode: FpsMode,
    target_bitrate_mbps: u8,
    preferred_codec: String,
    torch_enabled: bool,
    effects: StudioEffects,
    facing: CameraFacing,
    phone_stats: Option<PhoneStats>,
}

impl HubInner {
    fn compute_tally_state(&self) -> String {
        if self.effects.privacy_mode {
            "brb".to_string()
        } else if self.effects.freeze_frame {
            "frozen".to_string()
        } else if !self.receivers.is_empty() {
            "live".to_string()
        } else {
            "standby".to_string()
        }
    }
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
        target_bitrate_mbps: u8,
        preferred_codec: String,
        default_facing: CameraFacing,
        default_effects: StudioEffects,
        trusted_token_hashes: Vec<String>,
        logs: LogRing,
    ) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HubInner {
                pairing: generate_pairing_ticket(),
                receiver_token: generate_session_token(),
                last_paired_token: None,
                trusted_token_hashes,
                phone: None,
                receivers: HashMap::new(),
                quality: default_quality,
                fps_mode: default_fps,
                target_bitrate_mbps: target_bitrate_mbps.clamp(2, 30),
                preferred_codec,
                torch_enabled: false,
                effects: default_effects,
                facing: default_facing,
                phone_stats: None,
            })),
            logs,
        }
    }

    pub async fn sync_trusted_hashes(&self, hashes: Vec<String>) {
        self.inner.lock().await.trusted_token_hashes = hashes;
    }

    pub async fn receiver_token(&self) -> String {
        self.inner.lock().await.receiver_token.as_str().to_string()
    }

    pub async fn regenerate_pairing_code(&self) -> PairingTicket {
        let mut inner = self.inner.lock().await;
        inner.pairing = generate_pairing_ticket();
        inner.last_paired_token = None;
        self.logs.info(
            "signaling",
            "Wygenerowano nowy jednorazowy kod parowania (unieważniono poprzedni token).",
        );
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
            target_bitrate_mbps: inner.target_bitrate_mbps,
            preferred_codec: inner.preferred_codec.clone(),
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
    /// Returns `(session_id, Option<(new_trusted_token_hash, device_label)>)`.
    pub async fn handle_pair_request(
        &self,
        code: &str,
        device_label: Option<String>,
        remember_device: bool,
        tx: OutboundTx,
    ) -> Result<(String, Option<(String, String)>), (String, String)> {
        let mut inner = self.inner.lock().await;

        if inner.phone.is_some() {
            self.logs.warn(
                "signaling",
                "Odrzucono próbę parowania — inna sesja telefonu jest już aktywna.",
            );
            return Err((
                "SESSION_ACTIVE".to_string(),
                "Inny telefon jest już połączony. Najpierw rozłącz obecną sesję w panelu PhoneCam."
                    .to_string(),
            ));
        }

        if !inner.pairing.is_valid() {
            return Err((
                "CODE_EXPIRED".to_string(),
                "Kod parowania wygasł lub został już zużyty. Zeskanuj nowy kod QR na komputerze."
                    .to_string(),
            ));
        }

        if !inner.pairing.code.eq_ignore_ascii_case(code.trim()) {
            return Err((
                "INVALID_CODE".to_string(),
                "Nieprawidłowy kod parowania.".to_string(),
            ));
        }

        inner.pairing.used = true;
        let session_id = format!("sess-{}", &generate_session_token().as_str()[..12]);
        let token = generate_session_token();
        let token_plain = token.as_str().to_string();

        let (trusted_plain, new_trusted_entry) = if remember_device {
            let raw = generate_session_token().as_str().to_string();
            let digest = hash_trusted_token(&raw);
            inner.trusted_token_hashes.push(digest.clone());
            let label = device_label
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "iPhone Safari".to_string());
            (Some(raw), Some((digest, label)))
        } else {
            (None, None)
        };

        let tally_state = inner.compute_tally_state();
        let accepted = SignalMessage::new(
            Some(session_id.clone()),
            SignalPayload::PairAccepted {
                token: token_plain,
                trusted_token: trusted_plain,
                quality: inner.quality,
                fps_mode: inner.fps_mode,
                target_bitrate_mbps: inner.target_bitrate_mbps,
                preferred_codec: inner.preferred_codec.clone(),
                facing: inner.facing,
                tally_state,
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

        inner.last_paired_token = Some(token.clone());
        inner.phone = Some(ActivePhone {
            session_id: session_id.clone(),
            token,
            device_label,
            tx,
        });
        inner.phone_stats = None;
        self.logs.info(
            "signaling",
            if remember_device {
                "Sparowano telefon i dodano jako zaufane urządzenie (1-klik PWA)."
            } else {
                "Sparowano telefon i nawiązano sesję sygnalizacyjną."
            },
        );

        Ok((session_id, new_trusted_entry))
    }

    /// Pairs a persistently remembered iPhone (PWA 1-tap connect without QR code).
    pub async fn handle_trusted_pair_request(
        &self,
        trusted_token: &str,
        device_label: Option<String>,
        tx: OutboundTx,
    ) -> Result<String, (String, String)> {
        let mut inner = self.inner.lock().await;
        let digest = hash_trusted_token(trusted_token.trim());
        if !inner.trusted_token_hashes.iter().any(|h| h == &digest) {
            return Err((
                "TRUSTED_TOKEN_REVOKED".to_string(),
                "Zaufane urządzenie zostało odwołane lub nie istnieje. Zeskanuj kod QR na komputerze."
                    .to_string(),
            ));
        }

        if let Some(old_phone) = inner.phone.take() {
            let close_msg = SignalMessage::new(
                Some(old_phone.session_id),
                SignalPayload::SessionClose {
                    reason: Some("Nowe połączenie zaufanego iPhone'a".to_string()),
                },
            );
            Self::send_msg(&old_phone.tx, &close_msg);
        }

        let session_id = format!("sess-{}", &generate_session_token().as_str()[..12]);
        let token = generate_session_token();
        let tally_state = inner.compute_tally_state();

        let accepted = SignalMessage::new(
            Some(session_id.clone()),
            SignalPayload::PairAccepted {
                token: token.as_str().to_string(),
                trusted_token: None,
                quality: inner.quality,
                fps_mode: inner.fps_mode,
                target_bitrate_mbps: inner.target_bitrate_mbps,
                preferred_codec: inner.preferred_codec.clone(),
                facing: inner.facing,
                tally_state,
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

        inner.last_paired_token = Some(token.clone());
        inner.phone = Some(ActivePhone {
            session_id: session_id.clone(),
            token,
            device_label,
            tx,
        });
        inner.phone_stats = None;
        self.logs.info(
            "signaling",
            "Błyskawicznie połączono zaufane urządzenie (token PWA bez skanowania QR).",
        );
        Ok(session_id)
    }

    /// Reconnects a previously paired phone using its high-entropy 256-bit session token.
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
                "Poprzednia sesja została zakończona. Zeskanuj aktualny kod QR z komputera."
                    .to_string(),
            ));
        }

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
        let tally_state = inner.compute_tally_state();

        let accepted = SignalMessage::new(
            Some(session_id.clone()),
            SignalPayload::PairAccepted {
                token: token.as_str().to_string(),
                trusted_token: None,
                quality: inner.quality,
                fps_mode: inner.fps_mode,
                target_bitrate_mbps: inner.target_bitrate_mbps,
                preferred_codec: inner.preferred_codec.clone(),
                facing: inner.facing,
                tally_state,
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
                target_bitrate_mbps: inner.target_bitrate_mbps,
                preferred_codec: inner.preferred_codec.clone(),
                facing: inner.facing,
                effects: inner.effects.clone(),
            },
        );
        Self::send_msg(&tx, &ack);

        inner.receivers.insert(
            receiver_id.clone(),
            ActiveReceiver {
                receiver_id: receiver_id.clone(),
                kind,
                tx,
            },
        );

        let tally_state = inner.compute_tally_state();
        if let Some(phone) = &inner.phone {
            let ready = SignalMessage::new(
                Some(phone.session_id.clone()),
                SignalPayload::ReceiverReady {
                    receiver_id: receiver_id.clone(),
                    kind,
                },
            );
            Self::send_msg(&phone.tx, &ready);
            let tally = SignalMessage::new(
                Some(phone.session_id.clone()),
                SignalPayload::TallyState { state: tally_state },
            );
            Self::send_msg(&phone.tx, &tally);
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
            let tally_state = inner.compute_tally_state();
            if let Some(phone) = &inner.phone {
                let gone = SignalMessage::new(
                    Some(phone.session_id.clone()),
                    SignalPayload::ReceiverGone {
                        receiver_id: removed.receiver_id.clone(),
                    },
                );
                Self::send_msg(&phone.tx, &gone);
                let tally = SignalMessage::new(
                    Some(phone.session_id.clone()),
                    SignalPayload::TallyState { state: tally_state },
                );
                Self::send_msg(&phone.tx, &tally);
            }
            self.logs.info(
                "signaling",
                format!(
                    "Odłączono lokalny odbiornik ({:?}: {}).",
                    removed.kind, removed.receiver_id
                ),
            );
        }
    }

    pub async fn relay_phone_to_receiver(
        &self,
        session_id: &str,
        receiver_id: &str,
        payload: SignalPayload,
    ) {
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
        self.logs.info(
            "signaling",
            format!("Zmieniono docelowy profil jakości na {}.", quality.as_str()),
        );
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
        self.logs.info(
            "signaling",
            format!("Zmieniono tryb płynności (FPS) na {}.", fps_mode.as_str()),
        );
    }

    pub async fn set_bitrate_mbps(&self, mbps: u8) {
        let mut inner = self.inner.lock().await;
        inner.target_bitrate_mbps = mbps.clamp(2, 30);
        let msg = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::BitrateChanged {
                target_bitrate_mbps: inner.target_bitrate_mbps,
            },
        );
        if let Some(phone) = &inner.phone {
            Self::send_msg(&phone.tx, &msg);
        }
        self.logs.info(
            "signaling",
            format!("Zmieniono docelowy bitrate na {} Mbps.", inner.target_bitrate_mbps),
        );
    }

    pub async fn set_preferred_codec(&self, codec: String) {
        let mut inner = self.inner.lock().await;
        inner.preferred_codec = codec.clone();
        let msg = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::CodecChanged {
                preferred_codec: codec.clone(),
            },
        );
        if let Some(phone) = &inner.phone {
            Self::send_msg(&phone.tx, &msg);
        }
        self.logs.info(
            "signaling",
            format!("Zmieniono preferowany kodek wideo na {codec}."),
        );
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
        let tally_state = inner.compute_tally_state();
        if let Some(phone) = &inner.phone {
            let tally = SignalMessage::new(
                Some(phone.session_id.clone()),
                SignalPayload::TallyState { state: tally_state },
            );
            Self::send_msg(&phone.tx, &tally);
        }
    }

    pub async fn trigger_snapshot(&self) {
        let inner = self.inner.lock().await;
        let msg = SignalMessage::new(
            inner.phone.as_ref().map(|p| p.session_id.clone()),
            SignalPayload::SnapshotRequest {},
        );
        for recv in inner.receivers.values() {
            if recv.kind == ReceiverKind::Desktop {
                Self::send_msg(&recv.tx, &msg);
            }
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
        self.logs
            .info("signaling", format!("Zmieniono aparat na {:?}.", facing));
    }

    pub async fn disconnect_phone(&self, reason: &str, expected_session_id: Option<&str>) {
        let mut inner = self.inner.lock().await;
        if let Some(exp) = expected_session_id {
            if inner.phone.as_ref().map(|p| p.session_id.as_str()) != Some(exp) {
                return;
            }
        } else {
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
            self.logs.info(
                "signaling",
                format!("Zamknięto sesję telefonu ({reason}). Wygenerowano nowy kod parowania."),
            );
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
            8,
            "auto".to_string(),
            CameraFacing::Rear,
            StudioEffects::default(),
            Vec::new(),
            LogRing::new(),
        );
        let code = hub.status().await.pairing_code;
        let (tx1, _rx1) = mpsc::unbounded_channel();
        let (tx2, _rx2) = mpsc::unbounded_channel();

        let (sess, trusted) = hub
            .handle_pair_request(&code, Some("iPhone 16 Pro".into()), true, tx1)
            .await
            .expect("first pairing succeeds");
        assert!(hub.status().await.phone_connected);
        assert!(trusted.is_some());

        // Second phone rejected while active
        let err = hub
            .handle_pair_request(&code, Some("Second phone".into()), false, tx2)
            .await
            .unwrap_err();
        assert_eq!(err.0, "SESSION_ACTIVE");

        // Disconnect generates fresh code; old code cannot be reused
        hub.disconnect_phone("test", Some(&sess)).await;
        assert!(!hub.status().await.phone_connected);
        let (tx3, _rx3) = mpsc::unbounded_channel();
        let err2 = hub
            .handle_pair_request(&code, None, false, tx3)
            .await
            .unwrap_err();
        assert_eq!(err2.0, "INVALID_CODE");
    }

    #[tokio::test]
    async fn supports_trusted_device_pwa_reconnect_and_revocation() {
        let raw_token = "test-super-secret-trusted-token-256bit";
        let hash = hash_trusted_token(raw_token);
        let hub = SignalingHub::new(
            VideoQuality::P1080,
            FpsMode::Fps60,
            12,
            "h264".to_string(),
            CameraFacing::Rear,
            StudioEffects::default(),
            vec![hash],
            LogRing::new(),
        );

        let (tx, _rx) = mpsc::unbounded_channel();
        let sess = hub
            .handle_trusted_pair_request(raw_token, Some("iPhone 16 Pro PWA".into()), tx)
            .await
            .expect("trusted token connects without QR");
        assert!(hub.status().await.phone_connected);

        hub.disconnect_phone("done", Some(&sess)).await;
        hub.sync_trusted_hashes(Vec::new()).await;

        let (tx2, _rx2) = mpsc::unbounded_channel();
        let err = hub
            .handle_trusted_pair_request(raw_token, None, tx2)
            .await
            .unwrap_err();
        assert_eq!(err.0, "TRUSTED_TOKEN_REVOKED");
    }
}

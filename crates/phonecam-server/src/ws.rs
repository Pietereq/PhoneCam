use crate::runtime::PhoneCamRuntime;
use axum::extract::ws::{Message, WebSocket};
use phonecam_signaling::{PhoneStats, SignalMessage, SignalPayload};
use tokio::sync::mpsc;

pub async fn handle_socket(mut socket: WebSocket, rt: PhoneCamRuntime) {
    let hub = rt.hub.clone();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let mut phone_session_id: Option<String> = None;
    let mut receiver_id_bound: Option<String> = None;

    loop {
        tokio::select! {
            Some(outbound) = rx.recv() => {
                if socket.send(Message::Text(outbound.into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                let Some(Ok(frame)) = incoming else {
                    break;
                };
                match frame {
                    Message::Text(text) => {
                        let parsed = match SignalMessage::parse_and_validate(text.as_str()) {
                            Ok(m) => m,
                            Err((code, message)) => {
                                let err = SignalMessage::error(phone_session_id.clone(), code, message);
                                if let Ok(s) = serde_json::to_string(&err) {
                                    let _ = tx.send(s);
                                }
                                continue;
                            }
                        };

                        match parsed.payload {
                            SignalPayload::PairRequest { code, device_label, remember_device } => {
                                match hub.handle_pair_request(&code, device_label, remember_device, tx.clone()).await {
                                    Ok((sess_id, new_trusted)) => {
                                        phone_session_id = Some(sess_id);
                                        if let Some((token_hash, label)) = new_trusted {
                                            rt.persist_trusted_device(token_hash, label).await;
                                        }
                                    }
                                    Err((err_code, err_msg)) => {
                                        let err = SignalMessage::error(None, err_code, err_msg);
                                        if let Ok(s) = serde_json::to_string(&err) {
                                            let _ = tx.send(s);
                                        }
                                    }
                                }
                            }
                            SignalPayload::TrustedPairRequest { trusted_token, device_label } => {
                                match hub.handle_trusted_pair_request(&trusted_token, device_label, tx.clone()).await {
                                    Ok(sess_id) => {
                                        phone_session_id = Some(sess_id);
                                    }
                                    Err((err_code, err_msg)) => {
                                        let err = SignalMessage::error(None, err_code, err_msg);
                                        if let Ok(s) = serde_json::to_string(&err) {
                                            let _ = tx.send(s);
                                        }
                                    }
                                }
                            }
                            SignalPayload::ReconnectRequest { token, device_label } => {
                                match hub.handle_reconnect_request(&token, device_label, tx.clone()).await {
                                    Ok(sess_id) => {
                                        phone_session_id = Some(sess_id);
                                    }
                                    Err((err_code, err_msg)) => {
                                        let err = SignalMessage::error(None, err_code, err_msg);
                                        if let Ok(s) = serde_json::to_string(&err) {
                                            let _ = tx.send(s);
                                        }
                                    }
                                }
                            }
                            SignalPayload::ReceiverHello { receiver_id, kind, token } => {
                                match hub.register_receiver(receiver_id.clone(), kind, &token, tx.clone()).await {
                                    Ok(()) => {
                                        receiver_id_bound = Some(receiver_id);
                                    }
                                    Err((err_code, err_msg)) => {
                                        let err = SignalMessage::error(None, err_code, err_msg);
                                        if let Ok(s) = serde_json::to_string(&err) {
                                            let _ = tx.send(s);
                                        }
                                    }
                                }
                            }
                            SignalPayload::Offer { receiver_id, sdp } => {
                                if let Some(ref sid) = phone_session_id {
                                    hub.relay_phone_to_receiver(
                                        sid,
                                        &receiver_id,
                                        SignalPayload::Offer { receiver_id: receiver_id.clone(), sdp },
                                    ).await;
                                }
                            }
                            SignalPayload::Answer { receiver_id, sdp } => {
                                if receiver_id_bound.is_some() {
                                    hub.relay_receiver_to_phone(SignalPayload::Answer { receiver_id, sdp }).await;
                                }
                            }
                            SignalPayload::IceCandidate { receiver_id, candidate } => {
                                if let Some(ref sid) = phone_session_id {
                                    hub.relay_phone_to_receiver(
                                        sid,
                                        &receiver_id,
                                        SignalPayload::IceCandidate { receiver_id: receiver_id.clone(), candidate },
                                    ).await;
                                } else if receiver_id_bound.is_some() {
                                    hub.relay_receiver_to_phone(SignalPayload::IceCandidate { receiver_id, candidate }).await;
                                }
                            }
                            SignalPayload::QualityChanged { quality } => {
                                if phone_session_id.is_some() || receiver_id_bound.is_some() {
                                    hub.set_quality(quality).await;
                                }
                            }
                            SignalPayload::FpsChanged { fps_mode } => {
                                if phone_session_id.is_some() || receiver_id_bound.is_some() {
                                    hub.set_fps_mode(fps_mode).await;
                                }
                            }
                            SignalPayload::TorchChanged { enabled } => {
                                if phone_session_id.is_some() || receiver_id_bound.is_some() {
                                    hub.set_torch(enabled).await;
                                }
                            }
                            SignalPayload::CameraSwitch { facing } => {
                                if phone_session_id.is_some() || receiver_id_bound.is_some() {
                                    hub.set_facing(facing).await;
                                }
                            }
                            SignalPayload::PhoneStats {
                                width,
                                height,
                                fps,
                                facing,
                                zoom,
                                requested_quality,
                                audio_tracks,
                                warning,
                            } => {
                                if let Some(ref sid) = phone_session_id {
                                    hub.update_phone_stats(
                                        sid,
                                        PhoneStats {
                                            width,
                                            height,
                                            fps,
                                            facing,
                                            zoom,
                                            requested_quality,
                                            audio_tracks,
                                            warning,
                                        },
                                    ).await;
                                }
                            }
                            SignalPayload::SessionClose { reason } => {
                                if let Some(ref sid) = phone_session_id {
                                    hub.disconnect_phone(
                                        reason.as_deref().unwrap_or("Zamknięto przez telefon"),
                                        Some(sid),
                                    ).await;
                                    phone_session_id = None;
                                }
                            }
                            SignalPayload::Ping {} => {
                                let pong = SignalMessage::new(phone_session_id.clone(), SignalPayload::Pong {});
                                if let Ok(s) = serde_json::to_string(&pong) {
                                    let _ = tx.send(s);
                                }
                            }
                            _ => {}
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
        }
    }

    if let Some(sid) = phone_session_id {
        hub.disconnect_phone("Połączenie WebSocket telefonu zostało zamknięte", Some(&sid))
            .await;
    }
    if let Some(rid) = receiver_id_bound {
        hub.unregister_receiver(&rid).await;
    }
}

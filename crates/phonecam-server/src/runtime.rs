use crate::assets;
use crate::ws::handle_socket;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{DefaultBodyLimit, Query, State, WebSocketUpgrade};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as HyperAutoBuilder;
use hyper_util::service::TowerToHyperService;
use phonecam_core::{
    AppConfig, CameraFacing, FpsMode, HotkeyConfig, LogRing, SavedFxPreset, StudioEffects,
    SystemNetworkSnapshot, TrustedDevice, UpdateStatus, VideoQuality, VirtualCameraInfo,
    VirtualCameraWriter, apply_firewall_rule, check_github_update, detect_app_browser_name,
    download_and_launch_installer, inspect_virtual_camera_driver, inspect_windows_network,
    is_windows_startup_enabled, open_url_in_browser, open_windows_ethernet_settings,
    quick_fix_private_and_firewall, register_virtual_camera_driver, rename_virtual_camera_device,
    set_network_profile_category, set_windows_startup,
};
use phonecam_security::{
    CertificateBundle, CertificateMetadata, ensure_certificates, generate_session_token,
    load_rustls_config,
};
use phonecam_signaling::{SignalingHub, SignalingStatusSnapshot};
use qrcode::{QrCode, render::svg};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, RwLock, watch};
use tokio_rustls::TlsAcceptor;

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeUrls {
    pub desktop_url: String,
    pub phone_mdns_url: String,
    pub phone_ip_url: String,
    pub ca_setup_ip_url: String,
    pub ca_setup_mdns_url: String,
    pub obs_receiver_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct QrSvgs {
    pub pair_svg: String,
    pub ca_svg: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OnboardingTelemetry {
    pub ca_profile_downloaded: bool,
    pub https_phone_verified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticsSnapshot {
    pub https_port_local_ok: bool,
    pub ca_http_port_local_ok: bool,
    pub cert_covers_active_ip: bool,
    pub app_browser_detected: Option<String>,
    pub http_ca_hits: u64,
    pub https_tcp_hits: u64,
    pub https_ok_hits: u64,
    pub tls_errors: u64,
    pub last_peer_ip: Option<String>,
    pub last_tls_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FullStateResponse {
    pub version: String,
    pub https_running: bool,
    pub active_lan_ip: String,
    pub has_custom_brb_image: bool,
    pub onboarding: OnboardingTelemetry,
    pub diagnostics: DiagnosticsSnapshot,
    pub config: AppConfig,
    pub network: SystemNetworkSnapshot,
    pub certificate: CertificateMetadata,
    pub signaling: SignalingStatusSnapshot,
    pub virtual_camera: VirtualCameraInfo,
    pub update: UpdateStatus,
    pub receiver_token: String,
    pub urls: RuntimeUrls,
    pub qr: QrSvgs,
}

struct LanServerHandle {
    shutdown_tx: watch::Sender<bool>,
}

struct VcamRuntime {
    driver_installed: bool,
    device_name: String,
    obs_driver_available: bool,
    writer: Option<VirtualCameraWriter>,
    last_error: Option<String>,
}

#[derive(Clone)]
pub struct PhoneCamRuntime {
    pub config: Arc<RwLock<AppConfig>>,
    pub network: Arc<RwLock<SystemNetworkSnapshot>>,
    pub certs: Arc<RwLock<CertificateBundle>>,
    pub hub: SignalingHub,
    pub logs: LogRing,
    lan_handle: Arc<Mutex<Option<LanServerHandle>>>,
    vcam: Arc<std::sync::Mutex<VcamRuntime>>,
    update_status: Arc<RwLock<UpdateStatus>>,
    quit_tx: watch::Sender<bool>,
    hotkeys_tx: watch::Sender<HotkeyConfig>,
    ca_profile_downloaded: Arc<AtomicBool>,
    https_phone_verified: Arc<AtomicBool>,
    app_browser_detected: Option<String>,
    http_ca_hits: Arc<AtomicU64>,
    https_tcp_hits: Arc<AtomicU64>,
    https_ok_hits: Arc<AtomicU64>,
    tls_errors: Arc<AtomicU64>,
    last_peer_ip: Arc<RwLock<Option<String>>>,
    last_tls_error: Arc<RwLock<Option<String>>>,
    https_port_local_ok: Arc<AtomicBool>,
    ca_http_port_local_ok: Arc<AtomicBool>,
}

fn generate_qr_svg(content: &str) -> String {
    match QrCode::new(content.as_bytes()) {
        Ok(code) => code
            .render::<svg::Color>()
            .min_dimensions(200, 200)
            .quiet_zone(true)
            .dark_color(svg::Color("#111214"))
            .light_color(svg::Color("#ffffff"))
            .build(),
        Err(_) => "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'></svg>".to_string(),
    }
}

impl PhoneCamRuntime {
    pub fn bootstrap() -> Result<Self, String> {
        let logs = LogRing::new();
        let mut config = AppConfig::load();
        config.launch_at_startup = is_windows_startup_enabled();
        logs.info(
            "core",
            format!("Wczytano konfigurację PhoneCam v{}.", phonecam_core::CURRENT_VERSION),
        );

        let network = inspect_windows_network(config.https_port, config.setup_http_port);
        let lan_ips: Vec<String> = network.interfaces.iter().map(|i| i.ip.clone()).collect();

        let certs_dir = AppConfig::certs_dir();
        let certs = ensure_certificates(&certs_dir, &network.hostname, &lan_ips, false, false)
            .map_err(|e| format!("Nie udało się przygotować certyfikatów TLS: {e}"))?;
        logs.info(
            "security",
            format!(
                "Certyfikaty TLS gotowe (mDNS: {}, ważne do: {}).",
                certs.metadata.mdns_host, certs.metadata.valid_to
            ),
        );

        let trusted_hashes: Vec<String> = config
            .trusted_devices
            .iter()
            .map(|d| d.token_hash.clone())
            .collect();
        let hub = SignalingHub::new(
            config.default_quality,
            config.default_fps,
            config.target_bitrate_mbps,
            config.preferred_codec.clone(),
            config.default_facing,
            config.effects.clone(),
            trusted_hashes,
            logs.clone(),
        );
        let (driver_installed, device_name, obs_driver_available) = inspect_virtual_camera_driver();
        logs.info(
            "vcam",
            if driver_installed {
                format!("Wykryto sterownik kamery wirtualnej Windows: \"{device_name}\".")
            } else {
                "Sterownik kamery wirtualnej Windows nie jest jeszcze zarejestrowany.".to_string()
            },
        );

        let (quit_tx, _quit_rx) = watch::channel(false);
        let (hotkeys_tx, _hotkeys_rx) = watch::channel(config.hotkeys.clone());
        let app_browser_detected = detect_app_browser_name();

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            network: Arc::new(RwLock::new(network)),
            certs: Arc::new(RwLock::new(certs)),
            hub,
            logs,
            lan_handle: Arc::new(Mutex::new(None)),
            vcam: Arc::new(std::sync::Mutex::new(VcamRuntime {
                driver_installed,
                device_name,
                obs_driver_available,
                writer: None,
                last_error: None,
            })),
            update_status: Arc::new(RwLock::new(UpdateStatus::default())),
            quit_tx,
            hotkeys_tx,
            ca_profile_downloaded: Arc::new(AtomicBool::new(false)),
            https_phone_verified: Arc::new(AtomicBool::new(false)),
            app_browser_detected,
            http_ca_hits: Arc::new(AtomicU64::new(0)),
            https_tcp_hits: Arc::new(AtomicU64::new(0)),
            https_ok_hits: Arc::new(AtomicU64::new(0)),
            tls_errors: Arc::new(AtomicU64::new(0)),
            last_peer_ip: Arc::new(RwLock::new(None)),
            last_tls_error: Arc::new(RwLock::new(None)),
            https_port_local_ok: Arc::new(AtomicBool::new(false)),
            ca_http_port_local_ok: Arc::new(AtomicBool::new(false)),
        })
    }

    pub async fn run_local_port_probes(&self) {
        let ip = self.active_lan_ip().await;
        let (https_port, setup_port) = {
            let cfg = self.config.read().await;
            (cfg.https_port, cfg.setup_http_port)
        };
        let https_ok = tokio::time::timeout(
            std::time::Duration::from_millis(700),
            TcpStream::connect((ip.as_str(), https_port)),
        )
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false);
        let ca_ok = tokio::time::timeout(
            std::time::Duration::from_millis(700),
            TcpStream::connect((ip.as_str(), setup_port)),
        )
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false);
        self.https_port_local_ok.store(https_ok, Ordering::Relaxed);
        self.ca_http_port_local_ok.store(ca_ok, Ordering::Relaxed);
    }

    pub async fn reset_diagnostics_counters(&self) {
        self.http_ca_hits.store(0, Ordering::Relaxed);
        self.https_tcp_hits.store(0, Ordering::Relaxed);
        self.https_ok_hits.store(0, Ordering::Relaxed);
        self.tls_errors.store(0, Ordering::Relaxed);
        *self.last_peer_ip.write().await = None;
        *self.last_tls_error.write().await = None;
    }

    pub fn subscribe_quit(&self) -> watch::Receiver<bool> {
        self.quit_tx.subscribe()
    }

    pub fn subscribe_hotkeys(&self) -> watch::Receiver<HotkeyConfig> {
        self.hotkeys_tx.subscribe()
    }

    pub fn request_quit(&self) {
        let _ = self.quit_tx.send(true);
    }

    pub async fn receiver_token(&self) -> String {
        self.hub.receiver_token().await
    }

    pub async fn toggle_privacy_from_tray(&self) {
        let updated = {
            let mut cfg = self.config.write().await;
            cfg.effects.privacy_mode = !cfg.effects.privacy_mode;
            let _ = cfg.save();
            cfg.effects.clone()
        };
        self.hub.set_effects(updated).await;
    }

    pub async fn toggle_freeze_from_tray(&self) {
        let updated = {
            let mut cfg = self.config.write().await;
            cfg.effects.freeze_frame = !cfg.effects.freeze_frame;
            let _ = cfg.save();
            cfg.effects.clone()
        };
        self.hub.set_effects(updated).await;
    }

    pub async fn trigger_snapshot_from_hotkey(&self) {
        self.hub.trigger_snapshot().await;
    }

    pub async fn persist_trusted_device(&self, token_hash: String, label: String) {
        let id = format!("dev-{}", &generate_session_token().as_str()[..8]);
        let created_at = format!(
            "{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        );
        let hashes = {
            let mut cfg = self.config.write().await;
            cfg.trusted_devices.push(TrustedDevice {
                id,
                label,
                token_hash,
                created_at,
            });
            // Keep at most 12 trusted devices
            if cfg.trusted_devices.len() > 12 {
                let drop_n = cfg.trusted_devices.len() - 12;
                cfg.trusted_devices.drain(0..drop_n);
            }
            let _ = cfg.save();
            cfg.trusted_devices
                .iter()
                .map(|d| d.token_hash.clone())
                .collect::<Vec<_>>()
        };
        self.hub.sync_trusted_hashes(hashes).await;
    }

    pub fn spawn_background_update_check(&self) {
        let rt = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let status = tokio::task::spawn_blocking(check_github_update)
                .await
                .unwrap_or_default();
            if status.update_available {
                rt.logs.info(
                    "updater",
                    format!(
                        "Dostępna nowa wersja PhoneCam v{} (zainstalowana: v{}).",
                        status.latest_version.as_deref().unwrap_or("?"),
                        status.current_version
                    ),
                );
            }
            *rt.update_status.write().await = status;
        });
    }

    pub fn close_vcam_writer(&self) {
        if let Ok(mut guard) = self.vcam.lock() {
            if guard.writer.take().is_some() {
                self.logs.info("vcam", "Zamknięto strumień kamery wirtualnej Windows.");
            }
        }
    }

    pub fn vcam_info(&self) -> VirtualCameraInfo {
        if let Ok(guard) = self.vcam.lock() {
            let (active, width, height, target_fps, frames_sent) = match &guard.writer {
                Some(w) => (true, w.width, w.height, w.target_fps, w.frames_sent),
                None => (false, 0, 0, 0, 0),
            };
            VirtualCameraInfo {
                driver_installed: guard.driver_installed,
                device_name: guard.device_name.clone(),
                active,
                width,
                height,
                target_fps,
                frames_sent,
                obs_driver_available: guard.obs_driver_available,
                last_error: guard.last_error.clone(),
            }
        } else {
            VirtualCameraInfo {
                driver_installed: false,
                device_name: "PhoneCam".to_string(),
                active: false,
                width: 0,
                height: 0,
                target_fps: 0,
                frames_sent: 0,
                obs_driver_available: false,
                last_error: None,
            }
        }
    }

    pub async fn refresh_vcam_driver_info(&self) {
        let (installed, name, obs_avail) =
            tokio::task::spawn_blocking(inspect_virtual_camera_driver)
                .await
                .unwrap_or((false, "PhoneCam".to_string(), false));
        if let Ok(mut guard) = self.vcam.lock() {
            guard.driver_installed = installed;
            guard.device_name = name;
            guard.obs_driver_available = obs_avail;
        }
    }

    pub async fn active_lan_ip(&self) -> String {
        let cfg = self.config.read().await;
        let net = self.network.read().await;
        if let Some(ref pref) = cfg.preferred_ip {
            if net.interfaces.iter().any(|i| &i.ip == pref) {
                return pref.clone();
            }
        }
        net.interfaces
            .first()
            .map(|i| i.ip.clone())
            .unwrap_or_else(|| "127.0.0.1".to_string())
    }

    pub async fn refresh_network_snapshot(&self) {
        let (https_port, setup_port) = {
            let cfg = self.config.read().await;
            (cfg.https_port, cfg.setup_http_port)
        };
        let snapshot = tokio::task::spawn_blocking(move || {
            inspect_windows_network(https_port, setup_port)
        })
        .await
        .unwrap_or_else(|_| inspect_windows_network(https_port, setup_port));

        let lan_ips: Vec<String> = snapshot.interfaces.iter().map(|i| i.ip.clone()).collect();
        let hostname = snapshot.hostname.clone();
        *self.network.write().await = snapshot;

        // Auto-renew server SAN cert if DHCP IP changed (preserving Root CA)
        let certs_dir = AppConfig::certs_dir();
        if let Ok(bundle) = ensure_certificates(&certs_dir, &hostname, &lan_ips, false, false) {
            *self.certs.write().await = bundle;
        }
    }

    pub async fn is_lan_running(&self) -> bool {
        self.lan_handle.lock().await.is_some()
    }

    /// Starts the LAN HTTPS server (:8443) and LAN HTTP CA-onboarding server (:8080 on LAN IP).
    pub async fn start_lan_servers(&self) -> Result<(), String> {
        let mut handle_guard = self.lan_handle.lock().await;
        if handle_guard.is_some() {
            return Ok(());
        }

        let (https_port, setup_port) = {
            let cfg = self.config.read().await;
            (cfg.https_port, cfg.setup_http_port)
        };
        let lan_ip = self.active_lan_ip().await;
        let bundle = self.certs.read().await.clone();
        let rustls_cfg =
            load_rustls_config(&bundle).map_err(|e| format!("Błąd konfiguracji rustls: {e}"))?;
        let tls_acceptor = TlsAcceptor::from(rustls_cfg);

        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        // Bind HTTPS on 0.0.0.0:{https_port} so ANY LAN interface (Wi-Fi, Ethernet, USB Apple) accepts connections
        let all_lan_ips: Vec<String> = self
            .network
            .read()
            .await
            .interfaces
            .iter()
            .map(|i| i.ip.clone())
            .collect();
        let bind_any = SocketAddr::new(IpAddr::from([0, 0, 0, 0]), https_port);
        let https_listeners: Vec<(SocketAddr, TcpListener)> = match TcpListener::bind(bind_any).await {
            Ok(l) => vec![(bind_any, l)],
            Err(_) => {
                let mut bound = Vec::new();
                let mut addrs = vec![SocketAddr::new(IpAddr::from([127, 0, 0, 1]), https_port)];
                if let Ok(ip) = lan_ip.parse::<IpAddr>() {
                    if !ip.is_loopback() {
                        addrs.push(SocketAddr::new(ip, https_port));
                    }
                }
                for a in addrs {
                    let l = TcpListener::bind(a)
                        .await
                        .map_err(|e| format!("Nie można uruchomić HTTPS na {a}: {e}"))?;
                    bound.push((a, l));
                }
                bound
            }
        };

        let https_router = self.build_https_router();
        let local_ips_set: Arc<Vec<String>> = Arc::new(all_lan_ips.clone());
        for (addr, listener) in https_listeners {
            let acceptor = tls_acceptor.clone();
            let app = https_router.clone();
            let mut rx = shutdown_rx.clone();
            let logs = self.logs.clone();
            let tcp_hits = self.https_tcp_hits.clone();
            let tls_errs = self.tls_errors.clone();
            let last_peer = self.last_peer_ip.clone();
            let last_tls_err = self.last_tls_error.clone();
            let own_ips = local_ips_set.clone();
            logs.info("server", format!("Serwer HTTPS nasłuchuje na https://{addr}/ (główne IP LAN: {lan_ip})"));

            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = rx.changed() => {
                            if *rx.borrow() { break; }
                        }
                        accept_res = listener.accept() => {
                            let Ok((tcp_stream, peer)) = accept_res else { continue; };
                            let acceptor = acceptor.clone();
                            let app = app.clone();
                            let conn_logs = logs.clone();
                            let tcp_hits = tcp_hits.clone();
                            let tls_errs = tls_errs.clone();
                            let last_peer = last_peer.clone();
                            let last_tls_err = last_tls_err.clone();
                            let own_ips = own_ips.clone();
                            tokio::spawn(async move {
                                let peer_ip = peer.ip();
                                let peer_str = peer_ip.to_string();
                                let is_external_lan = !peer_ip.is_loopback() && !own_ips.iter().any(|ip| ip == &peer_str);
                                if is_external_lan {
                                    tcp_hits.fetch_add(1, Ordering::Relaxed);
                                    *last_peer.write().await = Some(peer_str.clone());
                                    conn_logs.info(
                                        "tcp",
                                        format!("Połączenie przychodzące HTTPS od {}", peer_str),
                                    );
                                }
                                let tls_stream = match acceptor.accept(tcp_stream).await {
                                    Ok(s) => s,
                                    Err(e) => {
                                        if is_external_lan {
                                            tls_errs.fetch_add(1, Ordering::Relaxed);
                                            *last_tls_err.write().await = Some(e.to_string());
                                            conn_logs.warn(
                                                "tls",
                                                format!("Odrzucony handshake TLS od {}: {e}", peer_str),
                                            );
                                        }
                                        return;
                                    }
                                };
                                let io = TokioIo::new(tls_stream);
                                let service = TowerToHyperService::new(app);
                                let _ = HyperAutoBuilder::new(TokioExecutor::new())
                                    .serve_connection_with_upgrades(io, service)
                                    .await;
                            });
                        }
                    }
                }
            });
        }

        // Bind LAN-only HTTP CA onboarding server on all detected LAN IPs (127.0.0.1:8080 stays strictly isolated for Desktop API)
        let mut ca_ips = all_lan_ips;
        if !ca_ips.contains(&lan_ip) {
            ca_ips.push(lan_ip.clone());
        }
        for ip_str in ca_ips {
            let Ok(ip) = ip_str.parse::<IpAddr>() else { continue };
            if ip.is_loopback() {
                continue;
            }
            let ca_addr = SocketAddr::new(ip, setup_port);
            match TcpListener::bind(ca_addr).await {
                Ok(listener) => {
                    let ca_router = self.build_lan_ca_router();
                    let mut rx = shutdown_rx.clone();
                    self.logs.info(
                        "server",
                        format!("Strona instalacji CA (jednorazowa) aktywna na http://{ca_addr}/"),
                    );
                    tokio::spawn(async move {
                        let _ = axum::serve(listener, ca_router)
                            .with_graceful_shutdown(async move {
                                let _ = rx.wait_for(|v| *v).await;
                            })
                            .await;
                    });
                }
                Err(e) => {
                    self.logs.warn(
                        "server",
                        format!("Nie udało się otworzyć portu CA HTTP {ca_addr}: {e}"),
                    );
                }
            }
        }

        *handle_guard = Some(LanServerHandle { shutdown_tx });
        drop(handle_guard);
        self.run_local_port_probes().await;
        Ok(())
    }

    pub async fn stop_lan_servers(&self) {
        self.close_vcam_writer();
        self.hub
            .disconnect_phone("Serwer HTTPS został zatrzymany na komputerze", None)
            .await;
        let mut handle_guard = self.lan_handle.lock().await;
        if let Some(handle) = handle_guard.take() {
            let _ = handle.shutdown_tx.send(true);
            self.logs.info("server", "Zatrzymano serwer HTTPS LAN.");
        }
    }

    /// Starts the loopback-only Desktop UI + OBS Receiver + Control API server on 127.0.0.1:<setup_http_port>.
    pub async fn start_loopback_control_server(&self) -> Result<SocketAddr, String> {
        let port = self.config.read().await.setup_http_port;
        let addr = SocketAddr::new(IpAddr::from([127, 0, 0, 1]), port);
        let listener = TcpListener::bind(addr)
            .await
            .map_err(|e| format!("Nie można uruchomić lokalnego panelu na {addr}: {e}"))?;

        let router = self.build_loopback_router();
        self.logs.info(
            "server",
            format!("Panel Desktop i odbiornik OBS aktywne lokalnie na http://{addr}/desktop"),
        );

        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        Ok(addr)
    }

    pub async fn full_state(&self, refresh_net: bool) -> FullStateResponse {
        if refresh_net {
            self.refresh_network_snapshot().await;
        }
        let cfg = self.config.read().await.clone();
        let net = self.network.read().await.clone();
        let cert_meta = self.certs.read().await.metadata.clone();
        let sig = self.hub.status().await;
        let receiver_token = self.hub.receiver_token().await;
        let active_ip = self.active_lan_ip().await;
        let https_running = self.is_lan_running().await;

        let phone_mdns_url = format!(
            "https://{}:{}/phone?pair={}",
            net.mdns_host, cfg.https_port, sig.pairing_code
        );
        let phone_ip_url = format!(
            "https://{}:{}/phone?pair={}",
            active_ip, cfg.https_port, sig.pairing_code
        );
        let ca_setup_ip_url = format!("http://{}:{}/", active_ip, cfg.setup_http_port);
        let ca_setup_mdns_url = format!("http://{}:{}/", net.mdns_host, cfg.setup_http_port);
        let obs_receiver_url = format!(
            "http://127.0.0.1:{}/receiver?mode=obs&token={}",
            cfg.setup_http_port, receiver_token
        );
        let desktop_url = format!("http://127.0.0.1:{}/desktop", cfg.setup_http_port);

        let qr = QrSvgs {
            pair_svg: generate_qr_svg(&phone_ip_url),
            ca_svg: generate_qr_svg(&ca_setup_ip_url),
        };

        let cert_covers_active_ip = cert_meta.san_ips.iter().any(|ip| ip == &active_ip);
        let diagnostics = DiagnosticsSnapshot {
            https_port_local_ok: https_running && self.https_port_local_ok.load(Ordering::Relaxed),
            ca_http_port_local_ok: https_running
                && self.ca_http_port_local_ok.load(Ordering::Relaxed),
            cert_covers_active_ip,
            app_browser_detected: self.app_browser_detected.clone(),
            http_ca_hits: self.http_ca_hits.load(Ordering::Relaxed),
            https_tcp_hits: self.https_tcp_hits.load(Ordering::Relaxed),
            https_ok_hits: self.https_ok_hits.load(Ordering::Relaxed),
            tls_errors: self.tls_errors.load(Ordering::Relaxed),
            last_peer_ip: self.last_peer_ip.read().await.clone(),
            last_tls_error: self.last_tls_error.read().await.clone(),
        };

        FullStateResponse {
            version: phonecam_core::CURRENT_VERSION.to_string(),
            https_running,
            active_lan_ip: active_ip,
            has_custom_brb_image: AppConfig::custom_brb_image_path().exists(),
            onboarding: OnboardingTelemetry {
                ca_profile_downloaded: self.ca_profile_downloaded.load(Ordering::Relaxed),
                https_phone_verified: self.https_phone_verified.load(Ordering::Relaxed),
            },
            diagnostics,
            config: cfg,
            network: net,
            certificate: cert_meta,
            signaling: sig,
            virtual_camera: self.vcam_info(),
            update: self.update_status.read().await.clone(),
            receiver_token,
            urls: RuntimeUrls {
                desktop_url,
                phone_mdns_url,
                phone_ip_url,
                ca_setup_ip_url,
                ca_setup_mdns_url,
                obs_receiver_url,
            },
            qr,
        }
    }

    fn build_https_router(&self) -> Router {
        Router::new()
            .route("/", get(|| async { Redirect::temporary("/phone") }))
            .route(
                "/phone",
                get(|State(rt): State<PhoneCamRuntime>| async move {
                    rt.https_phone_verified.store(true, Ordering::Relaxed);
                    rt.https_ok_hits.fetch_add(1, Ordering::Relaxed);
                    rt.logs.info("https", "Otwarto stronę kamery /phone przez HTTPS (TLS zweryfikowany).");
                    Html(assets::PHONE_HTML)
                }),
            )
            .route(
                "/manifest.json",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "application/manifest+json; charset=utf-8")],
                        assets::PHONE_MANIFEST_JSON,
                    )
                }),
            )
            .route(
                "/apple-touch-icon.png",
                get(|| async {
                    (
                        [
                            (header::CONTENT_TYPE, "image/png"),
                            (header::CACHE_CONTROL, "public, max-age=86400"),
                        ],
                        assets::PHONECAM_ICON_PNG,
                    )
                }),
            )
            .route("/api/brb-image", get(api_brb_image_get_handler))
            .route(
                "/phone/styles.css",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                        assets::PHONE_CSS,
                    )
                }),
            )
            .route(
                "/phone/app.js",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
                        assets::PHONE_JS,
                    )
                }),
            )
            .route("/receiver", get(|| async { Html(assets::RECEIVER_HTML) }))
            .route(
                "/receiver/app.js",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
                        assets::RECEIVER_JS,
                    )
                }),
            )
            .route("/ws", get(ws_upgrade_handler))
            .route("/health", get(health_handler))
            .with_state(self.clone())
    }

    fn build_lan_ca_router(&self) -> Router {
        Router::new()
            .route("/", get(ca_setup_page_handler))
            .route("/ca.mobileconfig", get(ca_mobileconfig_handler))
            .route("/ca.cer", get(ca_cer_handler))
            .with_state(self.clone())
    }

    fn build_loopback_router(&self) -> Router {
        Router::new()
            .route("/", get(|| async { Redirect::temporary("/desktop") }))
            .route("/desktop", get(|| async { Html(assets::DESKTOP_HTML) }))
            .route(
                "/desktop/styles.css",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                        assets::DESKTOP_CSS,
                    )
                }),
            )
            .route(
                "/desktop/app.js",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
                        assets::DESKTOP_JS,
                    )
                }),
            )
            .route("/receiver", get(|| async { Html(assets::RECEIVER_HTML) }))
            .route(
                "/receiver/app.js",
                get(|| async {
                    (
                        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
                        assets::RECEIVER_JS,
                    )
                }),
            )
            .route("/ws", get(ws_upgrade_handler))
            .route("/ws-vcam", get(ws_vcam_upgrade_handler))
            .route("/ca.mobileconfig", get(ca_mobileconfig_handler))
            .route("/ca.cer", get(ca_cer_handler))
            .route("/api/state", get(api_state_handler))
            .route("/api/server/start", post(api_server_start_handler))
            .route("/api/server/stop", post(api_server_stop_handler))
            .route("/api/pairing/regenerate", post(api_pairing_regen_handler))
            .route("/api/camera/quality", post(api_quality_handler))
            .route("/api/camera/fps", post(api_fps_handler))
            .route("/api/camera/bitrate", post(api_bitrate_handler))
            .route("/api/camera/codec", post(api_codec_handler))
            .route("/api/camera/torch", post(api_torch_handler))
            .route("/api/camera/effects", post(api_effects_handler))
            .route(
                "/api/brb-image",
                get(api_brb_image_get_handler)
                    .post(api_brb_image_upload_handler)
                    .layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
            )
            .route("/api/brb-image/clear", post(api_brb_image_clear_handler))
            .route("/api/trusted/revoke", post(api_trusted_revoke_handler))
            .route("/api/trusted/clear", post(api_trusted_clear_handler))
            .route("/api/presets/save", post(api_preset_save_handler))
            .route("/api/presets/delete", post(api_preset_delete_handler))
            .route("/api/hotkeys", post(api_hotkeys_handler))
            .route("/api/diagnostics/probe", post(api_diagnostics_probe_handler))
            .route("/api/diagnostics/reset", post(api_diagnostics_reset_handler))
            .route("/api/app/quit", post(api_app_quit_handler))
            .route("/api/camera/facing", post(api_facing_handler))
            .route("/api/camera/disconnect", post(api_disconnect_handler))
            .route("/api/vcam/toggle", post(api_vcam_toggle_handler))
            .route("/api/vcam/rename", post(api_vcam_rename_handler))
            .route("/api/vcam/install", post(api_vcam_install_handler))
            .route("/api/network/firewall", post(api_firewall_handler))
            .route("/api/network/profile", post(api_network_profile_handler))
            .route("/api/network/quick-fix", post(api_network_quick_fix_handler))
            .route("/api/network/open-settings", post(api_network_open_settings_handler))
            .route("/api/config", post(api_config_handler))
            .route("/api/certs/renew", post(api_certs_renew_handler))
            .route("/api/certs/open-folder", post(api_certs_open_folder_handler))
            .route("/api/logs", get(api_logs_handler))
            .route("/api/logs/download", get(api_logs_download_handler))
            .route("/api/update/check", post(api_update_check_handler))
            .route("/api/update/install", post(api_update_install_handler))
            .route("/api/update/open", post(api_update_open_handler))
            .with_state(self.clone())
    }
}

async fn ws_upgrade_handler(
    ws: WebSocketUpgrade,
    State(rt): State<PhoneCamRuntime>,
) -> impl IntoResponse {
    ws.max_message_size(phonecam_signaling::MAX_WS_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, rt))
}

#[derive(Deserialize)]
struct VcamWsQuery {
    token: Option<String>,
}

async fn ws_vcam_upgrade_handler(
    ws: WebSocketUpgrade,
    Query(q): Query<VcamWsQuery>,
    State(rt): State<PhoneCamRuntime>,
) -> Response {
    let expected = rt.hub.receiver_token().await;
    if q.token.as_deref() != Some(expected.as_str()) {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    ws.max_message_size(16 * 1024 * 1024)
        .on_upgrade(move |socket| handle_vcam_socket(socket, rt))
}

/// Receives raw frames from the local loopback receiver (`[PCVC, w:u16, h:u16, fmt:u8, pad:3, data...]`)
/// and writes them directly into Windows `OBSVirtualCamVideo` shared memory.
async fn handle_vcam_socket(mut socket: WebSocket, rt: PhoneCamRuntime) {
    while let Some(Ok(msg)) = socket.recv().await {
        match msg {
            Message::Binary(bytes) => {
                if bytes.len() < 12 || &bytes[0..4] != b"PCVC" {
                    continue;
                }
                let (vcam_enabled, target_fps) = {
                    let cfg = rt.config.read().await;
                    (cfg.virtual_camera_enabled, cfg.default_fps.target_vcam_fps())
                };
                if !vcam_enabled {
                    rt.close_vcam_writer();
                    continue;
                }
                let width = u16::from_le_bytes([bytes[4], bytes[5]]) as u32;
                let height = u16::from_le_bytes([bytes[6], bytes[7]]) as u32;
                let fmt = bytes[8];
                let payload = &bytes[12..];

                if width < 16 || height < 16 || width > 3840 || height > 2160 {
                    continue;
                }

                if let Ok(mut guard) = rt.vcam.lock() {
                    if !guard.driver_installed {
                        guard.last_error = Some(
                            "Sterownik kamery wirtualnej nie jest zarejestrowany w Windows.".to_string(),
                        );
                        continue;
                    }
                    let needs_new = match &guard.writer {
                        Some(w) => {
                            w.width != (width & !1)
                                || w.height != (height & !1)
                                || w.target_fps != target_fps
                        }
                        None => true,
                    };
                    if needs_new {
                        guard.writer = None;
                        match VirtualCameraWriter::create(width, height, target_fps) {
                            Ok(w) => {
                                guard.last_error = None;
                                rt.logs.info(
                                    "vcam",
                                    format!(
                                        "Uruchomiono kamerę wirtualną Windows „{}” ({}×{} @ {} FPS).",
                                        guard.device_name, w.width, w.height, w.target_fps
                                    ),
                                );
                                guard.writer = Some(w);
                            }
                            Err(e) => {
                                if guard.last_error.as_deref() != Some(e.as_str()) {
                                    rt.logs.warn("vcam", e.clone());
                                    guard.last_error = Some(e);
                                }
                                continue;
                            }
                        }
                    }

                    if let Some(writer) = guard.writer.as_mut() {
                        match fmt {
                            0 => writer.write_nv12(payload),
                            1 => writer.write_i420(payload),
                            2 => writer.write_rgba(payload),
                            _ => {}
                        }
                    }
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    rt.close_vcam_writer();
}

async fn health_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    let net = rt.network.read().await;
    let cert = rt.certs.read().await;
    let cfg = rt.config.read().await;
    Json(serde_json::json!({
        "status": "ok",
        "https_port": cfg.https_port,
        "mdns_host": net.mdns_host,
        "certificate_valid_to": cert.metadata.valid_to,
    }))
}

async fn ca_setup_page_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    rt.http_ca_hits.fetch_add(1, Ordering::Relaxed);
    let mdns = rt.network.read().await.mdns_host.clone();
    let ip = rt.active_lan_ip().await;
    let port = rt.config.read().await.https_port;
    Html(assets::render_ca_setup_html(&mdns, &ip, port))
}

async fn ca_mobileconfig_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    rt.ca_profile_downloaded.store(true, Ordering::Relaxed);
    rt.logs.info("security", "iPhone pobrał profil certyfikatu CA (.mobileconfig).");
    let body = rt.certs.read().await.mobileconfig_xml.clone();
    (
        [
            (header::CONTENT_TYPE, "application/x-apple-aspen-config"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"phonecam-root-ca.mobileconfig\"",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
}

async fn ca_cer_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    rt.ca_profile_downloaded.store(true, Ordering::Relaxed);
    rt.logs.info("security", "iPhone pobrał certyfikat CA (.cer).");
    let body = rt.certs.read().await.ca_der.clone();
    (
        [
            (header::CONTENT_TYPE, "application/x-x509-ca-cert"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"phonecam-root-ca.cer\"",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
}

#[derive(Deserialize)]
struct StateQuery {
    refresh_network: Option<String>,
}

async fn api_state_handler(
    State(rt): State<PhoneCamRuntime>,
    Query(q): Query<StateQuery>,
) -> impl IntoResponse {
    let refresh = q.refresh_network.as_deref() == Some("1");
    Json(rt.full_state(refresh).await)
}

async fn api_server_start_handler(State(rt): State<PhoneCamRuntime>) -> Response {
    match rt.start_lan_servers().await {
        Ok(()) => Json(serde_json::json!({ "ok": true })).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))).into_response(),
    }
}

async fn api_server_stop_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    rt.stop_lan_servers().await;
    Json(serde_json::json!({ "ok": true }))
}

async fn api_pairing_regen_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    let ticket = rt.hub.regenerate_pairing_code().await;
    Json(ticket)
}

#[derive(Deserialize)]
struct QualityReq {
    quality: VideoQuality,
}

async fn api_quality_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<QualityReq>,
) -> impl IntoResponse {
    {
        let mut cfg = rt.config.write().await;
        cfg.default_quality = req.quality;
        let _ = cfg.save();
    }
    rt.hub.set_quality(req.quality).await;
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct FpsReq {
    fps_mode: FpsMode,
}

async fn api_fps_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<FpsReq>,
) -> impl IntoResponse {
    {
        let mut cfg = rt.config.write().await;
        cfg.default_fps = req.fps_mode;
        let _ = cfg.save();
    }
    rt.hub.set_fps_mode(req.fps_mode).await;
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct BitrateReq {
    target_bitrate_mbps: u8,
}

async fn api_bitrate_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<BitrateReq>,
) -> impl IntoResponse {
    let clamped = req.target_bitrate_mbps.clamp(2, 30);
    {
        let mut cfg = rt.config.write().await;
        cfg.target_bitrate_mbps = clamped;
        let _ = cfg.save();
    }
    rt.hub.set_bitrate_mbps(clamped).await;
    Json(serde_json::json!({ "ok": true, "target_bitrate_mbps": clamped }))
}

#[derive(Deserialize)]
struct CodecReq {
    preferred_codec: String,
}

async fn api_codec_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<CodecReq>,
) -> impl IntoResponse {
    let normalized = match req.preferred_codec.to_ascii_lowercase().as_str() {
        "h264" => "h264",
        "vp8" => "vp8",
        "vp9" => "vp9",
        _ => "auto",
    }
    .to_string();
    {
        let mut cfg = rt.config.write().await;
        cfg.preferred_codec = normalized.clone();
        let _ = cfg.save();
    }
    rt.hub.set_preferred_codec(normalized.clone()).await;
    Json(serde_json::json!({ "ok": true, "preferred_codec": normalized }))
}

async fn api_brb_image_get_handler() -> Response {
    let path = AppConfig::custom_brb_image_path();
    match std::fs::read(&path) {
        Ok(bytes) if !bytes.is_empty() => {
            let ct = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
                "image/jpeg"
            } else if bytes.starts_with(b"RIFF") {
                "image/webp"
            } else {
                "image/png"
            };
            (
                [
                    (header::CONTENT_TYPE, ct),
                    (header::CACHE_CONTROL, "no-store"),
                ],
                bytes,
            )
                .into_response()
        }
        _ => (StatusCode::NOT_FOUND, "No custom BRB image").into_response(),
    }
}

async fn api_brb_image_upload_handler(
    State(rt): State<PhoneCamRuntime>,
    body: Bytes,
) -> Response {
    if body.is_empty() || body.len() > 8 * 1024 * 1024 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Obraz BRB musi mieć rozmiar od 1 B do 8 MB (PNG/JPG/WebP)." })),
        )
            .into_response();
    }
    let path = AppConfig::custom_brb_image_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(e) = std::fs::write(&path, &body) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Błąd zapisu obrazu BRB: {e}") })),
        )
            .into_response();
    }
    let updated = {
        let mut cfg = rt.config.write().await;
        cfg.effects.use_custom_brb = true;
        let _ = cfg.save();
        cfg.effects.clone()
    };
    rt.hub.set_effects(updated).await;
    rt.logs.info("fx", "Zapisano własny obrazek planszy Prywatność / BRB.");
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn api_brb_image_clear_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    let _ = std::fs::remove_file(AppConfig::custom_brb_image_path());
    let updated = {
        let mut cfg = rt.config.write().await;
        cfg.effects.use_custom_brb = false;
        let _ = cfg.save();
        cfg.effects.clone()
    };
    rt.hub.set_effects(updated).await;
    rt.logs.info("fx", "Usunięto własny obrazek BRB (przywrócono domyślną planszę).");
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct TrustedRevokeReq {
    id: String,
}

async fn api_trusted_revoke_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<TrustedRevokeReq>,
) -> impl IntoResponse {
    let hashes = {
        let mut cfg = rt.config.write().await;
        cfg.trusted_devices.retain(|d| d.id != req.id);
        let _ = cfg.save();
        cfg.trusted_devices
            .iter()
            .map(|d| d.token_hash.clone())
            .collect::<Vec<_>>()
    };
    rt.hub.sync_trusted_hashes(hashes).await;
    rt.logs.info("security", format!("Odwołano zaufane urządzenie ({}).", req.id));
    Json(serde_json::json!({ "ok": true }))
}

async fn api_trusted_clear_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    {
        let mut cfg = rt.config.write().await;
        cfg.trusted_devices.clear();
        let _ = cfg.save();
    }
    rt.hub.sync_trusted_hashes(Vec::new()).await;
    rt.logs.info("security", "Odwołano wszystkie zaufane urządzenia iPhone.");
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct TorchReq {
    enabled: bool,
}

async fn api_torch_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<TorchReq>,
) -> impl IntoResponse {
    rt.hub.set_torch(req.enabled).await;
    Json(serde_json::json!({ "ok": true }))
}

async fn api_effects_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(effects): Json<StudioEffects>,
) -> impl IntoResponse {
    {
        let mut cfg = rt.config.write().await;
        cfg.effects = effects.clone();
        let _ = cfg.save();
    }
    rt.hub.set_effects(effects).await;
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct FacingReq {
    facing: CameraFacing,
}

async fn api_facing_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<FacingReq>,
) -> impl IntoResponse {
    {
        let mut cfg = rt.config.write().await;
        cfg.default_facing = req.facing;
        let _ = cfg.save();
    }
    rt.hub.set_facing(req.facing).await;
    Json(serde_json::json!({ "ok": true }))
}

async fn api_disconnect_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    rt.close_vcam_writer();
    rt.hub
        .disconnect_phone("Rozłączono z panelu PhoneCam", None)
        .await;
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct VcamToggleReq {
    enabled: bool,
}

async fn api_vcam_toggle_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<VcamToggleReq>,
) -> impl IntoResponse {
    {
        let mut cfg = rt.config.write().await;
        cfg.virtual_camera_enabled = req.enabled;
        let _ = cfg.save();
    }
    if !req.enabled {
        rt.close_vcam_writer();
    }
    rt.logs.info(
        "vcam",
        if req.enabled {
            "Włączono wyjście kamery wirtualnej Windows."
        } else {
            "Wyłączono wyjście kamery wirtualnej Windows."
        },
    );
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct VcamRenameReq {
    name: String,
}

async fn api_vcam_rename_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<VcamRenameReq>,
) -> Response {
    let target_name = req.name.clone();
    let res = tokio::task::spawn_blocking(move || rename_virtual_camera_device(&target_name))
        .await
        .unwrap_or_else(|e| Err(format!("Błąd zadania: {e}")));

    match res {
        Ok(()) => {
            rt.refresh_vcam_driver_info().await;
            rt.logs.info(
                "vcam",
                format!("Zmieniono nazwę kamery wirtualnej w systemie Windows na „{}”.", req.name),
            );
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))).into_response(),
    }
}

async fn api_vcam_install_handler(State(rt): State<PhoneCamRuntime>) -> Response {
    let res = tokio::task::spawn_blocking(register_virtual_camera_driver)
        .await
        .unwrap_or_else(|e| Err(format!("Błąd zadania: {e}")));

    match res {
        Ok(()) => {
            rt.refresh_vcam_driver_info().await;
            rt.logs
                .info("vcam", "Zarejestrowano sterownik kamery wirtualnej Windows.");
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))).into_response(),
    }
}

#[derive(Deserialize)]
struct FirewallReq {
    enable: bool,
    #[serde(default)]
    allow_public_profile: bool,
}

async fn api_firewall_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<FirewallReq>,
) -> Response {
    let (https_port, setup_port) = {
        let cfg = rt.config.read().await;
        (cfg.https_port, cfg.setup_http_port)
    };
    let res = tokio::task::spawn_blocking(move || {
        apply_firewall_rule(req.enable, https_port, setup_port, req.allow_public_profile)
    })
    .await
    .unwrap_or_else(|e| Err(format!("Błąd zadania: {e}")));

    match res {
        Ok(()) => {
            rt.logs.info(
                "network",
                if req.enable {
                    "Włączono regułę Windows Firewall dla PhoneCam."
                } else {
                    "Wyłączono regułę Windows Firewall dla PhoneCam."
                },
            );
            rt.refresh_network_snapshot().await;
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => {
            rt.logs.warn("network", format!("Zmiana zapory anulowana lub nieudana: {e}"));
            (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))).into_response()
        }
    }
}

#[derive(Deserialize)]
struct NetworkProfileReq {
    interface_index: u32,
    private: bool,
}

async fn api_network_profile_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<NetworkProfileReq>,
) -> Response {
    let res = tokio::task::spawn_blocking(move || {
        set_network_profile_category(req.interface_index, req.private)
    })
    .await
    .unwrap_or_else(|e| Err(format!("Błąd zadania: {e}")));

    match res {
        Ok(()) => {
            rt.logs.info(
                "network",
                format!(
                    "Zmieniono kategorię profilu sieci (idx={}) na {}.",
                    req.interface_index,
                    if req.private { "Private" } else { "Public" }
                ),
            );
            rt.refresh_network_snapshot().await;
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => {
            rt.logs.warn("network", format!("Zmiana profilu sieci anulowana lub nieudana: {e}"));
            (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))).into_response()
        }
    }
}

async fn api_network_quick_fix_handler(State(rt): State<PhoneCamRuntime>) -> Response {
    let (https_port, setup_port) = {
        let cfg = rt.config.read().await;
        (cfg.https_port, cfg.setup_http_port)
    };
    let res = tokio::task::spawn_blocking(move || {
        quick_fix_private_and_firewall(https_port, setup_port)
    })
    .await
    .unwrap_or_else(|e| Err(format!("Błąd zadania: {e}")));

    match res {
        Ok(()) => {
            rt.logs.info(
                "network",
                "Przełączono aktywną sieć na Private i włączono regułę Windows Firewall (LocalSubnet).",
            );
            rt.refresh_network_snapshot().await;
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => {
            rt.logs.warn("network", format!("Szybka naprawa sieci nie powiodła się: {e}"));
            (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))).into_response()
        }
    }
}

async fn api_network_open_settings_handler(State(rt): State<PhoneCamRuntime>) -> Response {
    match open_windows_ethernet_settings() {
        Ok(()) => {
            rt.logs.info("network", "Otwarto Ustawienia sieci Ethernet w systemie Windows.");
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))).into_response(),
    }
}

#[derive(Deserialize)]
struct ConfigPatch {
    preferred_ip: Option<String>,
    auto_start_server: Option<bool>,
    pause_desktop_preview_when_obs_active: Option<bool>,
    minimize_to_tray: Option<bool>,
    launch_at_startup: Option<bool>,
    onboarding_completed: Option<bool>,
    language: Option<String>,
    theme: Option<String>,
}

async fn api_config_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(patch): Json<ConfigPatch>,
) -> Response {
    let mut ip_changed = false;
    if let Some(startup) = patch.launch_at_startup {
        let res = tokio::task::spawn_blocking(move || set_windows_startup(startup))
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
        if let Err(e) = res {
            return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))).into_response();
        }
    }
    {
        let mut cfg = rt.config.write().await;
        if let Some(ip) = patch.preferred_ip {
            ip_changed = cfg.preferred_ip.as_deref() != Some(ip.as_str());
            cfg.preferred_ip = Some(ip);
        }
        if let Some(v) = patch.auto_start_server {
            cfg.auto_start_server = v;
        }
        if let Some(v) = patch.pause_desktop_preview_when_obs_active {
            cfg.pause_desktop_preview_when_obs_active = v;
        }
        if let Some(v) = patch.minimize_to_tray {
            cfg.minimize_to_tray = v;
        }
        if let Some(v) = patch.launch_at_startup {
            cfg.launch_at_startup = v;
        }
        if let Some(v) = patch.onboarding_completed {
            cfg.onboarding_completed = v;
        }
        if let Some(lang) = patch.language {
            if matches!(lang.as_str(), "pl" | "en") {
                cfg.language = lang;
            }
        }
        if let Some(t) = patch.theme {
            if matches!(t.as_str(), "graphite" | "oled" | "daylight" | "nord" | "amber") {
                cfg.theme = t;
            }
        }
        let _ = cfg.save();
    }
    if ip_changed && rt.is_lan_running().await {
        rt.stop_lan_servers().await;
        let _ = rt.start_lan_servers().await;
    }
    Json(serde_json::json!({ "ok": true })).into_response()
}

#[derive(Deserialize)]
struct SavePresetReq {
    name: String,
    effects: StudioEffects,
}

async fn api_preset_save_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<SavePresetReq>,
) -> impl IntoResponse {
    let clean_name: String = req.name.trim().chars().take(28).collect();
    if !clean_name.is_empty() {
        let mut cfg = rt.config.write().await;
        if let Some(existing) = cfg.saved_presets.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&clean_name)) {
            existing.effects = req.effects;
        } else {
            cfg.saved_presets.push(SavedFxPreset {
                name: clean_name,
                effects: req.effects,
            });
        }
        let _ = cfg.save();
    }
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct DeletePresetReq {
    name: String,
}

async fn api_preset_delete_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<DeletePresetReq>,
) -> impl IntoResponse {
    let mut cfg = rt.config.write().await;
    cfg.saved_presets
        .retain(|p| !p.name.eq_ignore_ascii_case(req.name.trim()));
    let _ = cfg.save();
    Json(serde_json::json!({ "ok": true }))
}

async fn api_hotkeys_handler(
    State(rt): State<PhoneCamRuntime>,
    Json(req): Json<HotkeyConfig>,
) -> impl IntoResponse {
    let clean = HotkeyConfig {
        privacy: req.privacy.trim().chars().take(32).collect(),
        freeze: req.freeze.trim().chars().take(32).collect(),
        snapshot: req.snapshot.trim().chars().take(32).collect(),
    };
    {
        let mut cfg = rt.config.write().await;
        cfg.hotkeys = clean.clone();
        let _ = cfg.save();
    }
    let _ = rt.hotkeys_tx.send(clean.clone());
    rt.logs.info(
        "hotkeys",
        format!(
            "Zapisano globalne skróty: BRB={}, Zamroź={}, PNG={}.",
            if clean.privacy.is_empty() { "wył." } else { &clean.privacy },
            if clean.freeze.is_empty() { "wył." } else { &clean.freeze },
            if clean.snapshot.is_empty() { "wył." } else { &clean.snapshot },
        ),
    );
    Json(serde_json::json!({ "ok": true, "hotkeys": clean }))
}

async fn api_diagnostics_probe_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    rt.refresh_network_snapshot().await;
    rt.run_local_port_probes().await;
    rt.refresh_vcam_driver_info().await;
    Json(rt.full_state(false).await)
}

async fn api_diagnostics_reset_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    rt.reset_diagnostics_counters().await;
    Json(serde_json::json!({ "ok": true }))
}

async fn api_app_quit_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    rt.logs.info("core", "Zamykanie PhoneCam na żądanie użytkownika.");
    rt.request_quit();
    Json(serde_json::json!({ "ok": true }))
}

async fn api_certs_renew_handler(State(rt): State<PhoneCamRuntime>) -> Response {
    let (hostname, lan_ips) = {
        let net = rt.network.read().await;
        (
            net.hostname.clone(),
            net.interfaces.iter().map(|i| i.ip.clone()).collect::<Vec<_>>(),
        )
    };
    let certs_dir = AppConfig::certs_dir();
    match ensure_certificates(&certs_dir, &hostname, &lan_ips, true, false) {
        Ok(bundle) => {
            *rt.certs.write().await = bundle;
            rt.logs.info("security", "Odnowiono certyfikat serwera TLS (Root CA bez zmian).");
            if rt.is_lan_running().await {
                rt.stop_lan_servers().await;
                let _ = rt.start_lan_servers().await;
            }
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn api_certs_open_folder_handler() -> impl IntoResponse {
    let dir = AppConfig::certs_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
    Json(serde_json::json!({ "ok": true }))
}

async fn api_logs_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    Json(serde_json::json!({
        "entries": rt.logs.snapshot(),
        "text": rt.logs.export_text(),
    }))
}

async fn api_logs_download_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    let body = rt.logs.export_text();
    (
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"phonecam-diagnostics.txt\"",
            ),
        ],
        body,
    )
}

async fn api_update_check_handler(State(rt): State<PhoneCamRuntime>) -> impl IntoResponse {
    let status = tokio::task::spawn_blocking(check_github_update)
        .await
        .unwrap_or_default();
    *rt.update_status.write().await = status.clone();
    Json(status)
}

async fn api_update_install_handler(State(rt): State<PhoneCamRuntime>) -> Response {
    let status = rt.update_status.read().await.clone();
    let res = tokio::task::spawn_blocking(move || download_and_launch_installer(&status))
        .await
        .unwrap_or_else(|e| Err(format!("Błąd zadania: {e}")));
    match res {
        Ok(path) => {
            rt.logs.info(
                "updater",
                format!("Zweryfikowano SHA-256 i uruchomiono instalator aktualizacji: {path}"),
            );
            Json(serde_json::json!({ "ok": true, "path": path })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))).into_response(),
    }
}

async fn api_update_open_handler(State(rt): State<PhoneCamRuntime>) -> Response {
    let url = rt.update_status.read().await.release_url.clone();
    match open_url_in_browser(&url) {
        Ok(()) => Json(serde_json::json!({ "ok": true })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))).into_response(),
    }
}

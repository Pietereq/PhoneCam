#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod tray;

use phonecam_core::AppConfig;
use phonecam_server::PhoneCamRuntime;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tray::{TrayCommand, spawn_tray};

fn find_app_browser() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn spawn_app_window(url: &str) -> Option<Child> {
    let profile_dir = AppConfig::data_dir().join("window-profile");
    let _ = std::fs::create_dir_all(&profile_dir);

    if let Some(browser) = find_app_browser() {
        let child = Command::new(browser)
            .arg(format!("--app={url}"))
            .arg("--window-size=1320,880")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            // Prevent Chromium/Edge from throttling or freezing WebRTC & Virtual Camera when minimized/occluded
            .arg("--disable-background-timer-throttling")
            .arg("--disable-backgrounding-occluded-windows")
            .arg("--disable-renderer-backgrounding")
            .arg("--disable-features=CalculateNativeWinOcclusion,IntensiveWakeUpThrottling")
            .arg(format!("--user-data-dir={}", profile_dir.display()))
            .spawn();
        if let Ok(c) = child {
            return Some(c);
        }
    }

    let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    None
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let headless = args.iter().any(|a| a == "--headless" || a == "--no-window");
    let minimized = args.iter().any(|a| a == "--minimized");

    let cfg = AppConfig::load();
    let desktop_url = format!("http://127.0.0.1:{}/desktop", cfg.setup_http_port);

    // If another instance of PhoneCam is already running on loopback, simply open its window.
    if TcpStream::connect(("127.0.0.1", cfg.setup_http_port))
        .await
        .is_ok()
    {
        if !headless && !minimized {
            let _ = spawn_app_window(&desktop_url);
        }
        return;
    }

    let runtime = match PhoneCamRuntime::bootstrap() {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("[PhoneCam] Błąd inicjalizacji: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = runtime.start_loopback_control_server().await {
        eprintln!("[PhoneCam] Błąd panelu lokalnego: {err}");
        std::process::exit(1);
    }

    if runtime.config.read().await.auto_start_server {
        if let Err(err) = runtime.start_lan_servers().await {
            runtime
                .logs
                .error("server", format!("Autostart HTTPS nie powiódł się: {err}"));
        }
    }
    runtime.spawn_background_update_check();

    if headless {
        println!("PhoneCam v1.0.0 (headless) uruchomiony: {desktop_url}");
        let mut quit_rx = runtime.subscribe_quit();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = quit_rx.wait_for(|v| *v) => {}
        }
        runtime.stop_lan_servers().await;
        return;
    }

    let (tray_tx, mut tray_rx) = mpsc::unbounded_channel::<TrayCommand>();
    let tray_handle = spawn_tray(tray_tx.clone());
    let child_slot: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));

    let open_ui = |slot: &Arc<Mutex<Option<Child>>>, url: &str, rt: PhoneCamRuntime| {
        if let Some(child) = spawn_app_window(url) {
            let started = std::time::Instant::now();
            if let Ok(mut g) = slot.lock() {
                *g = Some(child);
            }
            let slot_wait = slot.clone();
            tokio::spawn(async move {
                let exited_quickly = tokio::task::spawn_blocking(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                        let mut g = match slot_wait.lock() {
                            Ok(g) => g,
                            Err(_) => return true,
                        };
                        match g.as_mut() {
                            Some(proc) => match proc.try_wait() {
                                Ok(Some(_)) => {
                                    *g = None;
                                    return started.elapsed() < std::time::Duration::from_secs(3);
                                }
                                Ok(None) => {}
                                Err(_) => {
                                    *g = None;
                                    return true;
                                }
                            },
                            None => return true,
                        }
                    }
                })
                .await
                .unwrap_or(true);

                // If user disabled "minimize to tray" and closed the window normally, quit cleanly
                if !exited_quickly && !rt.config.read().await.minimize_to_tray {
                    rt.request_quit();
                }
            });
        }
    };

    if !minimized {
        open_ui(&child_slot, &desktop_url, runtime.clone());
    }

    let mut quit_rx = runtime.subscribe_quit();
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            _ = quit_rx.wait_for(|v| *v) => break,
            Some(cmd) = tray_rx.recv() => {
                match cmd {
                    TrayCommand::OpenWindow => {
                        open_ui(&child_slot, &desktop_url, runtime.clone());
                    }
                    TrayCommand::TogglePrivacy => {
                        runtime.toggle_privacy_from_tray().await;
                    }
                    TrayCommand::NewPairingCode => {
                        let _ = runtime.hub.regenerate_pairing_code().await;
                    }
                    TrayCommand::Quit => {
                        break;
                    }
                }
            }
        }
    }

    if let Ok(mut g) = child_slot.lock() {
        if let Some(mut c) = g.take() {
            let _ = c.kill();
        }
    }
    tray_handle.shutdown();
    runtime.stop_lan_servers().await;
}

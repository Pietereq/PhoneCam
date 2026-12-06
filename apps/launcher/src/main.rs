#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod tray;

use phonecam_core::AppConfig;
use phonecam_server::PhoneCamRuntime;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tray::{TrayCommand, set_app_window_visible, spawn_tray};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn query_app_path_registry(exe_name: &str) -> Option<PathBuf> {
    let ps = format!(
        "foreach ($root in @('HKCU:','HKLM:')) {{ $p = \"$root\\Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe_name}\"; if (Test-Path $p) {{ $v = (Get-ItemProperty -Path $p -ErrorAction SilentlyContinue).'(default)'; if ($v) {{ Write-Output $v.Trim('\"'); break }} }} }}"
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        return None;
    }
    let p = PathBuf::from(s);
    if p.exists() { Some(p) } else { None }
}

fn find_edge_core_exe() -> Option<PathBuf> {
    for base in [
        r"C:\Program Files (x86)\Microsoft\EdgeCore",
        r"C:\Program Files\Microsoft\EdgeCore",
    ] {
        let Ok(entries) = std::fs::read_dir(base) else { continue };
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("msedge.exe"))
            .filter(|p| p.exists())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }
    None
}

fn find_app_browser() -> Option<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
        PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
        PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
        PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
        PathBuf::from(r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe"),
        PathBuf::from(r"C:\Program Files (x86)\BraveSoftware\Brave-Browser\Application\brave.exe"),
        PathBuf::from(r"C:\Program Files\Vivaldi\Application\vivaldi.exe"),
    ];
    if !local.is_empty() {
        let lb = PathBuf::from(&local);
        candidates.push(lb.join(r"Microsoft\Edge\Application\msedge.exe"));
        candidates.push(lb.join(r"Google\Chrome\Application\chrome.exe"));
        candidates.push(lb.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
        candidates.push(lb.join(r"Vivaldi\Application\vivaldi.exe"));
        candidates.push(lb.join(r"Chromium\Application\chrome.exe"));
        candidates.push(lb.join(r"Programs\Opera GX\opera.exe"));
        candidates.push(lb.join(r"Programs\Opera\opera.exe"));
    }
    for p in candidates {
        if p.exists() {
            return Some(p);
        }
    }
    if let Some(core) = find_edge_core_exe() {
        return Some(core);
    }
    for exe in ["msedge.exe", "chrome.exe", "brave.exe", "vivaldi.exe", "opera.exe"] {
        if let Some(p) = query_app_path_registry(exe) {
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
            .arg("--new-window")
            .arg("--window-size=1360,900")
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

/// Spawns an invisible headless Chromium receiver so the Windows Virtual Camera
/// stays 100% LIVE in Discord/Zoom/Teams even when the Desktop GUI window is closed to tray
/// or started with `--minimized` on Windows boot!
fn spawn_background_vcam_worker(port: u16, receiver_token: &str) -> Option<Child> {
    let browser = find_app_browser()?;
    let profile_dir = AppConfig::data_dir().join("bg-vcam-profile");
    let _ = std::fs::create_dir_all(&profile_dir);
    let url = format!(
        "http://127.0.0.1:{port}/receiver?mode=desktop&vcam=1&bg=1&token={receiver_token}"
    );
    let mut cmd = Command::new(browser);
    cmd.arg("--headless=new")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--autoplay-policy=no-user-gesture-required")
        .arg("--disable-background-timer-throttling")
        .arg("--disable-backgrounding-occluded-windows")
        .arg("--disable-renderer-backgrounding")
        .arg("--disable-features=CalculateNativeWinOcclusion,IntensiveWakeUpThrottling")
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg(url);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().ok()
}

fn kill_slot(slot: &Arc<Mutex<Option<Child>>>) {
    if let Ok(mut g) = slot.lock() {
        if let Some(mut c) = g.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let headless = args.iter().any(|a| a == "--headless" || a == "--no-window");
    let minimized = args.iter().any(|a| a == "--minimized");

    let cfg = AppConfig::load();
    let desktop_url = format!("http://127.0.0.1:{}/desktop", cfg.setup_http_port);

    // If another instance of PhoneCam is already running on loopback, restore/open its window.
    if TcpStream::connect(("127.0.0.1", cfg.setup_http_port))
        .await
        .is_ok()
    {
        if !headless && !minimized && !set_app_window_visible(true) {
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
        println!(
            "PhoneCam v{} (headless) uruchomiony: {desktop_url}",
            phonecam_core::CURRENT_VERSION
        );
        let mut quit_rx = runtime.subscribe_quit();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = quit_rx.wait_for(|v| *v) => {}
        }
        runtime.stop_lan_servers().await;
        return;
    }

    let (tray_tx, mut tray_rx) = mpsc::unbounded_channel::<TrayCommand>();
    let initial_hotkeys = runtime.config.read().await.hotkeys.clone();
    let tray_handle = spawn_tray(tray_tx.clone(), initial_hotkeys);
    let mut hotkeys_rx = runtime.subscribe_hotkeys();
    let ui_slot: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
    let bg_vcam_slot: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
    let setup_port = cfg.setup_http_port;
    let receiver_token = runtime.receiver_token().await;

    let start_bg_vcam = |bg_slot: &Arc<Mutex<Option<Child>>>, rt: &PhoneCamRuntime, tok: &str| {
        if let Ok(mut g) = bg_slot.lock() {
            if let Some(proc) = g.as_mut() {
                if matches!(proc.try_wait(), Ok(None)) {
                    return; // already running
                }
            }
            if let Some(child) = spawn_background_vcam_worker(setup_port, tok) {
                *g = Some(child);
                rt.logs.info(
                    "vcam",
                    "Uruchomiono cichy odbiornik wirtualnej kamery w tle (zasobnik systemowy).",
                );
            }
        }
    };

    let open_ui = |slot: &Arc<Mutex<Option<Child>>>,
                   bg_slot: &Arc<Mutex<Option<Child>>>,
                   url: &str,
                   rt: PhoneCamRuntime,
                   tok: String| {
        // First try unhiding an already running app window (0 ms interruption!)
        if set_app_window_visible(true) {
            return;
        }
        // Otherwise stop headless background vcam worker so there's no duplicate receiver
        kill_slot(bg_slot);

        if let Some(child) = spawn_app_window(url) {
            let started = std::time::Instant::now();
            if let Ok(mut g) = slot.lock() {
                *g = Some(child);
            }
            let slot_wait = slot.clone();
            let bg_wait = bg_slot.clone();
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

                if !exited_quickly {
                    let (min_to_tray, vcam_enabled) = {
                        let c = rt.config.read().await;
                        (c.minimize_to_tray, c.virtual_camera_enabled)
                    };
                    if !min_to_tray {
                        rt.request_quit();
                    } else if vcam_enabled {
                        // Keep the Windows Virtual Camera LIVE in the background after closing the GUI!
                        if let Ok(mut bg) = bg_wait.lock() {
                            if let Some(worker) = spawn_background_vcam_worker(setup_port, &tok) {
                                *bg = Some(worker);
                                rt.logs.info(
                                    "vcam",
                                    "Okno zamknięte do zasobnika — kamera wirtualna działa dalej w tle.",
                                );
                            }
                        }
                    }
                }
            });
        }
    };

    if minimized {
        if runtime.config.read().await.virtual_camera_enabled {
            start_bg_vcam(&bg_vcam_slot, &runtime, &receiver_token);
        }
    } else {
        open_ui(
            &ui_slot,
            &bg_vcam_slot,
            &desktop_url,
            runtime.clone(),
            receiver_token.clone(),
        );
    }

    let mut quit_rx = runtime.subscribe_quit();
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            _ = quit_rx.wait_for(|v| *v) => break,
            Ok(()) = hotkeys_rx.changed() => {
                let next_hk = hotkeys_rx.borrow().clone();
                tray_handle.update_hotkeys(next_hk);
            }
            Some(cmd) = tray_rx.recv() => {
                match cmd {
                    TrayCommand::OpenWindow => {
                        open_ui(&ui_slot, &bg_vcam_slot, &desktop_url, runtime.clone(), receiver_token.clone());
                    }
                    TrayCommand::HideWindow => {
                        set_app_window_visible(false);
                    }
                    TrayCommand::TogglePrivacy => {
                        runtime.toggle_privacy_from_tray().await;
                    }
                    TrayCommand::ToggleFreeze => {
                        runtime.toggle_freeze_from_tray().await;
                    }
                    TrayCommand::TriggerSnapshot => {
                        runtime.trigger_snapshot_from_hotkey().await;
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

    kill_slot(&bg_vcam_slot);
    kill_slot(&ui_slot);
    tray_handle.shutdown();
    runtime.stop_lan_servers().await;
}

#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use phonecam_core::AppConfig;
use phonecam_server::PhoneCamRuntime;
use std::path::PathBuf;
use std::process::{Child, Command};
use tokio::net::TcpStream;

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
            .arg("--window-size=1280,840")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            // CRITICAL: Prevent Chromium/Edge from throttling or freezing the WebRTC decoder
            // and Virtual Camera frame pump when the PhoneCam window is minimized or occluded!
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

    // Fallback: open in default browser
    let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    None
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let headless = args.iter().any(|a| a == "--headless" || a == "--no-window");

    let cfg = AppConfig::load();
    let desktop_url = format!("http://127.0.0.1:{}/desktop", cfg.setup_http_port);

    // If another instance of PhoneCam is already running on loopback, simply open its window.
    if TcpStream::connect(("127.0.0.1", cfg.setup_http_port))
        .await
        .is_ok()
    {
        if !headless {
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
        println!("PhoneCam (headless) uruchomiony: {desktop_url}");
        let _ = tokio::signal::ctrl_c().await;
        runtime.stop_lan_servers().await;
        return;
    }

    // Launch native standalone desktop window and wait until user closes it (or Ctrl+C)
    if let Some(mut window_proc) = spawn_app_window(&desktop_url) {
        let started_at = std::time::Instant::now();
        let wait_window = tokio::task::spawn_blocking(move || {
            let _ = window_proc.wait();
        });
        tokio::select! {
            _ = wait_window => {
                // If Edge handed off to an existing background process and exited immediately (< 3s),
                // keep the PhoneCam server alive instead of shutting down unexpectedly.
                if started_at.elapsed() < std::time::Duration::from_secs(3) {
                    let _ = tokio::signal::ctrl_c().await;
                }
            }
            _ = tokio::signal::ctrl_c() => {}
        }
    } else {
        let _ = tokio::signal::ctrl_c().await;
    }

    runtime.stop_lan_servers().await;
}

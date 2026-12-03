#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use phonecam_server::PhoneCamRuntime;

fn main() {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let backend = PhoneCamRuntime::bootstrap().expect("PhoneCam bootstrap failed");

    rt.block_on(async {
        backend
            .start_loopback_control_server()
            .await
            .expect("loopback control server");
        if backend.config.read().await.auto_start_server {
            let _ = backend.start_lan_servers().await;
        }
    });

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running PhoneCam Tauri application");

    rt.block_on(async {
        backend.stop_lan_servers().await;
    });
}

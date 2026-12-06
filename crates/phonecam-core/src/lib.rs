pub mod config;
pub mod logging;
pub mod network;
pub mod updater;
pub mod vcam;

pub use config::{
    AppConfig, CameraFacing, FpsMode, HotkeyConfig, SavedFxPreset, StudioEffects, TrustedDevice,
    VideoQuality, hash_trusted_token, parse_hotkey_win32,
};
pub use logging::{LogEntry, LogRing};
pub use network::{
    FirewallStatus, NetworkInterfaceInfo, NetworkProfileInfo, SystemNetworkSnapshot,
    apply_firewall_rule, detect_app_browser_name, detect_lan_interfaces, get_hostname,
    inspect_windows_network, is_windows_startup_enabled, open_windows_ethernet_settings,
    quick_fix_private_and_firewall, set_network_profile_category, set_windows_startup,
};
pub use updater::{
    CURRENT_VERSION, GITHUB_REPO, UpdateStatus, check_github_update, download_and_launch_installer,
    open_url_in_browser,
};
pub use vcam::{
    VirtualCameraInfo, VirtualCameraWriter, inspect_virtual_camera_driver,
    register_virtual_camera_driver, rename_virtual_camera_device,
};

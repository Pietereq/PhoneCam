use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoQuality {
    #[serde(rename = "4k")]
    P2160,
    #[serde(rename = "1080p")]
    P1080,
    #[serde(rename = "720p")]
    P720,
}

impl Default for VideoQuality {
    fn default() -> Self {
        Self::P1080
    }
}

impl VideoQuality {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::P2160 => "4k",
            Self::P1080 => "1080p",
            Self::P720 => "720p",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CameraFacing {
    #[serde(rename = "environment")]
    Rear,
    #[serde(rename = "user")]
    Front,
}

impl Default for CameraFacing {
    fn default() -> Self {
        Self::Rear
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FpsMode {
    #[serde(rename = "30")]
    Fps30,
    #[serde(rename = "60")]
    Fps60,
    #[serde(rename = "unlocked")]
    Unlocked,
}

impl Default for FpsMode {
    fn default() -> Self {
        Self::Fps30
    }
}

impl FpsMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fps30 => "30",
            Self::Fps60 => "60",
            Self::Unlocked => "unlocked",
        }
    }

    pub fn target_vcam_fps(&self) -> u32 {
        match self {
            Self::Fps30 => 30,
            Self::Fps60 | Self::Unlocked => 60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StudioEffects {
    pub mirror: bool,
    pub rotation: u16,       // 0, 90, 180, 270
    pub zoom: f32,           // kept for backwards compatibility (hardware zoom lives on iPhone)
    pub fill_crop: bool,
    pub aspect_mode: String, // "16:9" | "9:16"
    pub pan_x: i16,          // -50 .. 50 (%)
    pub pan_y: i16,          // -50 .. 50 (%)
    pub brightness: i16,     // 50 .. 160 (%)
    pub contrast: i16,       // 50 .. 160 (%)
    pub saturation: i16,     // 0 .. 180 (%)
    pub warmth: i16,         // -30 .. 30
    pub gamma: i16,          // 60 .. 180 (%) — low-light lift / exposure
    pub sharpen: i16,        // 0 .. 100
    pub vignette: i16,       // 0 .. 100
    pub portrait_blur: i16,  // 0 .. 100 (100% local soft edge portrait blur)
    pub grid_overlay: bool,  // Rule of Thirds + crosshair (preview-only, never in vcam/OBS)
    pub use_custom_brb: bool,
    pub preset: String,      // "natural" | "crisp" | "cinematic" | "noir" | "night"
    pub privacy_mode: bool,
    pub freeze_frame: bool,
}

impl Default for StudioEffects {
    fn default() -> Self {
        Self {
            mirror: false,
            rotation: 0,
            zoom: 1.0,
            fill_crop: true,
            aspect_mode: "16:9".to_string(),
            pan_x: 0,
            pan_y: 0,
            brightness: 100,
            contrast: 100,
            saturation: 100,
            warmth: 0,
            gamma: 100,
            sharpen: 0,
            vignette: 0,
            portrait_blur: 0,
            grid_overlay: false,
            use_custom_brb: false,
            preset: "natural".to_string(),
            privacy_mode: false,
            freeze_frame: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedFxPreset {
    pub name: String,
    pub effects: StudioEffects,
}

/// Remembered iPhone trusted for 1-tap PWA reconnection (stores only SHA-256 hash of token).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedDevice {
    pub id: String,
    pub label: String,
    pub token_hash: String,
    pub created_at: String,
}

pub fn hash_trusted_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Non-secret user preferences persisted locally (never stores raw tokens, SDP, or private keys).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub https_port: u16,
    pub setup_http_port: u16,
    pub preferred_ip: Option<String>,
    pub default_quality: VideoQuality,
    pub default_fps: FpsMode,
    pub target_bitrate_mbps: u8,
    pub preferred_codec: String, // "auto" | "h264" | "vp8" | "vp9"
    pub default_facing: CameraFacing,
    pub auto_start_server: bool,
    pub pause_desktop_preview_when_obs_active: bool,
    pub virtual_camera_enabled: bool,
    pub minimize_to_tray: bool,
    pub launch_at_startup: bool,
    pub onboarding_completed: bool,
    pub language: String,
    pub theme: String,
    pub effects: StudioEffects,
    pub saved_presets: Vec<SavedFxPreset>,
    pub trusted_devices: Vec<TrustedDevice>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            https_port: 8443,
            setup_http_port: 8080,
            preferred_ip: None,
            default_quality: VideoQuality::P1080,
            default_fps: FpsMode::Fps30,
            target_bitrate_mbps: 8,
            preferred_codec: "auto".to_string(),
            default_facing: CameraFacing::Rear,
            auto_start_server: true,
            pause_desktop_preview_when_obs_active: false,
            virtual_camera_enabled: true,
            minimize_to_tray: true,
            launch_at_startup: false,
            onboarding_completed: false,
            language: "pl".to_string(),
            theme: "graphite".to_string(),
            effects: StudioEffects::default(),
            saved_presets: Vec::new(),
            trusted_devices: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn data_dir() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("PhoneCam");
        }
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".phonecam-data")
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    pub fn certs_dir() -> PathBuf {
        Self::data_dir().join("certs")
    }

    pub fn custom_brb_image_path() -> PathBuf {
        Self::data_dir().join("brb-custom.png")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), std::io::Error> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, body)
    }
}

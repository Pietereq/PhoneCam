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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    pub privacy: String,  // e.g. "Ctrl+Alt+P" or "F9" (empty = disabled)
    pub freeze: String,   // e.g. "Ctrl+Alt+F"
    pub snapshot: String, // e.g. "Ctrl+Alt+S"
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            privacy: "Ctrl+Alt+P".to_string(),
            freeze: "Ctrl+Alt+F".to_string(),
            snapshot: "Ctrl+Alt+S".to_string(),
        }
    }
}

/// Parses a human-readable keybind string (e.g. "Ctrl+Alt+P", "Shift+F9", "F10", "Numpad1")
/// into Win32 `(fsModifiers, vk)` ready for `RegisterHotKey`. Returns `None` if empty or invalid.
pub fn parse_hotkey_win32(spec: &str) -> Option<(u32, u32)> {
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_WIN: u32 = 0x0008;
    const MOD_NOREPEAT: u32 = 0x4000;

    let clean = spec.trim();
    if clean.is_empty() {
        return None;
    }

    let mut mods = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;

    for raw_part in clean.split('+') {
        let p = raw_part.trim();
        if p.is_empty() {
            continue;
        }
        let upper = p.to_ascii_uppercase();
        match upper.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "META" | "SUPER" => mods |= MOD_WIN,
            _ => {
                vk = match upper.as_str() {
                    "SPACE" => Some(0x20),
                    "ENTER" | "RETURN" => Some(0x0D),
                    "TAB" => Some(0x09),
                    "BACKSPACE" => Some(0x08),
                    "INSERT" | "INS" => Some(0x2D),
                    "DELETE" | "DEL" => Some(0x2E),
                    "HOME" => Some(0x24),
                    "END" => Some(0x23),
                    "PAGEUP" | "PGUP" => Some(0x21),
                    "PAGEDOWN" | "PGDN" => Some(0x22),
                    "PAUSE" => Some(0x13),
                    "SCROLLLOCK" => Some(0x91),
                    "UP" | "ARROWUP" => Some(0x26),
                    "DOWN" | "ARROWDOWN" => Some(0x28),
                    "LEFT" | "ARROWLEFT" => Some(0x25),
                    "RIGHT" | "ARROWRIGHT" => Some(0x27),
                    "NUMPAD0" | "NUM0" => Some(0x60),
                    "NUMPAD1" | "NUM1" => Some(0x61),
                    "NUMPAD2" | "NUM2" => Some(0x62),
                    "NUMPAD3" | "NUM3" => Some(0x63),
                    "NUMPAD4" | "NUM4" => Some(0x64),
                    "NUMPAD5" | "NUM5" => Some(0x65),
                    "NUMPAD6" | "NUM6" => Some(0x66),
                    "NUMPAD7" | "NUM7" => Some(0x67),
                    "NUMPAD8" | "NUM8" => Some(0x68),
                    "NUMPAD9" | "NUM9" => Some(0x69),
                    "NUMPADMULTIPLY" | "NUM*" => Some(0x6A),
                    "NUMPADADD" | "NUM+" => Some(0x6B),
                    "NUMPADSUBTRACT" | "NUM-" => Some(0x6D),
                    "NUMPADDECIMAL" | "NUM." => Some(0x6E),
                    "NUMPADDIVIDE" | "NUM/" => Some(0x6F),
                    "-" | "MINUS" => Some(0xBD),
                    "=" | "EQUAL" => Some(0xBB),
                    "[" | "BRACKETLEFT" => Some(0xDB),
                    "]" | "BRACKETRIGHT" => Some(0xDD),
                    ";" | "SEMICOLON" => Some(0xBA),
                    "'" | "QUOTE" => Some(0xDE),
                    "," | "COMMA" => Some(0xBC),
                    "." | "PERIOD" => Some(0xBE),
                    "/" | "SLASH" => Some(0xBF),
                    "\\" | "BACKSLASH" => Some(0xDC),
                    "`" | "BACKQUOTE" => Some(0xC0),
                    s if s.starts_with('F') && s.len() <= 3 => {
                        let num: u32 = s[1..].parse().ok()?;
                        if (1..=24).contains(&num) {
                            Some(0x6F + num)
                        } else {
                            None
                        }
                    }
                    s if s.len() == 1 => {
                        let ch = s.as_bytes()[0];
                        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
                            Some(ch as u32)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
            }
        }
    }

    vk.map(|code| (mods, code))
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
    pub hotkeys: HotkeyConfig,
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
            hotkeys: HotkeyConfig::default(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_custom_win32_hotkeys() {
        assert_eq!(parse_hotkey_win32("Ctrl+Alt+P"), Some((0x4003, b'P' as u32)));
        assert_eq!(parse_hotkey_win32("Shift+F9"), Some((0x4004, 0x78)));
        assert_eq!(parse_hotkey_win32("F10"), Some((0x4000, 0x79)));
        assert_eq!(parse_hotkey_win32("Numpad1"), Some((0x4000, 0x61)));
        assert_eq!(parse_hotkey_win32(""), None);
        assert_eq!(parse_hotkey_win32("Ctrl+Shift"), None);
    }
}

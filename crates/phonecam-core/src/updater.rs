use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub const GITHUB_REPO: &str = "Pietereq/PhoneCam";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateStatus {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub installer_download_url: Option<String>,
    pub installer_filename: Option<String>,
    pub sha256_sums_url: Option<String>,
    pub release_notes: Option<String>,
    pub checked: bool,
    pub error: Option<String>,
}

impl Default for UpdateStatus {
    fn default() -> Self {
        Self {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: None,
            update_available: false,
            release_url: format!("https://github.com/{GITHUB_REPO}/releases"),
            installer_download_url: None,
            installer_filename: None,
            sha256_sums_url: None,
            release_notes: None,
            checked: false,
            error: None,
        }
    }
}

pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split('-').next().unwrap_or(clean);
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

pub fn lookup_sha256_in_sums(sums_text: &str, filename: &str) -> Option<String> {
    let clean_text = sums_text.trim_start_matches('\u{FEFF}');
    for line in clean_text.lines() {
        let trimmed = line.trim().trim_start_matches('\u{FEFF}');
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?.trim_start_matches('\u{FEFF}');
        let name = parts.next()?.trim_start_matches('*');
        if name.eq_ignore_ascii_case(filename)
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_lowercase());
        }
    }
    None
}

/// Queries GitHub Releases API for the latest PhoneCam release without blocking LAN streaming.
pub fn check_github_update() -> UpdateStatus {
    let mut status = UpdateStatus::default();
    let ps = format!(
        r#"
$ProgressPreference = 'SilentlyContinue'
try {{
  $rel = Invoke-RestMethod -Uri 'https://api.github.com/repos/{GITHUB_REPO}/releases/latest' -Headers @{{ 'User-Agent' = 'PhoneCam-Updater/{CURRENT_VERSION}'; 'Accept' = 'application/vnd.github+json' }} -TimeoutSec 6 -ErrorAction Stop
  $setupAsset = $rel.assets | Where-Object {{ $_.name -like '*Setup*.exe' }} | Select-Object -First 1
  if (-not $setupAsset) {{ $setupAsset = $rel.assets | Where-Object {{ $_.name -like '*.exe' }} | Select-Object -First 1 }}
  $sumsAsset = $rel.assets | Where-Object {{ $_.name -ieq 'SHA256SUMS.txt' }} | Select-Object -First 1
  @{{
    ok = $true
    tag = [string]$rel.tag_name
    html_url = [string]$rel.html_url
    download_url = if ($setupAsset) {{ [string]$setupAsset.browser_download_url }} else {{ '' }}
    download_name = if ($setupAsset) {{ [string]$setupAsset.name }} else {{ '' }}
    sums_url = if ($sumsAsset) {{ [string]$sumsAsset.browser_download_url }} else {{ '' }}
    body = if ($rel.body) {{ ([string]$rel.body).Substring(0, [Math]::Min(([string]$rel.body).Length, 500)) }} else {{ '' }}
  }} | ConvertTo-Json -Compress
}} catch {{
  @{{ ok = $false; err = $_.Exception.Message }} | ConvertTo-Json -Compress
}}
"#
    );

    #[derive(Deserialize)]
    struct RawResp {
        ok: bool,
        #[serde(default)]
        tag: String,
        #[serde(default)]
        html_url: String,
        #[serde(default)]
        download_url: String,
        #[serde(default)]
        download_name: String,
        #[serde(default)]
        sums_url: String,
        #[serde(default)]
        body: String,
        #[serde(default)]
        err: String,
    }

    let raw = crate::network::run_hidden_powershell_public(&ps);
    status.checked = true;
    match raw.ok().and_then(|s| serde_json::from_str::<RawResp>(&s).ok()) {
        Some(r) if r.ok => {
            let clean_tag = r.tag.trim_start_matches(['v', 'V']).to_string();
            status.update_available = is_newer_version(CURRENT_VERSION, &clean_tag);
            status.latest_version = Some(clean_tag);
            if !r.html_url.is_empty() {
                status.release_url = r.html_url;
            }
            if !r.download_url.is_empty() {
                status.installer_download_url = Some(r.download_url);
            }
            if !r.download_name.is_empty() {
                status.installer_filename = Some(r.download_name);
            }
            if !r.sums_url.is_empty() {
                status.sha256_sums_url = Some(r.sums_url);
            }
            if !r.body.trim().is_empty() {
                status.release_notes = Some(r.body);
            }
        }
        Some(r) => {
            status.error = Some(r.err);
        }
        None => {
            status.error = Some("Brak połączenia z GitHub (aplikacja działa w pełni offline w LAN).".to_string());
        }
    }
    status
}

/// Downloads the official GitHub Release installer from Pietereq/PhoneCam, verifies its SHA-256 checksum
/// against `SHA256SUMS.txt` when published, and launches it.
pub fn download_and_launch_installer(status: &UpdateStatus) -> Result<String, String> {
    let download_url = status
        .installer_download_url
        .as_deref()
        .ok_or_else(|| "Brak pliku instalatora w wydaniu GitHub.".to_string())?;
    let expected_prefix = format!("https://github.com/{GITHUB_REPO}/releases/download/");
    if !download_url.starts_with(&expected_prefix) || !download_url.ends_with(".exe") {
        return Err("Odrzucono nieoficjalny adres pobierania aktualizacji.".to_string());
    }

    let out_path = std::env::temp_dir().join("PhoneCam-Setup-Update.exe");
    let safe_url = download_url.replace('\'', "''");
    let safe_out = out_path.display().to_string().replace('\'', "''");

    let ps = format!(
        "$ProgressPreference = 'SilentlyContinue'; Invoke-WebRequest -Uri '{safe_url}' -OutFile '{safe_out}' -UseBasicParsing -TimeoutSec 90 -ErrorAction Stop"
    );
    crate::network::run_hidden_powershell_public(&ps)
        .map_err(|e| format!("Błąd pobierania instalatora aktualizacji: {e}"))?;

    // Verify SHA-256 integrity against SHA256SUMS.txt if present on the Release
    if let (Some(sums_url), Some(filename)) = (&status.sha256_sums_url, &status.installer_filename) {
        if sums_url.starts_with(&expected_prefix) {
            let sums_path = std::env::temp_dir().join("PhoneCam-SHA256SUMS.txt");
            let safe_sums = sums_url.replace('\'', "''");
            let safe_sums_out = sums_path.display().to_string().replace('\'', "''");
            let sums_ps = format!(
                "$ProgressPreference = 'SilentlyContinue'; Invoke-WebRequest -Uri '{safe_sums}' -OutFile '{safe_sums_out}' -UseBasicParsing -TimeoutSec 20 -ErrorAction Stop"
            );
            crate::network::run_hidden_powershell_public(&sums_ps)
                .map_err(|e| format!("Nie udało się pobrać SHA256SUMS.txt do weryfikacji: {e}"))?;
            let sums_text = fs::read_to_string(&sums_path)
                .map_err(|e| format!("Nie można odczytać SHA256SUMS.txt: {e}"))?;
            let _ = fs::remove_file(&sums_path);
            let expected_hash = lookup_sha256_in_sums(&sums_text, filename)
                .ok_or_else(|| format!("Brak wpisu SHA-256 dla {filename} w SHA256SUMS.txt."))?;
            let bytes = fs::read(&out_path)
                .map_err(|e| format!("Nie można odczytać pobranego instalatora: {e}"))?;
            let actual_hash = hex::encode(Sha256::digest(&bytes));
            if actual_hash != expected_hash {
                let _ = fs::remove_file(&out_path);
                return Err(format!(
                    "Weryfikacja SHA-256 nie powiodła się! Oczekiwano {expected_hash}, otrzymano {actual_hash}. Plik został usunięty."
                ));
            }
        }
    }

    Command::new(&out_path)
        .spawn()
        .map_err(|e| format!("Nie udało się uruchomić instalatora aktualizacji: {e}"))?;

    Ok(out_path.display().to_string())
}

pub fn open_url_in_browser(url: &str) -> Result<(), String> {
    if !url.starts_with("https://github.com/") {
        return Err("Nieprawidłowy adres URL.".to_string());
    }
    let mut cmd = Command::new("cmd.exe");
    cmd.args(["/C", "start", "", url]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Nie udało się otworzyć przeglądarki: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_correctly() {
        assert!(is_newer_version("0.3.0", "1.0.0"));
        assert!(is_newer_version("1.0.0", "v1.0.1"));
        assert!(!is_newer_version("1.0.0", "1.0.0"));
        assert!(!is_newer_version("1.0.0", "0.9.9"));
    }

    #[test]
    fn verifies_sha256_sums_line_parsing() {
        let sample = "\u{FEFF}".to_string()
            + &"a".repeat(64)
            + "  PhoneCam-Setup-1.0.0.exe\r\n"
            + &"b".repeat(64)
            + " *PhoneCam-1.0.0-portable.exe\n";
        assert_eq!(
            lookup_sha256_in_sums(&sample, "PhoneCam-Setup-1.0.0.exe"),
            Some("a".repeat(64))
        );
        assert_eq!(
            lookup_sha256_in_sums(&sample, "PhoneCam-1.0.0-portable.exe"),
            Some("b".repeat(64))
        );
        assert_eq!(lookup_sha256_in_sums(&sample, "missing.exe"), None);
    }
}

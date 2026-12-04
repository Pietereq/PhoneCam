use serde::{Deserialize, Serialize};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub const FIREWALL_RULE_NAME: &str = "PhoneCam LAN Server (TCP)";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterfaceInfo {
    pub alias: String,
    pub ip: String,
    pub prefix_length: u8,
    #[serde(default)]
    pub is_usb_tethering: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkProfileInfo {
    pub name: String,
    pub interface_alias: String,
    pub interface_index: u32,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallStatus {
    pub rule_present: bool,
    pub rule_enabled: bool,
    pub profile: String,
    pub ports: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemNetworkSnapshot {
    pub hostname: String,
    pub mdns_host: String,
    pub interfaces: Vec<NetworkInterfaceInfo>,
    pub profiles: Vec<NetworkProfileInfo>,
    pub firewall: FirewallStatus,
    pub mdns_allowed: bool,
    pub warnings: Vec<String>,
}

fn hidden_powershell(script: &str) -> Result<String, String> {
    let utf8_script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {script}"
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &utf8_script]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("Nie udało się uruchomić PowerShell: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("PowerShell zakończył się kodem {}", out.status)
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn get_hostname() -> String {
    if let Ok(name) = std::env::var("COMPUTERNAME") {
        if !name.trim().is_empty() {
            return name.trim().to_string();
        }
    }
    if let Ok(out) = hidden_powershell("[System.Net.Dns]::GetHostName()") {
        if !out.is_empty() {
            return out;
        }
    }
    "localhost".to_string()
}

pub fn detect_lan_interfaces() -> Vec<NetworkInterfaceInfo> {
    let ps = r#"
$items = @(Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
  Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' -and $_.PrefixOrigin -ne 'WellKnown' } |
  ForEach-Object {
    $ad = Get-NetAdapter -InterfaceIndex $_.InterfaceIndex -ErrorAction SilentlyContinue
    $desc = if ($ad) { "$($ad.InterfaceDescription) $($ad.Name)" } else { "$($_.InterfaceAlias)" }
    $isUsb = ($desc -match 'Apple Mobile Device|iPhone|USB|RNDIS') -or ($_.IPAddress -like '172.20.10.*')
    @{ alias = $_.InterfaceAlias; ip = $_.IPAddress; prefix_length = [int]$_.PrefixLength; is_usb_tethering = [bool]$isUsb }
  })
if ($items.Count -eq 0) { '[]' } else { ConvertTo-Json -InputObject $items -Compress }
"#;
    match hidden_powershell(ps) {
        Ok(json) if !json.is_empty() => serde_json::from_str(&json).unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub fn inspect_windows_network(https_port: u16, setup_port: u16) -> SystemNetworkSnapshot {
    let hostname = get_hostname();
    let mdns_host = format!("{hostname}.local");
    let interfaces = detect_lan_interfaces();

    let ps = format!(
        r#"
$profiles = @(Get-NetConnectionProfile -ErrorAction SilentlyContinue |
  Where-Object {{ $_.IPv4Connectivity -ne 'Disconnected' }} |
  ForEach-Object {{ @{{ name = $_.Name; interface_alias = $_.InterfaceAlias; interface_index = [int]$_.InterfaceIndex; category = $_.NetworkCategory.ToString() }} }})
$rules = @(Get-NetFirewallRule -DisplayName '*PhoneCam*' -ErrorAction SilentlyContinue)
$activeRule = $rules | Where-Object {{ $_.Enabled.ToString() -eq 'True' }} | Select-Object -First 1
$anyRule = $rules | Select-Object -First 1
$ruleObj = if ($activeRule) {{
  @{{ rule_present = $true; rule_enabled = $true; profile = $activeRule.Profile.ToString(); ports = '{https_port},{setup_port}' }}
}} elseif ($anyRule) {{
  @{{ rule_present = $true; rule_enabled = $false; profile = $anyRule.Profile.ToString(); ports = '{https_port},{setup_port}' }}
}} else {{
  @{{ rule_present = $false; rule_enabled = $false; profile = 'None'; ports = '{https_port},{setup_port}' }}
}}
$mdns = @(Get-NetFirewallRule -DisplayName '*mDNS*' -ErrorAction SilentlyContinue | Where-Object {{ $_.Direction.ToString() -eq 'Inbound' -and $_.Enabled.ToString() -eq 'True' }})
@{{ profiles = $profiles; firewall = $ruleObj; mdns_allowed = ($mdns.Count -gt 0) }} | ConvertTo-Json -Depth 4 -Compress
"#
    );

    #[derive(Deserialize)]
    struct RawInspect {
        #[serde(default)]
        profiles: Vec<NetworkProfileInfo>,
        firewall: FirewallStatus,
        #[serde(default)]
        mdns_allowed: bool,
    }

    let parsed = hidden_powershell(&ps)
        .ok()
        .and_then(|raw| serde_json::from_str::<RawInspect>(&raw).ok());

    let (profiles, firewall, mdns_allowed) = match parsed {
        Some(p) => (p.profiles, p.firewall, p.mdns_allowed),
        None => (
            Vec::new(),
            FirewallStatus {
                rule_present: false,
                rule_enabled: false,
                profile: "Unknown".to_string(),
                ports: format!("{https_port},{setup_port}"),
            },
            false,
        ),
    };

    let mut warnings = Vec::new();
    for prof in &profiles {
        if prof.category.eq_ignore_ascii_case("Public") {
            warnings.push(format!(
                "Profil sieci \"{}\" to Public — Windows może blokować połączenie z iPhone'a. Przełącz na sieć prywatną.",
                prof.interface_alias
            ));
        }
    }
    if !firewall.rule_enabled {
        warnings.push(format!(
            "Zapora Windows nie ma aktywnej reguły PhoneCam dla portów TCP {https_port}/{setup_port}."
        ));
    }
    if interfaces.is_empty() {
        warnings.push("Nie wykryto aktywnego interfejsu sieci lokalnej IPv4.".to_string());
    }

    SystemNetworkSnapshot {
        hostname,
        mdns_host,
        interfaces,
        profiles,
        firewall,
        mdns_allowed,
        warnings,
    }
}

/// Invokes a standard Windows UAC elevation prompt to execute a vetted local PowerShell network command.
fn run_elevated_powershell(elevated_cmd: &str) -> Result<(), String> {
    let encoded_arg = elevated_cmd.replace('\'', "''");
    let launcher = format!(
        "$p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile','-NonInteractive','-Command','{encoded_arg}'); if ($p.ExitCode -ne 0) {{ exit $p.ExitCode }}"
    );
    hidden_powershell(&launcher).map(|_| ())
}

pub(crate) fn run_hidden_powershell_public(script: &str) -> Result<String, String> {
    hidden_powershell(script)
}

pub(crate) fn run_elevated_powershell_public(elevated_cmd: &str) -> Result<(), String> {
    run_elevated_powershell(elevated_cmd)
}

/// Checks if PhoneCam is configured to launch automatically with Windows (HKCU Run key).
pub fn is_windows_startup_enabled() -> bool {
    let ps = "if (Get-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'PhoneCam' -ErrorAction SilentlyContinue) { 'true' } else { 'false' }";
    hidden_powershell(ps)
        .map(|s| s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Enables or disables automatic launch with Windows (HKCU Run key, no UAC required).
pub fn set_windows_startup(enable: bool) -> Result<(), String> {
    let ps = if enable {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Nie udało się ustalić ścieżki PhoneCam.exe: {e}"))?;
        let exe_str = exe.display().to_string().replace('\'', "''");
        format!(
            "Set-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'PhoneCam' -Value '\"{exe_str}\" --minimized' -ErrorAction Stop"
        )
    } else {
        "Remove-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'PhoneCam' -ErrorAction SilentlyContinue".to_string()
    };
    hidden_powershell(&ps).map(|_| ())
}

/// Opens Windows 11 Ethernet / Network Settings page directly.
pub fn open_windows_ethernet_settings() -> Result<(), String> {
    let mut cmd = Command::new("cmd.exe");
    cmd.args(["/C", "start", "", "ms-settings:network-ethernet"]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Nie udało się otworzyć Ustawień sieci Windows: {e}"))
}

/// Switches all active Public LAN interfaces to Private AND creates the LocalSubnet Firewall rule in one UAC prompt.
pub fn quick_fix_private_and_firewall(https_port: u16, setup_port: u16) -> Result<(), String> {
    let cmd = format!(
        "Get-NetConnectionProfile | Where-Object {{ $_.IPv4Connectivity -ne 'Disconnected' -and $_.NetworkCategory.ToString() -eq 'Public' }} | ForEach-Object {{ Set-NetConnectionProfile -InterfaceIndex $_.InterfaceIndex -NetworkCategory Private -ErrorAction Stop }}; Get-NetFirewallRule -DisplayName '{FIREWALL_RULE_NAME}' -ErrorAction SilentlyContinue | Remove-NetFirewallRule; New-NetFirewallRule -DisplayName '{FIREWALL_RULE_NAME}' -Direction Inbound -Protocol TCP -LocalPort {https_port},{setup_port} -RemoteAddress LocalSubnet -Profile Private -Action Allow -ErrorAction Stop | Out-Null"
    );
    run_elevated_powershell(&cmd)
}

/// Switches a Windows network interface between Private and Public via standard UAC prompt.
pub fn set_network_profile_category(interface_index: u32, private: bool) -> Result<(), String> {
    let cat = if private { "Private" } else { "Public" };
    let cmd = format!(
        "Set-NetConnectionProfile -InterfaceIndex {interface_index} -NetworkCategory {cat} -ErrorAction Stop"
    );
    run_elevated_powershell(&cmd)
}

/// Enables or disables (removes) the PhoneCam Windows Firewall inbound rule (LocalSubnet only) via standard UAC prompt.
pub fn apply_firewall_rule(
    enable: bool,
    https_port: u16,
    setup_port: u16,
    allow_public_profile: bool,
) -> Result<(), String> {
    let cmd = if enable {
        let profile = if allow_public_profile {
            "Private,Public"
        } else {
            "Private"
        };
        format!(
            "Get-NetFirewallRule -DisplayName '*PhoneCam*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule; New-NetFirewallRule -DisplayName '{FIREWALL_RULE_NAME}' -Direction Inbound -Protocol TCP -LocalPort {https_port},{setup_port} -RemoteAddress LocalSubnet -Profile {profile} -Action Allow -ErrorAction Stop | Out-Null"
        )
    } else {
        "Get-NetFirewallRule -DisplayName '*PhoneCam*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule".to_string()
    };
    run_elevated_powershell(&cmd)
}

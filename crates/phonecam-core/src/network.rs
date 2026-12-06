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
    #[serde(default)]
    pub has_default_gateway: bool,
    #[serde(default)]
    pub is_virtual: bool,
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
    #[serde(default)]
    pub third_party_firewalls: Vec<String>,
    #[serde(default)]
    pub active_vpn_adapters: Vec<String>,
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

pub fn rank_interfaces(mut list: Vec<NetworkInterfaceInfo>) -> Vec<NetworkInterfaceInfo> {
    fn score(i: &NetworkInterfaceInfo) -> i32 {
        let mut s = 0;
        if i.is_virtual {
            s -= 1000;
        }
        if i.has_default_gateway && !i.is_virtual {
            s += 1000;
        }
        if i.is_usb_tethering {
            s += 300;
        }
        if i.ip.starts_with("192.168.") {
            s += 150;
        } else if i.ip.starts_with("10.") || i.ip.starts_with("172.") {
            s += 100;
        }
        // Common VM / VPN subnets even if adapter description was generic
        if i.ip.starts_with("192.168.56.")
            || i.ip.starts_with("192.168.137.")
            || i.ip.starts_with("26.")
            || i.ip.starts_with("100.64.")
        {
            s -= 600;
        }
        s
    }
    list.sort_by(|a, b| score(b).cmp(&score(a)).then_with(|| a.alias.cmp(&b.alias)));
    list
}

pub fn detect_lan_interfaces() -> Vec<NetworkInterfaceInfo> {
    let ps = r#"
$gwIndices = @(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -AddressFamily IPv4 -ErrorAction SilentlyContinue | Select-Object -ExpandProperty InterfaceIndex -Unique)
$items = @(Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
  Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' -and $_.PrefixOrigin -ne 'WellKnown' } |
  ForEach-Object {
    $ad = Get-NetAdapter -InterfaceIndex $_.InterfaceIndex -ErrorAction SilentlyContinue
    $desc = if ($ad) { "$($ad.InterfaceDescription) $($ad.Name)" } else { "$($_.InterfaceAlias)" }
    $statusOk = (-not $ad) -or ($ad.Status.ToString() -eq 'Up')
    if (-not $statusOk) { return }
    $isUsb = ($desc -match 'Apple Mobile Device|iPhone|RNDIS') -or ($_.IPAddress -like '172.20.10.*')
    $isVirt = (-not $isUsb) -and (($desc -match 'vEthernet|WSL|Hyper-V|VMware|VMnet|VirtualBox|Host-Only|Tailscale|ZeroTier|Hamachi|Radmin|WireGuard|TAP-Windows|OpenVPN|NordLynx|ProtonVPN|Mullvad|Docker|Bluetooth|Loopback|Virtual|Npcap|Wintun') -or ($_.IPAddress -like '192.168.56.*') -or ($_.IPAddress -like '26.*'))
    $hasGw = $gwIndices -contains $_.InterfaceIndex
    @{ alias = $_.InterfaceAlias; ip = $_.IPAddress; prefix_length = [int]$_.PrefixLength; is_usb_tethering = [bool]$isUsb; has_default_gateway = [bool]$hasGw; is_virtual = [bool]$isVirt }
  })
if ($items.Count -eq 0) { '[]' } else { ConvertTo-Json -InputObject $items -Compress }
"#;
    match hidden_powershell(ps) {
        Ok(json) if !json.is_empty() => {
            let parsed: Vec<NetworkInterfaceInfo> = serde_json::from_str(&json).unwrap_or_default();
            rank_interfaces(parsed)
        }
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
$fwProds = @(Get-CimInstance -Namespace root/SecurityCenter2 -ClassName FirewallProduct -ErrorAction SilentlyContinue | ForEach-Object {{ [string]$_.displayName }} | Where-Object {{ $_ -and ($_ -notmatch 'Windows Defender') }} | Select-Object -Unique)
@{{ profiles = $profiles; firewall = $ruleObj; mdns_allowed = ($mdns.Count -gt 0); third_party_firewalls = $fwProds }} | ConvertTo-Json -Depth 4 -Compress
"#
    );

    #[derive(Deserialize)]
    struct RawInspect {
        #[serde(default)]
        profiles: Vec<NetworkProfileInfo>,
        firewall: FirewallStatus,
        #[serde(default)]
        mdns_allowed: bool,
        #[serde(default)]
        third_party_firewalls: Vec<String>,
    }

    let parsed = hidden_powershell(&ps)
        .ok()
        .and_then(|raw| serde_json::from_str::<RawInspect>(&raw).ok());

    let (profiles, firewall, mdns_allowed, third_party_firewalls) = match parsed {
        Some(p) => (p.profiles, p.firewall, p.mdns_allowed, p.third_party_firewalls),
        None => (
            Vec::new(),
            FirewallStatus {
                rule_present: false,
                rule_enabled: false,
                profile: "Unknown".to_string(),
                ports: format!("{https_port},{setup_port}"),
            },
            false,
            Vec::new(),
        ),
    };

    let active_vpn_adapters: Vec<String> = interfaces
        .iter()
        .filter(|i| i.is_virtual)
        .map(|i| format!("{} ({})", i.alias, i.ip))
        .collect();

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
    if !third_party_firewalls.is_empty() {
        warnings.push(format!(
            "Wykryto zewnętrzny firewall: {} — upewnij się, że nie blokuje portów TCP {}/{} i UDP w sieci LAN.",
            third_party_firewalls.join(", "),
            https_port,
            setup_port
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
        third_party_firewalls,
        active_vpn_adapters,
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

/// Detects which Chromium app-mode browser is available on this Windows machine (for diagnostics).
pub fn detect_app_browser_name() -> Option<String> {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let mut checks: Vec<(&str, std::path::PathBuf)> = vec![
        ("Microsoft Edge", std::path::PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")),
        ("Microsoft Edge", std::path::PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe")),
        ("Google Chrome", std::path::PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe")),
        ("Google Chrome", std::path::PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe")),
        ("Brave", std::path::PathBuf::from(r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe")),
        ("Brave", std::path::PathBuf::from(r"C:\Program Files (x86)\BraveSoftware\Brave-Browser\Application\brave.exe")),
        ("Vivaldi", std::path::PathBuf::from(r"C:\Program Files\Vivaldi\Application\vivaldi.exe")),
    ];
    if !local.is_empty() {
        let lb = std::path::PathBuf::from(&local);
        checks.push(("Microsoft Edge (User)", lb.join(r"Microsoft\Edge\Application\msedge.exe")));
        checks.push(("Google Chrome (User)", lb.join(r"Google\Chrome\Application\chrome.exe")));
        checks.push(("Brave (User)", lb.join(r"BraveSoftware\Brave-Browser\Application\brave.exe")));
        checks.push(("Vivaldi (User)", lb.join(r"Vivaldi\Application\vivaldi.exe")));
        checks.push(("Opera GX", lb.join(r"Programs\Opera GX\opera.exe")));
        checks.push(("Opera", lb.join(r"Programs\Opera\opera.exe")));
    }
    for (name, p) in checks {
        if p.exists() {
            return Some(name.to_string());
        }
    }
    for base in [
        r"C:\Program Files (x86)\Microsoft\EdgeCore",
        r"C:\Program Files\Microsoft\EdgeCore",
    ] {
        if let Ok(entries) = std::fs::read_dir(base) {
            if entries.flatten().any(|e| e.path().join("msedge.exe").exists()) {
                return Some("Microsoft EdgeCore".to_string());
            }
        }
    }
    None
}

const PRIVATE_LAN_RANGES: &str = "LocalSubnet,192.168.0.0/16,10.0.0.0/8,172.16.0.0/12";

/// Switches active Public LAN profiles to Private (best-effort, never aborting on virtual adapters)
/// AND creates TCP (8443,8080), WebRTC LAN UDP, and PhoneCam.exe program Firewall rules for all private RFC1918 LANs
/// (supports dual-router / Wi-Fi Mesh setups like 192.168.0.x <-> 192.168.1.x while blocking public internet).
pub fn quick_fix_private_and_firewall(https_port: u16, setup_port: u16) -> Result<(), String> {
    let exe_rule = std::env::current_exe()
        .ok()
        .map(|p| {
            let s = p.display().to_string().replace('\'', "''");
            format!(
                "; New-NetFirewallRule -DisplayName 'PhoneCam App (LAN)' -Direction Inbound -Program '{s}' -RemoteAddress {PRIVATE_LAN_RANGES} -Profile Private,Public -Action Allow -ErrorAction SilentlyContinue | Out-Null"
            )
        })
        .unwrap_or_default();
    let cmd = format!(
        "Get-NetConnectionProfile -ErrorAction SilentlyContinue | Where-Object {{ $_.IPv4Connectivity -ne 'Disconnected' -and $_.NetworkCategory.ToString() -eq 'Public' }} | ForEach-Object {{ Set-NetConnectionProfile -InterfaceIndex $_.InterfaceIndex -NetworkCategory Private -ErrorAction SilentlyContinue }}; Get-NetFirewallRule -DisplayName '*PhoneCam*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule; New-NetFirewallRule -DisplayName '{FIREWALL_RULE_NAME}' -Direction Inbound -Protocol TCP -LocalPort {https_port},{setup_port} -RemoteAddress {PRIVATE_LAN_RANGES} -Profile Private,Public -Action Allow -ErrorAction Stop | Out-Null; New-NetFirewallRule -DisplayName 'PhoneCam LAN WebRTC (UDP)' -Direction Inbound -Protocol UDP -RemoteAddress {PRIVATE_LAN_RANGES} -Profile Private,Public -Action Allow -ErrorAction SilentlyContinue | Out-Null{exe_rule}"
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

/// Enables or disables (removes) the PhoneCam Windows Firewall inbound rules (RFC1918 private LANs only) via standard UAC prompt.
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
        let exe_rule = std::env::current_exe()
            .ok()
            .map(|p| {
                let s = p.display().to_string().replace('\'', "''");
                format!(
                    "; New-NetFirewallRule -DisplayName 'PhoneCam App (LAN)' -Direction Inbound -Program '{s}' -RemoteAddress {PRIVATE_LAN_RANGES} -Profile {profile} -Action Allow -ErrorAction SilentlyContinue | Out-Null"
                )
            })
            .unwrap_or_default();
        format!(
            "Get-NetFirewallRule -DisplayName '*PhoneCam*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule; New-NetFirewallRule -DisplayName '{FIREWALL_RULE_NAME}' -Direction Inbound -Protocol TCP -LocalPort {https_port},{setup_port} -RemoteAddress {PRIVATE_LAN_RANGES} -Profile {profile} -Action Allow -ErrorAction Stop | Out-Null; New-NetFirewallRule -DisplayName 'PhoneCam LAN WebRTC (UDP)' -Direction Inbound -Protocol UDP -RemoteAddress {PRIVATE_LAN_RANGES} -Profile {profile} -Action Allow -ErrorAction SilentlyContinue | Out-Null{exe_rule}"
        )
    } else {
        "Get-NetFirewallRule -DisplayName '*PhoneCam*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule".to_string()
    };
    run_elevated_powershell(&cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_physical_gateway_lan_above_virtual_and_vpn_adapters() {
        let ranked = rank_interfaces(vec![
            NetworkInterfaceInfo {
                alias: "vEthernet (WSL)".into(),
                ip: "172.24.16.1".into(),
                prefix_length: 20,
                is_usb_tethering: false,
                has_default_gateway: false,
                is_virtual: true,
            },
            NetworkInterfaceInfo {
                alias: "Radmin VPN".into(),
                ip: "26.10.20.30".into(),
                prefix_length: 8,
                is_usb_tethering: false,
                has_default_gateway: false,
                is_virtual: true,
            },
            NetworkInterfaceInfo {
                alias: "Wi-Fi".into(),
                ip: "192.168.1.42".into(),
                prefix_length: 24,
                is_usb_tethering: false,
                has_default_gateway: true,
                is_virtual: false,
            },
        ]);
        assert_eq!(ranked[0].alias, "Wi-Fi");
        assert_eq!(ranked[0].ip, "192.168.1.42");
    }
}

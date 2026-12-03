#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const PHONECAM_EXE_BYTES: &[u8] = include_bytes!("../../../dist/PhoneCam.exe");
const PHONECAM_ICO_BYTES: &[u8] = include_bytes!("../../../assets/PhoneCam.ico");

#[cfg(target_os = "windows")]
mod msgbox {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }

    pub const MB_OK: u32 = 0x0000_0000;
    pub const MB_YESNO: u32 = 0x0000_0004;
    pub const MB_ICONINFORMATION: u32 = 0x0000_0040;
    pub const MB_ICONQUESTION: u32 = 0x0000_0020;
    pub const MB_ICONERROR: u32 = 0x0000_0010;
    pub const IDYES: i32 = 6;

    pub fn show(title: &str, text: &str, flags: u32) -> i32 {
        let t: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let m: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), flags) }
    }
}

fn hidden_ps(script: &str) -> Result<(), String> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

fn install_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Programs").join("PhoneCam")
}

fn stop_running_phonecam() {
    let _ = hidden_ps("Stop-Process -Name 'PhoneCam' -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 350");
}

fn create_shortcuts_and_registry(dir: &Path, exe: &Path, ico: &Path, uninstaller: &Path) -> Result<(), String> {
    let d = dir.display().to_string().replace('\'', "''");
    let e = exe.display().to_string().replace('\'', "''");
    let i = ico.display().to_string().replace('\'', "''");
    let u = uninstaller.display().to_string().replace('\'', "''");
    let size_kb = (PHONECAM_EXE_BYTES.len() / 1024).max(1);

    let ps = format!(
        r#"
$wsh = New-Object -ComObject WScript.Shell
$desktop = [Environment]::GetFolderPath('Desktop')
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'PhoneCam'
New-Item -ItemType Directory -Force -Path $startMenu | Out-Null

foreach ($lnkPath in @((Join-Path $desktop 'PhoneCam.lnk'), (Join-Path $startMenu 'PhoneCam.lnk'))) {{
  $s = $wsh.CreateShortcut($lnkPath)
  $s.TargetPath = '{e}'
  $s.WorkingDirectory = '{d}'
  $s.IconLocation = '{i},0'
  $s.Description = 'PhoneCam — Bezprzewodowa kamera iPhone dla Windows 11'
  $s.Save()
}}

$regPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam'
New-Item -Path $regPath -Force | Out-Null
Set-ItemProperty -Path $regPath -Name 'DisplayName' -Value 'PhoneCam'
Set-ItemProperty -Path $regPath -Name 'DisplayVersion' -Value '{APP_VERSION}'
Set-ItemProperty -Path $regPath -Name 'Publisher' -Value 'Pietereq'
Set-ItemProperty -Path $regPath -Name 'DisplayIcon' -Value '{i}'
Set-ItemProperty -Path $regPath -Name 'InstallLocation' -Value '{d}'
Set-ItemProperty -Path $regPath -Name 'UninstallString' -Value '"{u}" --uninstall'
Set-ItemProperty -Path $regPath -Name 'URLInfoAbout' -Value 'https://github.com/Pietereq/PhoneCam'
Set-ItemProperty -Path $regPath -Name 'EstimatedSize' -Type DWord -Value {size_kb}
Set-ItemProperty -Path $regPath -Name 'NoModify' -Type DWord -Value 1
Set-ItemProperty -Path $regPath -Name 'NoRepair' -Type DWord -Value 1
"#
    );
    hidden_ps(&ps)
}

fn do_install(silent: bool, launch_after: bool) -> Result<(), String> {
    let dir = install_dir();
    if !silent {
        #[cfg(target_os = "windows")]
        {
            let res = msgbox::show(
                &format!("Instalator PhoneCam v{APP_VERSION}"),
                &format!(
                    "Czy zainstalować lub zaktualizować PhoneCam v{APP_VERSION}?\n\n\
                     Folder instalacji:\n{}\n\n\
                     Zostaną utworzone skróty z ikoną na Pulpicie i w Menu Start oraz wpis w Aplikacjach Windows.",
                    dir.display()
                ),
                msgbox::MB_YESNO | msgbox::MB_ICONQUESTION,
            );
            if res != msgbox::IDYES {
                return Ok(());
            }
        }
    }

    stop_running_phonecam();
    fs::create_dir_all(&dir).map_err(|e| format!("Nie można utworzyć katalogu instalacji: {e}"))?;

    let exe_path = dir.join("PhoneCam.exe");
    let ico_path = dir.join("PhoneCam.ico");
    let uninstall_path = dir.join("Uninstall.exe");

    fs::write(&exe_path, PHONECAM_EXE_BYTES)
        .map_err(|e| format!("Nie można zapisać PhoneCam.exe (zamknij otwartą aplikację): {e}"))?;
    fs::write(&ico_path, PHONECAM_ICO_BYTES)
        .map_err(|e| format!("Nie można zapisać PhoneCam.ico: {e}"))?;

    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != uninstall_path {
            let _ = fs::copy(&self_exe, &uninstall_path);
        }
    }

    create_shortcuts_and_registry(&dir, &exe_path, &ico_path, &uninstall_path)?;

    if !silent {
        #[cfg(target_os = "windows")]
        msgbox::show(
            &format!("PhoneCam v{APP_VERSION}"),
            "Instalacja zakończona pomyślnie!\n\nSkrót PhoneCam z ikoną został dodany na Pulpit i do Menu Start. Kliknij OK, aby uruchomić aplikację.",
            msgbox::MB_OK | msgbox::MB_ICONINFORMATION,
        );
    }

    if launch_after {
        let _ = Command::new(&exe_path).current_dir(&dir).spawn();
    }
    Ok(())
}

fn do_uninstall(silent: bool) -> Result<(), String> {
    if !silent {
        #[cfg(target_os = "windows")]
        {
            let res = msgbox::show(
                "Odinstalowywanie PhoneCam",
                "Czy na pewno chcesz odinstalować aplikację PhoneCam?\n(Ustawienia i certyfikaty w %APPDATA%\\PhoneCam pozostaną zachowane).",
                msgbox::MB_YESNO | msgbox::MB_ICONQUESTION,
            );
            if res != msgbox::IDYES {
                return Ok(());
            }
        }
    }

    stop_running_phonecam();
    let dir = install_dir();
    let d = dir.display().to_string().replace('\'', "''");
    let ps = format!(
        r#"
$desktopLnk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'PhoneCam.lnk'
$startDir = Join-Path ([Environment]::GetFolderPath('Programs')) 'PhoneCam'
Remove-Item -Path $desktopLnk -Force -ErrorAction SilentlyContinue
Remove-Item -Path $startDir -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoneCam' -Recurse -Force -ErrorAction SilentlyContinue
Start-Process -FilePath 'cmd.exe' -WindowStyle Hidden -ArgumentList @('/C', 'timeout /t 2 /nobreak >nul & rmdir /s /q "{d}"')
"#
    );
    hidden_ps(&ps)?;

    if !silent {
        #[cfg(target_os = "windows")]
        msgbox::show(
            "PhoneCam",
            "Aplikacja PhoneCam została pomyślnie odinstalowana.",
            msgbox::MB_OK | msgbox::MB_ICONINFORMATION,
        );
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let silent = args.iter().any(|a| a == "--silent" || a == "/S");
    let no_launch = args.iter().any(|a| a == "--no-launch");
    let uninstall = args.iter().any(|a| a == "--uninstall");

    let res = if uninstall {
        do_uninstall(silent)
    } else {
        do_install(silent, !no_launch)
    };

    if let Err(err) = res {
        if !silent {
            #[cfg(target_os = "windows")]
            msgbox::show(
                "Błąd instalatora PhoneCam",
                &err,
                msgbox::MB_OK | msgbox::MB_ICONERROR,
            );
        } else {
            eprintln!("[PhoneCam-Setup] Error: {err}");
        }
        std::process::exit(1);
    }
}

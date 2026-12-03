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

#[derive(Debug, Clone)]
struct InstallOptions {
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
    launch_at_startup: bool,
    launch_after: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            desktop_shortcut: true,
            start_menu_shortcut: true,
            launch_at_startup: false,
            launch_after: true,
        }
    }
}

#[cfg(target_os = "windows")]
mod win32_ui {
    use super::{APP_VERSION, InstallOptions};
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::Mutex;

    type HWND = *mut c_void;
    type HINSTANCE = *mut c_void;
    type HICON = *mut c_void;
    type HCURSOR = *mut c_void;
    type HBRUSH = *mut c_void;
    type HMENU = *mut c_void;
    type HFONT = *mut c_void;
    type WPARAM = usize;
    type LPARAM = isize;
    type LRESULT = isize;
    type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

    #[repr(C)]
    struct WNDCLASSW {
        style: u32,
        lpfn_wnd_proc: WNDPROC,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: HINSTANCE,
        h_icon: HICON,
        h_cursor: HCURSOR,
        hbr_background: HBRUSH,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MSG {
        hwnd: HWND,
        message: u32,
        w_param: WPARAM,
        l_param: LPARAM,
        time: u32,
        pt: POINT,
        l_private: u32,
    }

    const WS_OVERLAPPED: u32 = 0x0000_0000;
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_SYSMENU: u32 = 0x0008_0000;
    const WS_MINIMIZEBOX: u32 = 0x0002_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_CHILD: u32 = 0x4000_0000;
    const WS_TABSTOP: u32 = 0x0001_0000;

    const BS_PUSHBUTTON: u32 = 0x0000_0000;
    const BS_DEFPUSHBUTTON: u32 = 0x0000_0001;
    const BS_AUTOCHECKBOX: u32 = 0x0000_0003;
    const SS_LEFT: u32 = 0x0000_0000;
    const SS_ETCHEDHORZ: u32 = 0x0000_0010;

    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_SETFONT: u32 = 0x0030;
    const WM_SETICON: u32 = 0x0080;
    const WM_COMMAND: u32 = 0x0111;

    const BM_GETCHECK: u32 = 0x00F0;
    const BM_SETCHECK: u32 = 0x00F1;
    const BST_CHECKED: usize = 1;

    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;
    const COLOR_WINDOW: usize = 5;
    const IDC_ARROW: usize = 32512;
    const IMAGE_ICON: u32 = 1;
    const LR_DEFAULTSIZE: u32 = 0x0000_0040;
    const SW_SHOW: i32 = 5;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;

    const ID_CHK_DESKTOP: usize = 101;
    const ID_CHK_STARTMENU: usize = 102;
    const ID_CHK_STARTUP: usize = 103;
    const ID_CHK_LAUNCH: usize = 104;
    const ID_BTN_INSTALL: usize = 201;
    const ID_BTN_CANCEL: usize = 202;

    pub const MB_OK: u32 = 0x0000_0000;
    pub const MB_YESNO: u32 = 0x0000_0004;
    pub const MB_ICONINFORMATION: u32 = 0x0000_0040;
    pub const MB_ICONQUESTION: u32 = 0x0000_0020;
    pub const MB_ICONERROR: u32 = 0x0000_0010;
    pub const IDYES: i32 = 6;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateFontW(
            c_height: i32,
            c_width: i32,
            c_escapement: i32,
            c_orientation: i32,
            c_weight: i32,
            b_italic: u32,
            b_underline: u32,
            b_strike_out: u32,
            i_char_set: u32,
            i_out_precision: u32,
            i_clip_precision: u32,
            i_quality: u32,
            i_pitch_and_family: u32,
            psz_face_name: *const u16,
        ) -> HFONT;
        fn DeleteObject(ho: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, utype: u32) -> i32;
        fn RegisterClassW(lp_wnd_class: *const WNDCLASSW) -> u16;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: HWND,
            h_menu: HMENU,
            h_instance: HINSTANCE,
            lp_param: *mut c_void,
        ) -> HWND;
        fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> i32;
        fn UpdateWindow(hwnd: HWND) -> i32;
        fn DestroyWindow(hwnd: HWND) -> i32;
        fn DefWindowProcW(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
        fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
        fn TranslateMessage(lp_msg: *const MSG) -> i32;
        fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
        fn PostQuitMessage(exit_code: i32);
        fn SendMessageW(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
        fn GetDlgItem(h_dlg: HWND, n_id_dlg_item: i32) -> HWND;
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
        fn LoadImageW(
            h_inst: HINSTANCE,
            name: *const u16,
            img_type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> *mut c_void;
    }

    static WIZARD_RESULT: Mutex<Option<InstallOptions>> = Mutex::new(None);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn message_box(title: &str, text: &str, flags: u32) -> i32 {
        let t = wide(title);
        let m = wide(text);
        unsafe { MessageBoxW(null_mut(), m.as_ptr(), t.as_ptr(), flags) }
    }

    unsafe fn is_checked(hwnd: HWND, id: usize) -> bool {
        let ctrl = unsafe { GetDlgItem(hwnd, id as i32) };
        if ctrl.is_null() {
            return false;
        }
        unsafe { SendMessageW(ctrl, BM_GETCHECK, 0, 0) as usize == BST_CHECKED }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_COMMAND => {
                let id = w_param & 0xFFFF;
                if id == ID_BTN_INSTALL {
                    let opts = InstallOptions {
                        desktop_shortcut: unsafe { is_checked(hwnd, ID_CHK_DESKTOP) },
                        start_menu_shortcut: unsafe { is_checked(hwnd, ID_CHK_STARTMENU) },
                        launch_at_startup: unsafe { is_checked(hwnd, ID_CHK_STARTUP) },
                        launch_after: unsafe { is_checked(hwnd, ID_CHK_LAUNCH) },
                    };
                    if let Ok(mut guard) = WIZARD_RESULT.lock() {
                        *guard = Some(opts);
                    }
                    unsafe { DestroyWindow(hwnd) };
                    return 0;
                }
                if id == ID_BTN_CANCEL {
                    if let Ok(mut guard) = WIZARD_RESULT.lock() {
                        *guard = None;
                    }
                    unsafe { DestroyWindow(hwnd) };
                    return 0;
                }
                unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
            }
            WM_CLOSE => {
                if let Ok(mut guard) = WIZARD_RESULT.lock() {
                    *guard = None;
                }
                unsafe { DestroyWindow(hwnd) };
                0
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
        }
    }

    pub fn show_wizard(install_dir_display: &str) -> Option<InstallOptions> {
        if let Ok(mut guard) = WIZARD_RESULT.lock() {
            *guard = None;
        }

        unsafe {
            let hinst = GetModuleHandleW(null());
            let class_name = wide("PhoneCamSetupWizardV1");
            let icon_big = LoadImageW(hinst, 1usize as *const u16, IMAGE_ICON, 32, 32, LR_DEFAULTSIZE);
            let icon_small = LoadImageW(hinst, 1usize as *const u16, IMAGE_ICON, 16, 16, LR_DEFAULTSIZE);

            let wc = WNDCLASSW {
                style: 0,
                lpfn_wnd_proc: wnd_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: hinst,
                h_icon: icon_big,
                h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
                hbr_background: (COLOR_WINDOW + 1) as HBRUSH,
                lpsz_menu_name: null(),
                lpsz_class_name: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let width = 520;
            let height = 370;
            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            let screen_h = GetSystemMetrics(SM_CYSCREEN);
            let x = ((screen_w - width) / 2).max(40);
            let y = ((screen_h - height) / 2).max(40);

            let title = wide(&format!("Instalator PhoneCam v{APP_VERSION}"));
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                style,
                x,
                y,
                width,
                height,
                null_mut(),
                null_mut(),
                hinst,
                null_mut(),
            );
            if hwnd.is_null() {
                return Some(InstallOptions::default());
            }

            if !icon_big.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon_big as isize);
            }
            if !icon_small.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon_small as isize);
            }

            let face = wide("Segoe UI");
            let font_title = CreateFontW(-22, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
            let font_body = CreateFontW(-14, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
            let font_small = CreateFontW(-12, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());

            let static_cls = wide("STATIC");
            let btn_cls = wide("BUTTON");

            let add_ctrl = |cls: &[u16],
                            text: &str,
                            st: u32,
                            cx: i32,
                            cy: i32,
                            cw: i32,
                            ch: i32,
                            id: usize,
                            font: HFONT|
             -> HWND {
                let txt = wide(text);
                let h = CreateWindowExW(
                    0,
                    cls.as_ptr(),
                    txt.as_ptr(),
                    WS_CHILD | WS_VISIBLE | st,
                    cx,
                    cy,
                    cw,
                    ch,
                    hwnd,
                    id as HMENU,
                    hinst,
                    null_mut(),
                );
                if !h.is_null() && !font.is_null() {
                    SendMessageW(h, WM_SETFONT, font as usize, 1);
                }
                h
            };

            add_ctrl(
                &static_cls,
                &format!("PhoneCam v{APP_VERSION}"),
                SS_LEFT,
                24,
                18,
                460,
                30,
                0,
                font_title,
            );
            add_ctrl(
                &static_cls,
                "Bezprzewodowa kamera iPhone (Safari) dla Windows 11 — zero chmury, tylko lokalne LAN/Wi-Fi.",
                SS_LEFT,
                24,
                50,
                460,
                34,
                0,
                font_body,
            );
            add_ctrl(
                &static_cls,
                &format!("Folder instalacji: {install_dir_display}"),
                SS_LEFT,
                24,
                88,
                460,
                22,
                0,
                font_small,
            );
            add_ctrl(&static_cls, "", SS_ETCHEDHORZ, 24, 116, 456, 2, 0, null_mut());

            let chk_desktop = add_ctrl(
                &btn_cls,
                "Utwórz skrót na Pulpicie (z ikoną PhoneCam)",
                BS_AUTOCHECKBOX | WS_TABSTOP,
                28,
                130,
                440,
                24,
                ID_CHK_DESKTOP,
                font_body,
            );
            SendMessageW(chk_desktop, BM_SETCHECK, BST_CHECKED, 0);

            let chk_start = add_ctrl(
                &btn_cls,
                "Utwórz skrót w Menu Start i wpis w Aplikacjach Windows",
                BS_AUTOCHECKBOX | WS_TABSTOP,
                28,
                160,
                440,
                24,
                ID_CHK_STARTMENU,
                font_body,
            );
            SendMessageW(chk_start, BM_SETCHECK, BST_CHECKED, 0);

            add_ctrl(
                &btn_cls,
                "Uruchamiaj automatycznie przy starcie Windows (w zasobniku)",
                BS_AUTOCHECKBOX | WS_TABSTOP,
                28,
                190,
                440,
                24,
                ID_CHK_STARTUP,
                font_body,
            );

            let chk_launch = add_ctrl(
                &btn_cls,
                "Uruchom PhoneCam po zakończeniu instalacji",
                BS_AUTOCHECKBOX | WS_TABSTOP,
                28,
                220,
                440,
                24,
                ID_CHK_LAUNCH,
                font_body,
            );
            SendMessageW(chk_launch, BM_SETCHECK, BST_CHECKED, 0);

            add_ctrl(&static_cls, "", SS_ETCHEDHORZ, 24, 260, 456, 2, 0, null_mut());

            add_ctrl(
                &btn_cls,
                "Zainstaluj",
                BS_DEFPUSHBUTTON | WS_TABSTOP,
                268,
                278,
                104,
                34,
                ID_BTN_INSTALL,
                font_body,
            );
            add_ctrl(
                &btn_cls,
                "Anuluj",
                BS_PUSHBUTTON | WS_TABSTOP,
                380,
                278,
                100,
                34,
                ID_BTN_CANCEL,
                font_body,
            );

            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);

            let mut msg = std::mem::zeroed::<MSG>();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if !font_title.is_null() {
                DeleteObject(font_title);
            }
            if !font_body.is_null() {
                DeleteObject(font_body);
            }
            if !font_small.is_null() {
                DeleteObject(font_small);
            }
        }

        WIZARD_RESULT.lock().ok().and_then(|g| g.clone())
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
    let _ = hidden_ps(
        "Stop-Process -Name 'PhoneCam' -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 350",
    );
}

fn copy_optional_standalone_vcam_dlls(dir: &Path) {
    // If a standalone vcam folder sits next to the installer, copy it into %LOCALAPPDATA%\Programs\PhoneCam\vcam\
    if let Ok(self_exe) = std::env::current_exe() {
        if let Some(parent) = self_exe.parent() {
            let src_vcam = parent.join("vcam");
            if src_vcam.is_dir() {
                let dst_vcam = dir.join("vcam");
                let _ = fs::create_dir_all(&dst_vcam);
                for name in ["obs-virtualcam-module64.dll", "obs-virtualcam-module32.dll"] {
                    let s = src_vcam.join(name);
                    if s.exists() {
                        let _ = fs::copy(&s, dst_vcam.join(name));
                    }
                }
            }
        }
    }
}

fn create_shortcuts_and_registry(
    dir: &Path,
    exe: &Path,
    ico: &Path,
    uninstaller: &Path,
    opts: &InstallOptions,
) -> Result<(), String> {
    let d = dir.display().to_string().replace('\'', "''");
    let e = exe.display().to_string().replace('\'', "''");
    let i = ico.display().to_string().replace('\'', "''");
    let u = uninstaller.display().to_string().replace('\'', "''");
    let size_kb = (PHONECAM_EXE_BYTES.len() / 1024).max(1);

    let desktop_block = if opts.desktop_shortcut {
        format!(
            r#"
$desktop = [Environment]::GetFolderPath('Desktop')
$s = $wsh.CreateShortcut((Join-Path $desktop 'PhoneCam.lnk'))
$s.TargetPath = '{e}'
$s.WorkingDirectory = '{d}'
$s.IconLocation = '{i},0'
$s.Description = 'PhoneCam — Bezprzewodowa kamera iPhone dla Windows 11'
$s.Save()
"#
        )
    } else {
        String::new()
    };

    let start_menu_block = if opts.start_menu_shortcut {
        format!(
            r#"
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'PhoneCam'
New-Item -ItemType Directory -Force -Path $startMenu | Out-Null
$s2 = $wsh.CreateShortcut((Join-Path $startMenu 'PhoneCam.lnk'))
$s2.TargetPath = '{e}'
$s2.WorkingDirectory = '{d}'
$s2.IconLocation = '{i},0'
$s2.Description = 'PhoneCam — Bezprzewodowa kamera iPhone dla Windows 11'
$s2.Save()
"#
        )
    } else {
        String::new()
    };

    let startup_block = if opts.launch_at_startup {
        format!(
            r#"
$runPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
New-Item -Path $runPath -Force | Out-Null
Set-ItemProperty -Path $runPath -Name 'PhoneCam' -Value '"{e}" --minimized'
"#
        )
    } else {
        String::new()
    };

    let ps = format!(
        r#"
$wsh = New-Object -ComObject WScript.Shell
{desktop_block}
{start_menu_block}
{startup_block}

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

fn do_install(silent: bool, no_launch: bool) -> Result<(), String> {
    let dir = install_dir();

    let mut opts = InstallOptions::default();
    if no_launch {
        opts.launch_after = false;
    }

    if !silent {
        #[cfg(target_os = "windows")]
        {
            match win32_ui::show_wizard(&dir.display().to_string()) {
                Some(selected) => {
                    opts = selected;
                    if no_launch {
                        opts.launch_after = false;
                    }
                }
                None => return Ok(()),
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

    copy_optional_standalone_vcam_dlls(&dir);

    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != uninstall_path {
            let _ = fs::copy(&self_exe, &uninstall_path);
        }
    }

    create_shortcuts_and_registry(&dir, &exe_path, &ico_path, &uninstall_path, &opts)?;

    if !silent {
        #[cfg(target_os = "windows")]
        win32_ui::message_box(
            &format!("PhoneCam v{APP_VERSION}"),
            "Instalacja zakończona pomyślnie!\n\nAplikacja PhoneCam została zainstalowana. Kliknij OK, aby zakończyć.",
            win32_ui::MB_OK | win32_ui::MB_ICONINFORMATION,
        );
    }

    if opts.launch_after {
        let _ = Command::new(&exe_path).current_dir(&dir).spawn();
    }
    Ok(())
}

fn do_uninstall(silent: bool) -> Result<(), String> {
    if !silent {
        #[cfg(target_os = "windows")]
        {
            let res = win32_ui::message_box(
                "Odinstalowywanie PhoneCam",
                "Czy na pewno chcesz odinstalować aplikację PhoneCam?\n(Ustawienia i certyfikaty w %APPDATA%\\PhoneCam pozostaną zachowane).",
                win32_ui::MB_YESNO | win32_ui::MB_ICONQUESTION,
            );
            if res != win32_ui::IDYES {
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
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'PhoneCam' -ErrorAction SilentlyContinue
Start-Process -FilePath 'cmd.exe' -WindowStyle Hidden -ArgumentList @('/C', 'timeout /t 2 /nobreak >nul & rmdir /s /q "{d}"')
"#
    );
    hidden_ps(&ps)?;

    if !silent {
        #[cfg(target_os = "windows")]
        win32_ui::message_box(
            "PhoneCam",
            "Aplikacja PhoneCam została pomyślnie odinstalowana.",
            win32_ui::MB_OK | win32_ui::MB_ICONINFORMATION,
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
        do_install(silent, no_launch)
    };

    if let Err(err) = res {
        if !silent {
            #[cfg(target_os = "windows")]
            win32_ui::message_box(
                "Błąd instalatora PhoneCam",
                &err,
                win32_ui::MB_OK | win32_ui::MB_ICONERROR,
            );
        } else {
            eprintln!("[PhoneCam-Setup] Error: {err}");
        }
        std::process::exit(1);
    }
}

use phonecam_core::{HotkeyConfig, parse_hotkey_win32};
use std::ffi::c_void;
use std::ptr;
use std::sync::{Mutex, OnceLock};
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug, Clone, Copy)]
pub enum TrayCommand {
    OpenWindow,
    HideWindow,
    TogglePrivacy,
    ToggleFreeze,
    TriggerSnapshot,
    NewPairingCode,
    Quit,
}

static TRAY_TX: OnceLock<UnboundedSender<TrayCommand>> = OnceLock::new();
static CURRENT_HOTKEYS: OnceLock<Mutex<HotkeyConfig>> = OnceLock::new();

fn hotkey_store() -> &'static Mutex<HotkeyConfig> {
    CURRENT_HOTKEYS.get_or_init(|| Mutex::new(HotkeyConfig::default()))
}

#[cfg(target_os = "windows")]
mod win32 {
    use super::c_void;

    pub type Hwnd = *mut c_void;
    pub type Hinstance = *mut c_void;
    pub type Hicon = *mut c_void;
    pub type Hmenu = *mut c_void;
    pub type Wparam = usize;
    pub type Lparam = isize;
    pub type Lresult = isize;

    pub const WM_DESTROY: u32 = 0x0002;
    pub const WM_COMMAND: u32 = 0x0111;
    pub const WM_HOTKEY: u32 = 0x0312;
    pub const WM_USER_TRAY: u32 = 0x0400 + 42;
    pub const WM_USER_RELOAD_HOTKEYS: u32 = 0x0400 + 43;
    pub const WM_LBUTTONUP: u32 = 0x0202;
    pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
    pub const WM_RBUTTONUP: u32 = 0x0205;

    pub const NIM_ADD: u32 = 0x0000_0000;
    pub const NIM_DELETE: u32 = 0x0000_0002;
    pub const NIF_MESSAGE: u32 = 0x0000_0001;
    pub const NIF_ICON: u32 = 0x0000_0002;
    pub const NIF_TIP: u32 = 0x0000_0004;

    pub const MF_STRING: u32 = 0x0000_0000;
    pub const MF_SEPARATOR: u32 = 0x0000_0800;
    pub const TPM_RIGHTBUTTON: u32 = 0x0002;
    pub const TPM_BOTTOMALIGN: u32 = 0x0020;

    pub const SW_HIDE: i32 = 0;
    pub const SW_RESTORE: i32 = 9;

    pub const MOD_ALT: u32 = 0x0001;
    pub const MOD_CONTROL: u32 = 0x0002;
    pub const MOD_NOREPEAT: u32 = 0x4000;

    pub const HK_PRIVACY: i32 = 9001; // Ctrl+Alt+P
    pub const HK_FREEZE: i32 = 9002;  // Ctrl+Alt+F
    pub const HK_SNAPSHOT: i32 = 9003; // Ctrl+Alt+S

    pub const ID_OPEN: usize = 1001;
    pub const ID_HIDE: usize = 1002;
    pub const ID_PRIVACY: usize = 1003;
    pub const ID_FREEZE: usize = 1004;
    pub const ID_SNAPSHOT: usize = 1005;
    pub const ID_NEW_CODE: usize = 1006;
    pub const ID_QUIT: usize = 1007;

    #[repr(C)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    #[repr(C)]
    pub struct Msg {
        pub hwnd: Hwnd,
        pub message: u32,
        pub wparam: Wparam,
        pub lparam: Lparam,
        pub time: u32,
        pub pt: Point,
    }

    #[repr(C)]
    pub struct WndClassW {
        pub style: u32,
        pub lpfn_wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult>,
        pub cb_cls_extra: i32,
        pub cb_wnd_extra: i32,
        pub h_instance: Hinstance,
        pub h_icon: Hicon,
        pub h_cursor: *mut c_void,
        pub hbr_background: *mut c_void,
        pub lpsz_menu_name: *const u16,
        pub lpsz_class_name: *const u16,
    }

    #[repr(C)]
    pub struct NotifyIconDataW {
        pub cb_size: u32,
        pub hwnd: Hwnd,
        pub u_id: u32,
        pub u_flags: u32,
        pub u_callback_message: u32,
        pub h_icon: Hicon,
        pub sz_tip: [u16; 128],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetModuleHandleW(lpModuleName: *const u16) -> Hinstance;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn RegisterClassW(lpWndClass: *const WndClassW) -> u16;
        pub fn CreateWindowExW(
            dwExStyle: u32,
            lpClassName: *const u16,
            lpWindowName: *const u16,
            dwStyle: u32,
            x: i32,
            y: i32,
            nWidth: i32,
            nHeight: i32,
            hWndParent: Hwnd,
            hMenu: Hmenu,
            hInstance: Hinstance,
            lpParam: *mut c_void,
        ) -> Hwnd;
        pub fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
        pub fn GetMessageW(lpMsg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
        pub fn TranslateMessage(lpMsg: *const Msg) -> i32;
        pub fn DispatchMessageW(lpMsg: *const Msg) -> Lresult;
        pub fn PostQuitMessage(nExitCode: i32);
        pub fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> i32;
        pub fn LoadIconW(hInstance: Hinstance, lpIconName: *const u16) -> Hicon;
        pub fn CreatePopupMenu() -> Hmenu;
        pub fn AppendMenuW(
            hMenu: Hmenu,
            uFlags: u32,
            uIDNewItem: usize,
            lpNewItem: *const u16,
        ) -> i32;
        pub fn TrackPopupMenu(
            hMenu: Hmenu,
            uFlags: u32,
            x: i32,
            y: i32,
            nReserved: i32,
            hwnd: Hwnd,
            prcRect: *const c_void,
        ) -> i32;
        pub fn DestroyMenu(hMenu: Hmenu) -> i32;
        pub fn GetCursorPos(lpPoint: *mut Point) -> i32;
        pub fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        pub fn ShowWindow(hwnd: Hwnd, nCmdShow: i32) -> i32;
        pub fn RegisterHotKey(hwnd: Hwnd, id: i32, fsModifiers: u32, vk: u32) -> i32;
        pub fn UnregisterHotKey(hwnd: Hwnd, id: i32) -> i32;
        pub fn EnumWindows(
            lpEnumFunc: unsafe extern "system" fn(Hwnd, Lparam) -> i32,
            lParam: Lparam,
        ) -> i32;
        pub fn GetWindowTextW(hwnd: Hwnd, lpString: *mut u16, nMaxCount: i32) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        pub fn Shell_NotifyIconW(dwMessage: u32, lpData: *const NotifyIconDataW) -> i32;
    }
}

#[cfg(target_os = "windows")]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Finds a live PhoneCam app window by title and hides or restores it WITHOUT killing WebRTC/vcam!
#[cfg(target_os = "windows")]
pub fn set_app_window_visible(show: bool) -> bool {
    struct SearchCtx {
        show: bool,
        found: bool,
    }

    unsafe extern "system" fn enum_cb(hwnd: win32::Hwnd, lparam: win32::Lparam) -> i32 {
        let ctx = unsafe { &mut *(lparam as *mut SearchCtx) };
        let mut buf = [0u16; 256];
        let len = unsafe { win32::GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title.starts_with("PhoneCam") && !title.contains("Tray") {
                unsafe {
                    if ctx.show {
                        win32::ShowWindow(hwnd, win32::SW_RESTORE);
                        win32::SetForegroundWindow(hwnd);
                    } else {
                        win32::ShowWindow(hwnd, win32::SW_HIDE);
                    }
                }
                ctx.found = true;
                return 0;
            }
        }
        1
    }

    let mut ctx = SearchCtx { show, found: false };
    unsafe {
        win32::EnumWindows(enum_cb, (&mut ctx as *mut SearchCtx) as win32::Lparam);
    }
    ctx.found
}

#[cfg(not(target_os = "windows"))]
pub fn set_app_window_visible(_show: bool) -> bool {
    false
}

#[cfg(target_os = "windows")]
unsafe fn apply_win32_hotkeys(hwnd: win32::Hwnd) {
    unsafe {
        win32::UnregisterHotKey(hwnd, win32::HK_PRIVACY);
        win32::UnregisterHotKey(hwnd, win32::HK_FREEZE);
        win32::UnregisterHotKey(hwnd, win32::HK_SNAPSHOT);

        let hk = hotkey_store()
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();

        if let Some((mods, vk)) = parse_hotkey_win32(&hk.privacy) {
            win32::RegisterHotKey(hwnd, win32::HK_PRIVACY, mods, vk);
        }
        if let Some((mods, vk)) = parse_hotkey_win32(&hk.freeze) {
            win32::RegisterHotKey(hwnd, win32::HK_FREEZE, mods, vk);
        }
        if let Some((mods, vk)) = parse_hotkey_win32(&hk.snapshot) {
            win32::RegisterHotKey(hwnd, win32::HK_SNAPSHOT, mods, vk);
        }
    }
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn tray_wnd_proc(
    hwnd: win32::Hwnd,
    msg: u32,
    wparam: win32::Wparam,
    lparam: win32::Lparam,
) -> win32::Lresult {
    match msg {
        win32::WM_USER_RELOAD_HOTKEYS => {
            unsafe { apply_win32_hotkeys(hwnd) };
            0
        }
        win32::WM_HOTKEY => {
            if let Some(tx) = TRAY_TX.get() {
                match wparam as i32 {
                    win32::HK_PRIVACY => {
                        let _ = tx.send(TrayCommand::TogglePrivacy);
                    }
                    win32::HK_FREEZE => {
                        let _ = tx.send(TrayCommand::ToggleFreeze);
                    }
                    win32::HK_SNAPSHOT => {
                        let _ = tx.send(TrayCommand::TriggerSnapshot);
                    }
                    _ => {}
                }
            }
            0
        }
        win32::WM_USER_TRAY => {
            let ev = (lparam as u32) & 0xFFFF;
            if ev == win32::WM_LBUTTONDBLCLK || ev == win32::WM_LBUTTONUP {
                if let Some(tx) = TRAY_TX.get() {
                    let _ = tx.send(TrayCommand::OpenWindow);
                }
            } else if ev == win32::WM_RBUTTONUP {
                unsafe {
                    let menu = win32::CreatePopupMenu();
                    if !menu.is_null() {
                        let hk = hotkey_store()
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_default();
                        let fmt_lbl = |base: &str, bind: &str| {
                            if bind.trim().is_empty() {
                                base.to_string()
                            } else {
                                format!("{base}  ({bind})")
                            }
                        };
                        let open_s = to_wide("Otwórz / Pokaż PhoneCam");
                        let hide_s = to_wide("Ukryj okno do zasobnika (kamera działa w tle)");
                        let priv_s = to_wide(&fmt_lbl("Przełącz Prywatność / BRB", &hk.privacy));
                        let freeze_s = to_wide(&fmt_lbl("Zamroź klatkę", &hk.freeze));
                        let snap_s = to_wide(&fmt_lbl("Zapisz zdjęcie PNG", &hk.snapshot));
                        let code_s = to_wide("Nowy kod parowania QR");
                        let quit_s = to_wide("Zakończ PhoneCam");

                        win32::AppendMenuW(menu, win32::MF_STRING, win32::ID_OPEN, open_s.as_ptr());
                        win32::AppendMenuW(menu, win32::MF_STRING, win32::ID_HIDE, hide_s.as_ptr());
                        win32::AppendMenuW(menu, win32::MF_SEPARATOR, 0, ptr::null());
                        win32::AppendMenuW(
                            menu,
                            win32::MF_STRING,
                            win32::ID_PRIVACY,
                            priv_s.as_ptr(),
                        );
                        win32::AppendMenuW(
                            menu,
                            win32::MF_STRING,
                            win32::ID_FREEZE,
                            freeze_s.as_ptr(),
                        );
                        win32::AppendMenuW(
                            menu,
                            win32::MF_STRING,
                            win32::ID_SNAPSHOT,
                            snap_s.as_ptr(),
                        );
                        win32::AppendMenuW(menu, win32::MF_SEPARATOR, 0, ptr::null());
                        win32::AppendMenuW(
                            menu,
                            win32::MF_STRING,
                            win32::ID_NEW_CODE,
                            code_s.as_ptr(),
                        );
                        win32::AppendMenuW(menu, win32::MF_STRING, win32::ID_QUIT, quit_s.as_ptr());

                        let mut pt = win32::Point { x: 0, y: 0 };
                        win32::GetCursorPos(&mut pt);
                        win32::SetForegroundWindow(hwnd);
                        win32::TrackPopupMenu(
                            menu,
                            win32::TPM_RIGHTBUTTON | win32::TPM_BOTTOMALIGN,
                            pt.x,
                            pt.y,
                            0,
                            hwnd,
                            ptr::null(),
                        );
                        win32::DestroyMenu(menu);
                    }
                }
            }
            0
        }
        win32::WM_COMMAND => {
            let id = wparam & 0xFFFF;
            if let Some(tx) = TRAY_TX.get() {
                match id {
                    win32::ID_OPEN => {
                        let _ = tx.send(TrayCommand::OpenWindow);
                    }
                    win32::ID_HIDE => {
                        let _ = tx.send(TrayCommand::HideWindow);
                    }
                    win32::ID_PRIVACY => {
                        let _ = tx.send(TrayCommand::TogglePrivacy);
                    }
                    win32::ID_FREEZE => {
                        let _ = tx.send(TrayCommand::ToggleFreeze);
                    }
                    win32::ID_SNAPSHOT => {
                        let _ = tx.send(TrayCommand::TriggerSnapshot);
                    }
                    win32::ID_NEW_CODE => {
                        let _ = tx.send(TrayCommand::NewPairingCode);
                    }
                    win32::ID_QUIT => {
                        let _ = tx.send(TrayCommand::Quit);
                    }
                    _ => {}
                }
            }
            0
        }
        win32::WM_DESTROY => {
            unsafe { win32::PostQuitMessage(0) };
            0
        }
        _ => unsafe { win32::DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub struct TrayHandle {
    #[cfg(target_os = "windows")]
    hwnd: usize,
}

impl TrayHandle {
    pub fn update_hotkeys(&self, cfg: HotkeyConfig) {
        if let Ok(mut g) = hotkey_store().lock() {
            *g = cfg;
        }
        #[cfg(target_os = "windows")]
        if self.hwnd != 0 {
            unsafe {
                win32::PostMessageW(
                    self.hwnd as win32::Hwnd,
                    win32::WM_USER_RELOAD_HOTKEYS,
                    0,
                    0,
                );
            }
        }
    }

    pub fn shutdown(&self) {
        #[cfg(target_os = "windows")]
        if self.hwnd != 0 {
            unsafe {
                win32::PostMessageW(self.hwnd as win32::Hwnd, win32::WM_DESTROY, 0, 0);
            }
        }
    }
}

/// Spawns a dedicated Win32 thread hosting the PhoneCam System Tray icon, context menu, and global hotkeys.
#[cfg(target_os = "windows")]
pub fn spawn_tray(tx: UnboundedSender<TrayCommand>, initial_hotkeys: HotkeyConfig) -> TrayHandle {
    let _ = TRAY_TX.set(tx);
    if let Ok(mut g) = hotkey_store().lock() {
        *g = initial_hotkeys;
    }
    let (hwnd_tx, hwnd_rx) = std::sync::mpsc::channel::<usize>();

    std::thread::spawn(move || unsafe {
        let h_inst = win32::GetModuleHandleW(ptr::null());
        let class_name = to_wide("PhoneCamTrayWindowClass");
        let wc = win32::WndClassW {
            style: 0,
            lpfn_wnd_proc: Some(tray_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: ptr::null_mut(),
            h_cursor: ptr::null_mut(),
            hbr_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
        };
        win32::RegisterClassW(&wc);

        let title = to_wide("PhoneCam Tray");
        let hwnd = win32::CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            h_inst,
            ptr::null_mut(),
        );
        let _ = hwnd_tx.send(hwnd as usize);
        if hwnd.is_null() {
            return;
        }

        // Register custom or default global Windows hotkeys
        apply_win32_hotkeys(hwnd);

        let h_icon = win32::LoadIconW(h_inst, 1usize as *const u16);
        let mut tip = [0u16; 128];
        let tip_str = format!("PhoneCam v{} — Bezprzewodowa kamera iPhone", env!("CARGO_PKG_VERSION"));
        for (i, ch) in tip_str
            .encode_utf16()
            .take(127)
            .enumerate()
        {
            tip[i] = ch;
        }

        let nid = win32::NotifyIconDataW {
            cb_size: std::mem::size_of::<win32::NotifyIconDataW>() as u32,
            hwnd,
            u_id: 1,
            u_flags: win32::NIF_MESSAGE | win32::NIF_ICON | win32::NIF_TIP,
            u_callback_message: win32::WM_USER_TRAY,
            h_icon,
            sz_tip: tip,
        };
        win32::Shell_NotifyIconW(win32::NIM_ADD, &nid);

        let mut msg: win32::Msg = std::mem::zeroed();
        while win32::GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            win32::TranslateMessage(&msg);
            win32::DispatchMessageW(&msg);
        }

        win32::UnregisterHotKey(hwnd, win32::HK_PRIVACY);
        win32::UnregisterHotKey(hwnd, win32::HK_FREEZE);
        win32::UnregisterHotKey(hwnd, win32::HK_SNAPSHOT);
        win32::Shell_NotifyIconW(win32::NIM_DELETE, &nid);
    });

    let hwnd = hwnd_rx.recv().unwrap_or(0);
    TrayHandle { hwnd }
}

#[cfg(not(target_os = "windows"))]
pub fn spawn_tray(_tx: UnboundedSender<TrayCommand>, _initial_hotkeys: HotkeyConfig) -> TrayHandle {
    TrayHandle {}
}

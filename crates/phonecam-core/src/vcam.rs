use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{Ordering, fence};
use std::time::Instant;

const SHARED_QUEUE_STATE_STARTING: u32 = 1;
const SHARED_QUEUE_STATE_READY: u32 = 2;
const SHARED_QUEUE_STATE_STOPPING: u32 = 3;
const FRAME_HEADER_SIZE: usize = 32;

const VCAM_CLSID: &str = "{A3FCE0F5-3493-419F-958A-ABA1250EC20B}";
const DSHOW_VIDEO_CAT: &str = "{860BB310-5D01-11D0-BD3B-00A0C911CE86}";

#[repr(C)]
struct QueueHeader {
    write_idx: u32,
    read_idx: u32,
    state: u32,
    offsets: [u32; 3],
    queue_type: u32,
    cx: u32,
    cy: u32,
    interval: u64,
    reserved: [u32; 8],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualCameraInfo {
    pub driver_installed: bool,
    pub device_name: String,
    pub active: bool,
    pub width: u32,
    pub height: u32,
    pub target_fps: u32,
    pub frames_sent: u64,
    pub obs_driver_available: bool,
    pub last_error: Option<String>,
}

#[cfg(target_os = "windows")]
mod win32 {
    use super::c_void;

    pub type Handle = *mut c_void;
    pub const INVALID_HANDLE_VALUE: Handle = (-1isize) as Handle;
    pub const PAGE_READWRITE: u32 = 0x04;
    pub const FILE_MAP_ALL_ACCESS: u32 = 0x000F_001F;
    pub const FILE_MAP_READ: u32 = 0x0004;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn OpenFileMappingW(
            dwDesiredAccess: u32,
            bInheritHandle: i32,
            lpName: *const u16,
        ) -> Handle;
        pub fn CreateFileMappingW(
            hFile: Handle,
            lpFileMappingAttributes: *const c_void,
            flProtect: u32,
            dwMaximumSizeHigh: u32,
            dwMaximumSizeLow: u32,
            lpName: *const u16,
        ) -> Handle;
        pub fn MapViewOfFile(
            hFileMappingObject: Handle,
            dwDesiredAccess: u32,
            dwFileOffsetHigh: u32,
            dwFileOffsetLow: u32,
            dwNumberOfBytesToMap: usize,
        ) -> *mut c_void;
        pub fn UnmapViewOfFile(lpBaseAddress: *const c_void) -> i32;
        pub fn CloseHandle(hObject: Handle) -> i32;
    }
}

fn align32(size: usize) -> usize {
    (size + 31) & !31
}

/// Pure-Rust writer for the Windows signed DirectShow Virtual Camera shared-memory queue
/// (`OBSVirtualCamVideo`). Works directly in Discord, Zoom, Chrome, Edge, Teams without opening OBS.
pub struct VirtualCameraWriter {
    #[cfg(target_os = "windows")]
    handle: win32::Handle,
    base_ptr: *mut u8,
    offsets: [usize; 3],
    pub width: u32,
    pub height: u32,
    pub target_fps: u32,
    pub frames_sent: u64,
    started_at: Instant,
    nv12_scratch: Vec<u8>,
}

// Safety: VirtualCameraWriter owns the Windows HANDLE and mapped view exclusively behind a Mutex.
unsafe impl Send for VirtualCameraWriter {}

impl VirtualCameraWriter {
    #[cfg(target_os = "windows")]
    pub fn create(width: u32, height: u32, fps: u32) -> Result<Self, String> {
        let w = (width & !1).max(2);
        let h = (height & !1).max(2);
        let frame_size = (w as usize) * (h as usize) * 3 / 2;

        let mut size = align32(std::mem::size_of::<QueueHeader>());
        let off0 = size;
        size = align32(size + frame_size + FRAME_HEADER_SIZE);
        let off1 = size;
        size = align32(size + frame_size + FRAME_HEADER_SIZE);
        let off2 = size;
        size = align32(size + frame_size + FRAME_HEADER_SIZE);

        let name_wide: Vec<u16> = "OBSVirtualCamVideo\0".encode_utf16().collect();

        unsafe {
            let existing = win32::OpenFileMappingW(win32::FILE_MAP_READ, 0, name_wide.as_ptr());
            if !existing.is_null() {
                win32::CloseHandle(existing);
                return Err(
                    "Wirtualna kamera jest już zajęta przez inny program (np. uruchomiona Virtual Camera w OBS Studio). Wyłącz ją w OBS i spróbuj ponownie."
                        .to_string(),
                );
            }

            let handle = win32::CreateFileMappingW(
                win32::INVALID_HANDLE_VALUE,
                ptr::null(),
                win32::PAGE_READWRITE,
                0,
                size as u32,
                name_wide.as_ptr(),
            );
            if handle.is_null() {
                return Err("Nie udało się utworzyć pamięci współdzielonej OBSVirtualCamVideo.".to_string());
            }

            let view = win32::MapViewOfFile(handle, win32::FILE_MAP_ALL_ACCESS, 0, 0, 0);
            if view.is_null() {
                win32::CloseHandle(handle);
                return Err("Nie udało się zmapować pamięci współdzielonej wirtualnej kamery.".to_string());
            }

            let interval = if fps > 0 { 10_000_000u64 / (fps as u64) } else { 333_333 };
            let header = QueueHeader {
                write_idx: 0,
                read_idx: 0,
                state: SHARED_QUEUE_STATE_STARTING,
                offsets: [off0 as u32, off1 as u32, off2 as u32],
                queue_type: 0,
                cx: w,
                cy: h,
                interval,
                reserved: [0; 8],
            };
            ptr::write(view as *mut QueueHeader, header);
            fence(Ordering::Release);

            Ok(Self {
                handle,
                base_ptr: view as *mut u8,
                offsets: [off0, off1, off2],
                width: w,
                height: h,
                target_fps: fps.max(1),
                frames_sent: 0,
                started_at: Instant::now(),
                nv12_scratch: vec![0u8; frame_size],
            })
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn create(_width: u32, _height: u32, _fps: u32) -> Result<Self, String> {
        Err("Wirtualna kamera działa wyłącznie w systemie Windows.".to_string())
    }

    /// Writes a packed NV12 frame (`width * height * 3 / 2` bytes) directly into the ring buffer.
    pub fn write_nv12(&mut self, nv12: &[u8]) {
        let expected = (self.width as usize) * (self.height as usize) * 3 / 2;
        if nv12.len() < expected || self.base_ptr.is_null() {
            return;
        }
        let ts_100ns = (self.started_at.elapsed().as_nanos() / 100) as u64;
        unsafe {
            let qh = &mut *(self.base_ptr as *mut QueueHeader);
            let next_inc = qh.write_idx.wrapping_add(1);
            ptr::write_volatile(&mut qh.write_idx, next_inc);
            let slot = (next_inc as usize) % 3;
            let off = self.offsets[slot];

            let ts_ptr = self.base_ptr.add(off) as *mut u64;
            ptr::write_volatile(ts_ptr, ts_100ns);

            let dst = self.base_ptr.add(off + FRAME_HEADER_SIZE);
            ptr::copy_nonoverlapping(nv12.as_ptr(), dst, expected);

            fence(Ordering::Release);
            ptr::write_volatile(&mut qh.read_idx, next_inc);
            ptr::write_volatile(&mut qh.state, SHARED_QUEUE_STATE_READY);
        }
        self.frames_sent += 1;
    }

    /// Converts packed I420 (Y + U + V planes) to NV12 and writes it.
    pub fn write_i420(&mut self, i420: &[u8]) {
        let y_len = (self.width as usize) * (self.height as usize);
        let uv_plane = y_len / 4;
        if i420.len() < y_len + 2 * uv_plane {
            return;
        }
        if self.nv12_scratch.len() != y_len + 2 * uv_plane {
            self.nv12_scratch.resize(y_len + 2 * uv_plane, 128);
        }
        self.nv12_scratch[..y_len].copy_from_slice(&i420[..y_len]);
        let u_src = &i420[y_len..y_len + uv_plane];
        let v_src = &i420[y_len + uv_plane..y_len + 2 * uv_plane];
        let uv_dst = &mut self.nv12_scratch[y_len..];
        for i in 0..uv_plane {
            uv_dst[i * 2] = u_src[i];
            uv_dst[i * 2 + 1] = v_src[i];
        }
        let buf = std::mem::take(&mut self.nv12_scratch);
        self.write_nv12(&buf);
        self.nv12_scratch = buf;
    }

    /// Converts RGBA8888 to BT.601 NV12 using fast 2x2 block processing (optimized for 60 FPS).
    pub fn write_rgba(&mut self, rgba: &[u8]) {
        let w = self.width as usize;
        let h = self.height as usize;
        let y_len = w * h;
        let expected_rgba = y_len * 4;
        if rgba.len() < expected_rgba {
            return;
        }
        let total_nv12 = y_len + y_len / 2;
        if self.nv12_scratch.len() != total_nv12 {
            self.nv12_scratch.resize(total_nv12, 128);
        }

        let (y_plane, uv_plane) = self.nv12_scratch.split_at_mut(y_len);
        let row_stride = w * 4;

        for row_pair in 0..(h / 2) {
            let r0 = row_pair * 2;
            let r1 = r0 + 1;
            let src0 = &rgba[r0 * row_stride..(r0 + 1) * row_stride];
            let src1 = &rgba[r1 * row_stride..(r1 + 1) * row_stride];
            let (y_top_part, y_rest) = y_plane[r0 * w..].split_at_mut(w);
            let y0 = y_top_part;
            let y1 = &mut y_rest[..w];
            let uv = &mut uv_plane[row_pair * w..(row_pair + 1) * w];

            for col_pair in 0..(w / 2) {
                let c0 = col_pair * 2;
                let c1 = c0 + 1;
                let p0 = c0 * 4;
                let p1 = c1 * 4;

                let r00 = src0[p0] as i32;
                let g00 = src0[p0 + 1] as i32;
                let b00 = src0[p0 + 2] as i32;
                let r01 = src0[p1] as i32;
                let g01 = src0[p1 + 1] as i32;
                let b01 = src0[p1 + 2] as i32;
                let r10 = src1[p0] as i32;
                let g10 = src1[p0 + 1] as i32;
                let b10 = src1[p0 + 2] as i32;
                let r11 = src1[p1] as i32;
                let g11 = src1[p1 + 1] as i32;
                let b11 = src1[p1 + 2] as i32;

                y0[c0] = (((66 * r00 + 129 * g00 + 25 * b00 + 128) >> 8) + 16) as u8;
                y0[c1] = (((66 * r01 + 129 * g01 + 25 * b01 + 128) >> 8) + 16) as u8;
                y1[c0] = (((66 * r10 + 129 * g10 + 25 * b10 + 128) >> 8) + 16) as u8;
                y1[c1] = (((66 * r11 + 129 * g11 + 25 * b11 + 128) >> 8) + 16) as u8;

                // Average 2x2 chroma for smoother skin tones & zero aliasing
                let r_avg = (r00 + r01 + r10 + r11) >> 2;
                let g_avg = (g00 + g01 + g10 + g11) >> 2;
                let b_avg = (b00 + b01 + b10 + b11) >> 2;
                uv[c0] = (((-38 * r_avg - 74 * g_avg + 112 * b_avg + 128) >> 8) + 128) as u8;
                uv[c1] = (((112 * r_avg - 94 * g_avg - 18 * b_avg + 128) >> 8) + 128) as u8;
            }
        }

        let buf = std::mem::take(&mut self.nv12_scratch);
        self.write_nv12(&buf);
        self.nv12_scratch = buf;
    }
}

impl Drop for VirtualCameraWriter {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        unsafe {
            if !self.base_ptr.is_null() {
                let qh = &mut *(self.base_ptr as *mut QueueHeader);
                ptr::write_volatile(&mut qh.state, SHARED_QUEUE_STATE_STOPPING);
                fence(Ordering::Release);
                win32::UnmapViewOfFile(self.base_ptr as *const c_void);
                self.base_ptr = ptr::null_mut();
            }
            if !self.handle.is_null() {
                win32::CloseHandle(self.handle);
                self.handle = ptr::null_mut();
            }
        }
    }
}

fn locate_vcam_dlls() -> Option<(std::path::PathBuf, Option<std::path::PathBuf>)> {
    let mut dirs = Vec::new();
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        dirs.push(std::path::PathBuf::from(local_app).join("Programs").join("PhoneCam").join("vcam"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("vcam"));
        }
    }
    dirs.push(std::path::PathBuf::from(r"C:\Program Files\obs-studio\data\obs-plugins\win-dshow"));

    for dir in dirs {
        let d64 = dir.join("obs-virtualcam-module64.dll");
        if d64.exists() {
            let d32 = dir.join("obs-virtualcam-module32.dll");
            return Some((d64, if d32.exists() { Some(d32) } else { None }));
        }
    }
    None
}

pub fn inspect_virtual_camera_driver() -> (bool, String, bool) {
    let obs_driver_available = locate_vcam_dlls().is_some();

    let ps = format!(
        r#"
$reg = Test-Path 'HKLM:\SOFTWARE\Classes\CLSID\{VCAM_CLSID}'
$inst = Get-ItemProperty -Path 'HKLM:\SOFTWARE\Classes\CLSID\{DSHOW_VIDEO_CAT}\Instance\{VCAM_CLSID}' -ErrorAction SilentlyContinue
$name = if ($inst -and $inst.FriendlyName) {{ $inst.FriendlyName }} else {{ 'OBS Virtual Camera' }}
@{{ installed = $reg; name = $name }} | ConvertTo-Json -Compress
"#
    );

    #[derive(Deserialize)]
    struct RawVcam {
        installed: bool,
        name: String,
    }

    let parsed = crate::network::run_hidden_powershell_public(&ps)
        .ok()
        .and_then(|raw| serde_json::from_str::<RawVcam>(&raw).ok());

    match parsed {
        Some(p) => (p.installed, p.name, obs_driver_available),
        None => (false, "PhoneCam".to_string(), obs_driver_available),
    }
}

/// Renames the registered DirectShow virtual camera FriendlyName in Windows Registry (64-bit & 32-bit)
/// via standard UAC prompt so Discord / Zoom / Chrome show it literally as "PhoneCam" (or chosen name).
pub fn rename_virtual_camera_device(new_name: &str) -> Result<(), String> {
    let clean: String = new_name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_')
        .take(40)
        .collect();
    let final_name = if clean.trim().is_empty() {
        "PhoneCam".to_string()
    } else {
        clean.trim().to_string()
    };

    let cmd = format!(
        r#"
$paths = @(
  'HKLM:\SOFTWARE\Classes\CLSID\{DSHOW_VIDEO_CAT}\Instance\{VCAM_CLSID}',
  'HKLM:\SOFTWARE\Classes\WOW6432Node\CLSID\{DSHOW_VIDEO_CAT}\Instance\{VCAM_CLSID}'
)
foreach ($p in $paths) {{
  if (Test-Path $p) {{ Set-ItemProperty -Path $p -Name 'FriendlyName' -Value '{final_name}' -ErrorAction Stop }}
}}
"#
    );
    crate::network::run_elevated_powershell_public(&cmd)
}

/// Registers the standalone/OBS Virtual Camera DirectShow DLLs (64-bit + 32-bit) via UAC.
pub fn register_virtual_camera_driver() -> Result<(), String> {
    let Some((d64, d32)) = locate_vcam_dlls() else {
        return Err(
            "Nie znaleziono sterownika kamery (obs-virtualcam-module64.dll). Uruchom pełny instalator PhoneCam-Setup lub zainstaluj OBS Studio."
                .to_string(),
        );
    };
    let s64 = d64.display().to_string().replace('\'', "''");
    let part32 = match d32 {
        Some(p32) => format!("; regsvr32.exe /i /s '{}'", p32.display().to_string().replace('\'', "''")),
        None => String::new(),
    };
    let cmd = format!("regsvr32.exe /i /s '{s64}'{part32}");
    crate::network::run_elevated_powershell_public(&cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_header_matches_obs_c_abi_layout() {
        assert_eq!(std::mem::size_of::<QueueHeader>(), 80);
        assert_eq!(std::mem::offset_of!(QueueHeader, write_idx), 0);
        assert_eq!(std::mem::offset_of!(QueueHeader, read_idx), 4);
        assert_eq!(std::mem::offset_of!(QueueHeader, state), 8);
        assert_eq!(std::mem::offset_of!(QueueHeader, offsets), 12);
        assert_eq!(std::mem::offset_of!(QueueHeader, queue_type), 24);
        assert_eq!(std::mem::offset_of!(QueueHeader, cx), 28);
        assert_eq!(std::mem::offset_of!(QueueHeader, cy), 32);
        assert_eq!(std::mem::offset_of!(QueueHeader, interval), 40);
        assert_eq!(std::mem::offset_of!(QueueHeader, reserved), 48);
    }

    #[test]
    fn creates_writes_and_closes_windows_shared_memory_queue() {
        let mut writer = VirtualCameraWriter::create(320, 180, 30).expect("create vcam queue");
        let rgba = vec![128u8; 320 * 180 * 4];
        writer.write_rgba(&rgba);
        assert_eq!(writer.frames_sent, 1);
    }
}

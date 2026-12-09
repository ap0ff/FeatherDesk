#![windows_subsystem = "windows"]

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

#[link(name = "winmm")]
extern "system" {
    fn mciSendStringW(
        lpszCommand: PCWSTR,
        lpszReturnString: PWSTR,
        cchReturn: u32,
        hwndCallback: HWND,
    ) -> u32;
}

#[link(name = "urlmon")]
extern "system" {
    fn URLDownloadToFileW(
        pCaller: *mut core::ffi::c_void,
        szURL: PCWSTR,
        szFileName: PCWSTR,
        dwReserved: u32,
        lpfnCB: *mut core::ffi::c_void,
    ) -> HRESULT;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn SetProcessWorkingSetSize(hProcess: isize, dwMinimumWorkingSetSize: usize, dwMaximumWorkingSetSize: usize) -> i32;
}

use windows::core as windows_core;
use windows::core::*;
use windows::Win32::Foundation::{
    COLORREF, E_FAIL, E_NOTIMPL, E_POINTER, HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, S_FALSE, S_OK,
    WPARAM,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12, DXGI_FORMAT_P010, DXGI_FORMAT_YUY2, DXGI_RATIONAL,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC, DXGI_SWAP_EFFECT_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIAdapter,
    IDXGISwapChain,
};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, SetBkMode, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    FF_DONTCARE, FW_BOLD, FW_NORMAL, HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW};
use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OPENFILENAMEW};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHCreateMemStream, SHGetKnownFolderPath, SHQueryUserNotificationState, Shell_NotifyIconW,
    FOLDERID_Desktop, KF_FLAG_DEFAULT, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

const IDC_STATIC_INFO: i32 = 0x1000;
const IDC_BTN_SELECT: u32 = 0x1001;
const IDC_BTN_CREATE: u32 = 0x1002;
const IDC_BTN_PLAY: u32 = 0x1003;
const IDC_BTN_ICON: u32 = 0x1004;
const IDC_CHK_MUTE: i32 = 0x1005;
const IDC_BTN_STOP: u32 = 0x1006;
const IDC_STATIC_VIDEO: i32 = 0x1007;
const IDC_STATIC_ICON: i32 = 0x1008;
const IDC_STATIC_HINT: i32 = 0x1009;
const IDC_CB_BACKGROUND: i32 = 0x100A;
const IDC_BTN_DEL: u32 = 0x100B;
const IDC_CB_AUDIO_MODE: i32 = 0x100C;
const IDC_BTN_AUDIO: u32 = 0x100D;
const IDC_STATIC_AUDIO: i32 = 0x100E;
const IDC_EDIT_START: i32 = 0x100F;
const IDC_EDIT_END: i32 = 0x1010;
const IDC_BTN_PAUSE: u32 = 0x1011;
const IDC_PREVIEW_BOX: i32 = 0x1012;
const IDC_LB_WALLPAPERS: u32 = 0x1013;
const IDC_BTN_PLAY_SEL: u32 = 0x1014;
const IDC_BTN_MUTE_TOGGLE: u32 = 0x1015;
const IDC_BTN_LANG: u32 = 0x1016;
const IDC_BTN_THEME: u32 = 0x1017;
const IDC_CB_FPS: i32 = 0x101C;
const IDC_BTN_LIBRARY: u32 = 0x101D;
const IDC_STATIC_SUBTITLE: i32 = 0x101E;
const IDC_STATIC_AUDIO_LBL: i32 = 0x101F;
const IDC_STATIC_FROM: i32 = 0x1020;
const IDC_STATIC_TO: i32 = 0x1021;
const IDC_STATIC_LOG_LBL: i32 = 0x1022;
const IDC_STATIC_FPS_LBL: i32 = 0x1023;
const IDC_BTN_STARTUP: u32 = 0x1024;
const IDC_BTN_MOD_STYLER: u32 = 0x1018;
const IDC_BTN_MOD_WIDGET: u32 = 0x1019;
const IDC_BTN_MOD_TOPBAR: u32 = 0x101A;
const IDC_BTN_MOD_LAUNCH: u32 = 0x101B;

const MAGIC: &[u8; 8] = b"WPMAGIC!";
const MAGIC_V2: &[u8; 8] = b"WPMAGIC2";
const TRAY_MSG: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;
const TRAY_EXIT_ID: u32 = 1;
const TRAY_PAUSE_ID: u32 = 2;
const TRAY_MUTE_ID: u32 = 3;
const WM_APP_WALLPAPERS_SCANNED: u32 = WM_APP + 2;

const SPI_GETDESKWALLPAPER: SYSTEM_PARAMETERS_INFO_ACTION = SYSTEM_PARAMETERS_INFO_ACTION(0x0053);
const SPI_SETDESKWALLPAPER: SYSTEM_PARAMETERS_INFO_ACTION = SYSTEM_PARAMETERS_INFO_ACTION(0x0056);
const SPIF_UPDATEINIFILE: SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0x0001);
const SPIF_SENDCHANGE: SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0x0002);

static VIDEO_PATH: Mutex<Option<String>> = Mutex::new(None);
static ICON_PATH: Mutex<Option<String>> = Mutex::new(None);
static AUDIO_PATH: Mutex<Option<String>> = Mutex::new(None);
static PANEL: AtomicIsize = AtomicIsize::new(0);
static PANEL_BG: AtomicIsize = AtomicIsize::new(0);
static FOUND_WORKERW: AtomicIsize = AtomicIsize::new(0);
static FOUND_DEFVIEW: AtomicIsize = AtomicIsize::new(0);
static PLAYING: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static AUDIO_MUTED: AtomicBool = AtomicBool::new(false);
static DARK_THEME: AtomicBool = AtomicBool::new(false);
static FPS_CAP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static LIB_PAGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
static LIB_URLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static PREVIEW_GEN: AtomicU64 = AtomicU64::new(0);
static PREV_WALLPAPER: Mutex<Option<String>> = Mutex::new(None);
static PLAYER_TITLE: Mutex<Option<String>> = Mutex::new(None);
static LANG_AR: AtomicBool = AtomicBool::new(true);
static DISCOVERED_WALLPAPERS: Mutex<Vec<std::path::PathBuf>> = Mutex::new(Vec::new());
static WALLPAPER_SCAN_STARTED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_APP_WALLPAPERS_SCANNED {
        refresh_wallpapers_list();
        set_info(if LANG_AR.load(Ordering::SeqCst) { "اكتمل البحث عن الخلفيات" } else { "Wallpaper search complete" });
        return LRESULT(0);
    }
    if msg == WM_COMMAND {
        let id = (wparam.0 & 0xFFFF) as u32;
        let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
        match id {
            IDC_BTN_SELECT => select_file(hwnd, 0),
            IDC_BTN_ICON => select_file(hwnd, 1),
            IDC_BTN_AUDIO => select_file(hwnd, 2),
            IDC_BTN_CREATE => create_background(),
            IDC_BTN_PLAY => play_selected(),
            IDC_BTN_PAUSE => toggle_pause(),
            IDC_BTN_MUTE_TOGGLE => toggle_audio_mute(),
            IDC_BTN_LANG => {
                let ar = !LANG_AR.load(Ordering::SeqCst);
                LANG_AR.store(ar, Ordering::SeqCst);
                update_panel_language(hwnd);
            }
            IDC_BTN_THEME => {
                let dark = !DARK_THEME.load(Ordering::SeqCst);
                DARK_THEME.store(dark, Ordering::SeqCst);
                apply_theme(hwnd, dark);
            }
            IDC_BTN_STARTUP => {
                toggle_auto_startup();
            }
            IDC_BTN_STOP => {
                stop_all_players();
                restore_prev_wallpaper();
                set_info("تم إيقاف البرنامج والرجوع للخلفية القديمة ✓");
            }
            IDC_BTN_PLAY_SEL => play_selected_from_combo(),
            IDC_BTN_DEL => delete_background(),
            x if x == IDC_LB_WALLPAPERS && code == LBN_SELCHANGE => {
                start_selected_preview();
            }
            TRAY_PAUSE_ID => {
                toggle_pause();
                return LRESULT(0);
            }
            TRAY_MUTE_ID => {
                toggle_audio_mute();
                return LRESULT(0);
            }
            TRAY_EXIT_ID => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
    } else if msg == TRAY_MSG {
        let event = lparam.0 as u32;
        if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
            show_tray_menu(hwnd);
        }
        return LRESULT(0);
    } else if msg == WM_CTLCOLORSTATIC || msg == WM_CTLCOLOREDIT || msg == WM_CTLCOLORLISTBOX || msg == WM_CTLCOLORBTN {
        let dark = DARK_THEME.load(Ordering::SeqCst);
        let brush = if dark {
            CreateSolidBrush(COLORREF(0x002B2B2B)).0 as isize
        } else {
            PANEL_BG.load(Ordering::SeqCst)
        };
        if brush != 0 {
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            let _ = SetBkMode(hdc, TRANSPARENT);
            let _ = windows::Win32::Graphics::Gdi::SetBkColor(hdc, COLORREF(if dark { 0x002B2B2B } else { 0x00F7F6F2 }));
            let txt_col = if dark { 0x00F0F0F0 } else { 0x00111111 };
            let _ = windows::Win32::Graphics::Gdi::SetTextColor(hdc, COLORREF(txt_col));
            return LRESULT(brush);
        }
    } else if msg == WM_INPUTLANGCHANGE || msg == WM_SETTINGCHANGE {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    } else if msg == 0x0010 {
        if PLAYING.load(Ordering::SeqCst) {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return LRESULT(0);
        }
    } else if msg == WM_DESTROY {
        PREVIEW_GEN.fetch_add(1, Ordering::SeqCst);
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn show_tray_menu(hwnd: HWND) {
    if let Ok(menu) = CreatePopupMenu() {
        let pause_lbl = if PAUSED.load(Ordering::SeqCst) {
            "▶ استئناف الحركة"
        } else {
            "⏸ إيقاف الحركة (تجميد)"
        };
        let _ = AppendMenuW(menu, MF_STRING, TRAY_PAUSE_ID as usize, wide(pause_lbl));
        let mute_lbl = if AUDIO_MUTED.load(Ordering::SeqCst) {
            "🔊 تشغيل الصوت"
        } else {
            "🔇 كتم الصوت"
        };
        let _ = AppendMenuW(menu, MF_STRING, TRAY_MUTE_ID as usize, wide(mute_lbl));
        let _ = AppendMenuW(menu, MF_STRING, TRAY_EXIT_ID as usize, wide("■ إيقاف البرنامج والرجوع للخلفية القديمة"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None);
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

unsafe extern "system" fn enum_find_defview(hwnd: HWND, _l: LPARAM) -> BOOL {
    // The desktop icons live in a SHELLDLL_DefView child; its top-level window
    // marks the Z-order spot right before the wallpaper WorkerW.
    let def = FindWindowExW(Some(hwnd), None, wide("SHELLDLL_DefView"), PCWSTR(std::ptr::null()));
    if let Ok(d) = def {
        if !d.0.is_null() {
            FOUND_DEFVIEW.store(hwnd.0 as isize, Ordering::SeqCst);
            return BOOL(0);
        }
    }
    BOOL(1)
}

unsafe extern "system" fn enum_find_workerw(hwnd: HWND, _l: LPARAM) -> BOOL {
    // Fallback: a visible, full-screen WorkerW that does not host the icons.
    if IsWindowVisible(hwnd) == true {
        let mut buf = [0u16; 128];
        let n = GetClassNameW(hwnd, &mut buf);
        if n > 0 {
            let cls = String::from_utf16_lossy(&buf[..n as usize]);
            if cls == "WorkerW" {
                let def = FindWindowExW(Some(hwnd), None, wide("SHELLDLL_DefView"), PCWSTR(std::ptr::null()));
                if def.is_err() {
                    let mut r = RECT::default();
                    if GetWindowRect(hwnd, &mut r).is_ok() {
                        let sw = GetSystemMetrics(SM_CXSCREEN);
                        let sh = GetSystemMetrics(SM_CYSCREEN);
                        if r.right - r.left >= sw && r.bottom - r.top >= sh {
                            FOUND_WORKERW.store(hwnd.0 as isize, Ordering::SeqCst);
                            return BOOL(0);
                        }
                    }
                }
            }
        }
    }
    BOOL(1)
}

fn wide(s: &str) -> PCWSTR {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    PCWSTR(Box::leak(v.into_boxed_slice()).as_ptr())
}

fn log(msg: &str) {
    use std::io::Write;
    let path = std::env::temp_dir().join("wpmagic.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}", msg);
    }
}

fn log_reset() {
    let path = std::env::temp_dir().join("wpmagic.log");
    let _ = std::fs::write(path, b"");
}

fn hmenu_for(id: u32) -> Option<HMENU> {
    Some(HMENU(id as usize as *mut core::ffi::c_void))
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

unsafe fn get_wallpaper() -> Option<String> {
    let mut buf: [u16; 1024] = [0u16; 1024];
    let ptr: *mut core::ffi::c_void = buf.as_mut_ptr() as *mut core::ffi::c_void;
    let _ = SystemParametersInfoW(
        SPI_GETDESKWALLPAPER,
        0,
        Some(ptr),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    );
    let end = (0..1024).find(|i| buf[*i] == 0).unwrap_or(1024);
    if end == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..end]))
}

unsafe fn set_wallpaper(path: &str) -> bool {
    let mut v: Vec<u16> = path.encode_utf16().collect();
    v.push(0);
    let len = v.len().min(1024);
    let mut buf: [u16; 1024] = [0u16; 1024];
    buf[..len].copy_from_slice(&v[..len]);
    let ptr: *mut core::ffi::c_void = buf.as_mut_ptr() as *mut core::ffi::c_void;
    SystemParametersInfoW(
        SPI_SETDESKWALLPAPER,
        0,
        Some(ptr),
        SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
    )
    .is_ok()
}

fn tray_text() -> &'static str {
    if LANG_AR.load(Ordering::SeqCst) {
        "إيقاف الخلفية  (Exit)"
    } else {
        "Exit WPMAGIC Background"
    }
}

fn wallpapers_dir() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(|p| p.join("Wallpapers")).unwrap_or_else(|| std::path::PathBuf::from("Wallpapers"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

unsafe fn restore_prev_wallpaper() {
    if let Some(p) = PREV_WALLPAPER.lock().unwrap().clone() {
        let _ = set_wallpaper(&p);
    }
    *PREV_WALLPAPER.lock().unwrap() = None;
}

unsafe fn toggle_pause() {
    let now = !PAUSED.load(Ordering::SeqCst);
    PAUSED.store(now, Ordering::SeqCst);
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    if !panel.0.is_null() {
        if let Ok(btn) = GetDlgItem(Some(panel), IDC_BTN_PAUSE as i32) {
            let txt = if now { "▶ استئناف الحركة" } else { "⏸ إيقاف الحركة (تجميد)" };
            let _ = SetWindowTextW(btn, wide(txt));
        }
        set_info(if now { "تم تجميد حركة الفيديو" } else { "تم استئناف حركة الفيديو" });
    }
    if let Some(player) = find_player_window() {
        let _ = PostMessageW(Some(player), WM_COMMAND, WPARAM(TRAY_PAUSE_ID as usize), LPARAM(0));
    }
}

unsafe fn toggle_audio_mute() {
    let muted = !AUDIO_MUTED.load(Ordering::SeqCst);
    AUDIO_MUTED.store(muted, Ordering::SeqCst);
    if muted {
        mci_cmd("pause wpm_bgm");
    } else {
        mci_cmd("resume wpm_bgm");
    }
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    if !panel.0.is_null() {
        if let Ok(btn) = GetDlgItem(Some(panel), IDC_BTN_MUTE_TOGGLE as i32) {
            let txt = if muted { "🔊 تشغيل الصوت" } else { "🔇 كتم الصوت" };
            let _ = SetWindowTextW(btn, wide(txt));
        }
    }
    if let Some(player) = find_player_window() {
        let _ = PostMessageW(Some(player), WM_COMMAND, WPARAM(TRAY_MUTE_ID as usize), LPARAM(0));
    }
}

fn background_exes() -> Vec<std::path::PathBuf> {
    let mut v = DISCOVERED_WALLPAPERS.lock().unwrap().clone();
    if v.is_empty() {
        v.extend(find_wallpapers_in_dirs([wallpapers_dir(), std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default()]));
    }
    v.sort();
    v.dedup();
    v
}

fn is_standalone_wallpaper(path: &std::path::Path) -> bool {
    path.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false)
        && read_embedded_info(path).is_some()
}

fn find_wallpapers_in_dirs(dirs: impl IntoIterator<Item = std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) && is_standalone_wallpaper(&path) {
                found.push(path);
            }
        }
    }
    found
}

fn start_wallpaper_search(hwnd: HWND) {
    if WALLPAPER_SCAN_STARTED.swap(true, Ordering::SeqCst) { return; }
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut roots = Vec::new();
        if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            roots.push(exe_dir);
        }
        roots.push(wallpapers_dir());
        if let Ok(profile) = std::env::var("USERPROFILE") {
            for name in ["Desktop", "Downloads", "Documents", "Videos", "Pictures"] {
                roots.push(std::path::PathBuf::from(&profile).join(name));
            }
        }
        for letter in b'A'..=b'Z' {
            let root = std::path::PathBuf::from(format!("{}:\\", letter as char));
            if root.is_dir() { roots.push(root); }
        }

        let mut found = Vec::new();
        let mut pending = roots;
        while let Some(dir) = pending.pop() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let Ok(kind) = entry.file_type() else { continue };
                    if kind.is_file() {
                        if is_standalone_wallpaper(&path) { found.push(path); }
                    } else if kind.is_dir() && !kind.is_symlink() {
                        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                        if !matches!(name.as_str(), "$recycle.bin" | "system volume information" | "windows" | "windowsapps" | "node_modules") {
                            pending.push(path);
                        }
                    }
                }
            }
        }
        found.sort();
        found.dedup();
        *DISCOVERED_WALLPAPERS.lock().unwrap() = found;
        unsafe { let _ = PostMessageW(Some(HWND(hwnd as *mut core::ffi::c_void)), WM_APP_WALLPAPERS_SCANNED, WPARAM(0), LPARAM(0)); }
    });
}

unsafe fn refresh_wallpapers_list() {
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    if panel.0.is_null() {
        return;
    }
    if let Ok(lb) = GetDlgItem(Some(panel), IDC_LB_WALLPAPERS as i32) {
        let _ = SendMessageW(lb, LB_RESETCONTENT, None, None);
        let exes = background_exes();
        for p in exes.iter() {
            let name = file_name(&p.to_string_lossy());
            let mut v: Vec<u16> = name.encode_utf16().collect();
            v.push(0);
            let _ = SendMessageW(lb, LB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
        }
    }
}

fn play_selected_from_combo() {
    let exes = background_exes();
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    unsafe {
        if let Ok(lb) = GetDlgItem(Some(panel), IDC_LB_WALLPAPERS as i32) {
            let idx = SendMessageW(lb, LB_GETCURSEL, None, None).0 as i32;
            if idx >= 0 && (idx as usize) < exes.len() {
                let path = exes[idx as usize].clone();
                let full = path.to_string_lossy().into_owned();
                stop_all_players();
                for _ in 0..20 {
                    if !PLAYING.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let _ = std::process::Command::new(&full).spawn();
                set_info(&format!("تشغيل الخلفية: {}", file_name(&full)));
            }
        }
    }
}

fn delete_background() {
    let exes = background_exes();
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    unsafe {
        if let Ok(lb) = GetDlgItem(Some(panel), IDC_LB_WALLPAPERS as i32) {
            let idx = SendMessageW(lb, LB_GETCURSEL, None, None).0 as i32;
            if idx >= 0 && (idx as usize) < exes.len() {
            let path = exes[idx as usize].clone();
            let full = path.to_string_lossy().into_owned();
            if std::fs::remove_file(&full).is_ok() {
                refresh_wallpapers_list();
                set_info("تم حذف الخلفية ✓");
            } else {
                set_info("تعذر حذف الخلفية");
            }
        }
        }
    }
}

unsafe extern "system" fn enum_find_player(hwnd: HWND, l: LPARAM) -> BOOL {
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf);
    if n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == "WPMAGIC" {
        *(l.0 as *mut HWND) = hwnd;
        return BOOL(0);
    }
    BOOL(1)
}

unsafe fn find_player_window() -> Option<HWND> {
    let mut found = HWND(std::ptr::null_mut());
    let _ = EnumChildWindows(
        Some(GetDesktopWindow()),
        Some(enum_find_player),
        LPARAM(&mut found as *mut HWND as isize),
    );
    if found.0.is_null() {
        None
    } else {
        Some(found)
    }
}

/// Stops the preview player and any standalone WPMAGIC Background process.
fn stop_all_players() {
    unsafe {
        for _ in 0..4 {
            match find_player_window() {
                Some(h) => {
                    let _ = PostMessageW(Some(h), WM_COMMAND, WPARAM(TRAY_EXIT_ID as usize), LPARAM(0));
                    std::thread::sleep(Duration::from_millis(150));
                }
                None => break,
            }
        }
    }
}

unsafe fn app_icon() -> HICON {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let ico = dir.join("wpmagic.ico");
            if ico.is_file() {
                if let Ok(h) = LoadImageW(
                    None,
                    wide(&ico.to_string_lossy()),
                    IMAGE_ICON,
                    0,
                    0,
                    LR_LOADFROMFILE | LR_DEFAULTSIZE,
                ) {
                    return HICON(h.0);
                }
            }
        }
    }
    LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
}

fn desktop_dir() -> Option<std::path::PathBuf> {
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) {
            let s = p.to_string().unwrap_or_default();
            let _ = CoTaskMemFree(Some(p.0 as *const core::ffi::c_void));
            if !s.is_empty() {
                return Some(std::path::PathBuf::from(s));
            }
        }
    }
    std::env::var("USERPROFILE")
        .ok()
        .map(|u| std::path::PathBuf::from(u).join("Desktop"))
}

fn create_shortcut(target: &std::path::Path, lnk: &std::path::Path, icon: Option<&std::path::Path>) {
    unsafe {
        let clsid = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
        let link: IShellLinkW = match CoCreateInstance(&clsid, None::<&windows::core::IUnknown>, CLSCTX_INPROC_SERVER) {
            Ok(l) => l,
            Err(_) => return,
        };
        let _ = link.SetPath(wide(&target.to_string_lossy()));
        if let Some(dir) = target.parent() {
            let _ = link.SetWorkingDirectory(wide(&dir.to_string_lossy()));
        }
        if let Some(ic) = icon {
            let _ = link.SetIconLocation(wide(&ic.to_string_lossy()), 0);
        }
        if let Ok(pf) = link.cast::<IPersistFile>() {
            let _ = pf.Save(wide(&lnk.to_string_lossy()), true);
        }
    }
}

unsafe fn make_font(size: i32, weight: u32) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        weight as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
        wide("Segoe UI"),
    )
}

#[allow(clippy::too_many_arguments)]
unsafe fn make_ctl(
    parent: Option<HWND>,
    class: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: u32,
    font: HFONT,
) -> HWND {
    let ctl = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        wide(class),
        wide(text),
        WINDOW_STYLE(style),
        x,
        y,
        w,
        h,
        parent,
        hmenu_for(id),
        Some(HINSTANCE(std::ptr::null_mut())),
        None,
    )
    .unwrap_or_default();
    if !ctl.0.is_null() && !font.0.is_null() {
        let _ = SendMessageW(ctl, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    }
    ctl
}

#[windows::core::implement(IStream)]
struct FileSliceStream {
    file: Mutex<std::fs::File>,
    offset: u64,
    len: u64,
    pos: AtomicU64,
}

impl FileSliceStream {
    fn open(path: &std::path::Path, offset: u64, len: u64) -> Option<IStream> {
        let f = std::fs::File::open(path).ok()?;
        let stream = FileSliceStream {
            file: Mutex::new(f),
            offset,
            len,
            pos: AtomicU64::new(0),
        };
        Some(stream.into())
    }
}

impl ISequentialStream_Impl for FileSliceStream_Impl {
    fn Read(&self, pv: *mut core::ffi::c_void, cb: u32, pcbread: *mut u32) -> HRESULT {
        use std::io::{Read, Seek, SeekFrom};
        if pv.is_null() {
            return E_POINTER;
        }
        let cur = self.pos.load(Ordering::SeqCst);
        let rem = self.len.saturating_sub(cur);
        let to_read = (cb as u64).min(rem) as usize;
        if to_read == 0 {
            if !pcbread.is_null() {
                unsafe { *pcbread = 0 };
            }
            return S_FALSE;
        }
        let buf = unsafe { std::slice::from_raw_parts_mut(pv as *mut u8, to_read) };
        let mut f = self.file.lock().unwrap();
        if f.seek(SeekFrom::Start(self.offset + cur)).is_err() {
            return E_FAIL;
        }
        match f.read(buf) {
            Ok(n) => {
                self.pos.store(cur + n as u64, Ordering::SeqCst);
                if !pcbread.is_null() {
                    unsafe { *pcbread = n as u32 };
                }
                if (n as u32) < cb { S_FALSE } else { S_OK }
            }
            Err(_) => E_FAIL,
        }
    }

    fn Write(&self, _pv: *const core::ffi::c_void, _cb: u32, _pcbwritten: *mut u32) -> HRESULT {
        E_NOTIMPL
    }
}

impl IStream_Impl for FileSliceStream_Impl {
    fn Seek(&self, dlibmove: i64, dworigin: STREAM_SEEK, plibnewposition: *mut u64) -> Result<()> {
        let cur = self.pos.load(Ordering::SeqCst) as i64;
        let base = match dworigin {
            STREAM_SEEK_SET => 0i64,
            STREAM_SEEK_CUR => cur,
            STREAM_SEEK_END => self.len as i64,
            _ => return Err(Error::from(E_FAIL)),
        };
        let next = (base + dlibmove).clamp(0, self.len as i64) as u64;
        self.pos.store(next, Ordering::SeqCst);
        if !plibnewposition.is_null() {
            unsafe { *plibnewposition = next };
        }
        Ok(())
    }

    fn SetSize(&self, _libnewsize: u64) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }

    fn CopyTo(
        &self,
        _pstm: windows_core::Ref<'_, IStream>,
        _cb: u64,
        _pcbread: *mut u64,
        _pcbwritten: *mut u64,
    ) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }

    fn Commit(&self, _grfcommitflags: &STGC) -> Result<()> {
        Ok(())
    }

    fn Revert(&self) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }

    fn LockRegion(&self, _liboffset: u64, _cb: u64, _dwlocktype: &LOCKTYPE) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }

    fn UnlockRegion(&self, _liboffset: u64, _cb: u64, _dwlocktype: u32) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }

    fn Stat(&self, pstatstg: *mut STATSTG, _grfstatflag: &STATFLAG) -> Result<()> {
        if pstatstg.is_null() {
            return Err(Error::from(E_POINTER));
        }
        unsafe {
            *pstatstg = std::mem::zeroed();
            (*pstatstg).cbSize = self.len;
            (*pstatstg).r#type = STGTY_STREAM.0 as u32;
        }
        Ok(())
    }

    fn Clone(&self) -> Result<IStream> {
        Err(Error::from(E_NOTIMPL))
    }
}

struct EmbeddedInfo {
    exe_path: std::path::PathBuf,
    video_offset: u64,
    video_len: u64,
    audio_offset: u64,
    audio_len: u64,
    audio_start_ms: u32,
    audio_end_ms: u32,
    mute: bool,
}

fn read_embedded_info(path: &std::path::Path) -> Option<EmbeddedInfo> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let file_len = f.metadata().ok()?.len();
    if file_len >= 33 {
        let mut tail = [0u8; 33];
        if f.seek(SeekFrom::Start(file_len - 33)).is_ok() && f.read_exact(&mut tail).is_ok() {
            if &tail[25..] == MAGIC_V2 {
                let video_len = u64::from_le_bytes(tail[0..8].try_into().ok()?);
                let audio_len = u64::from_le_bytes(tail[8..16].try_into().ok()?);
                let audio_start_ms = u32::from_le_bytes(tail[16..20].try_into().ok()?);
                let audio_end_ms = u32::from_le_bytes(tail[20..24].try_into().ok()?);
                let mute = tail[24] & 1 != 0;
                if video_len > 0 && video_len + audio_len + 33 <= file_len {
                    let video_offset = file_len - 33 - audio_len - video_len;
                    let audio_offset = video_offset + video_len;
                    return Some(EmbeddedInfo {
                        exe_path: path.to_path_buf(),
                        video_offset,
                        video_len,
                        audio_offset,
                        audio_len,
                        audio_start_ms,
                        audio_end_ms,
                        mute,
                    });
                }
            }
        }
    }
    if file_len >= 17 {
        let mut tail = [0u8; 17];
        if f.seek(SeekFrom::Start(file_len - 17)).is_ok() && f.read_exact(&mut tail).is_ok() {
            if &tail[9..] == MAGIC {
                let video_len = u64::from_le_bytes(tail[0..8].try_into().ok()?);
                let mute = tail[8] & 1 != 0;
                if video_len > 0 && video_len + 17 <= file_len {
                    let video_offset = file_len - 17 - video_len;
                    return Some(EmbeddedInfo {
                        exe_path: path.to_path_buf(),
                        video_offset,
                        video_len,
                        audio_offset: 0,
                        audio_len: 0,
                        audio_start_ms: 0,
                        audio_end_ms: 0,
                        mute,
                    });
                }
            }
        }
    }
    None
}

fn own_embedded_video() -> Option<EmbeddedInfo> {
    let exe = std::env::current_exe().ok()?;
    read_embedded_info(&exe)
}

unsafe fn mci_cmd(cmd: &str) -> u32 {
    mciSendStringW(wide(cmd), PWSTR(std::ptr::null_mut()), 0, HWND(std::ptr::null_mut()))
}

unsafe fn mci_play_audio(path: &str, start_ms: u32, end_ms: u32) {
    mci_cmd("close wpm_bgm");
    let open = format!("open \"{}\" alias wpm_bgm", path);
    if mci_cmd(&open) != 0 {
        return;
    }
    let _ = mci_cmd("set wpm_bgm time format milliseconds");
    if end_ms > start_ms {
        let _ = mci_cmd(&format!("play wpm_bgm from {} to {} repeat", start_ms, end_ms));
    } else if start_ms > 0 {
        let _ = mci_cmd(&format!("play wpm_bgm from {} repeat", start_ms));
    } else {
        let _ = mci_cmd("play wpm_bgm repeat");
    }
}

unsafe fn mci_stop_audio() {
    mci_cmd("stop wpm_bgm");
    mci_cmd("close wpm_bgm");
}

fn read_selected_video() -> Vec<u8> {
    let path = VIDEO_PATH.lock().unwrap().clone().unwrap_or_default();
    if path.is_empty() {
        return Vec::new();
    }
    std::fs::read(&path).unwrap_or_default()
}

unsafe fn set_label(id: i32, text: &str) {
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    if panel.0.is_null() {
        return;
    }
    if let Ok(lbl) = GetDlgItem(Some(panel), id) {
        let _ = SetWindowTextW(lbl, wide(text));
    }
}

unsafe fn set_info(text: &str) {
    set_label(IDC_STATIC_INFO, text);
}

unsafe fn select_file(hwnd: HWND, kind: u8) {
    let mut ofn: OPENFILENAMEW = Default::default();
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = match kind {
        1 => wide("Icons (*.ico)\0*.ico\0All Files\0*.*\0"),
        2 => wide("Audio Files\0*.mp3;*.wav;*.m4a;*.aac;*.wma;*.flac\0All Files\0*.*\0"),
        _ => wide("Video Files\0*.mp4;*.avi;*.mkv;*.mov;*.wmv;*.webm;*.m4v;*.mpg;*.mpeg\0All Files\0*.*\0"),
    };
    ofn.nFilterIndex = 1;
    let mut path_buf: [u16; 512] = [0u16; 512];
    ofn.lpstrFile = PWSTR(path_buf.as_mut_ptr());
    ofn.nMaxFile = 512;
    if GetOpenFileNameW(&mut ofn) == true {
        let end = (0..512).find(|i| path_buf[*i] == 0).unwrap_or(512);
        let path = String::from_utf16_lossy(&path_buf[..end]);
        match kind {
            1 => {
                *ICON_PATH.lock().unwrap() = Some(path.clone());
                set_label(IDC_STATIC_ICON, &format!("الأيقونة: {}", file_name(&path)));
                set_info("تم اختيار الأيقونة ✓");
            }
            2 => {
                *AUDIO_PATH.lock().unwrap() = Some(path.clone());
                set_label(IDC_STATIC_AUDIO, &format!("الصوت: {}", file_name(&path)));
                if let Ok(cb) = GetDlgItem(Some(hwnd), IDC_CB_AUDIO_MODE) {
                    let _ = SendMessageW(cb, CB_SETCURSEL, Some(WPARAM(2)), None);
                }
                set_info("تم اختيار ملف الصوت ✓");
            }
            _ => {
                *VIDEO_PATH.lock().unwrap() = Some(path.clone());
                set_label(IDC_STATIC_VIDEO, &format!("الفيديو: {}", file_name(&path)));
                set_info("تم اختيار الفيديو ✓ — اضغط «تشغيل الخلفية»");
                if let Ok(preview_hwnd) = GetDlgItem(Some(hwnd), IDC_PREVIEW_BOX) {
                    if let Ok(meta) = std::fs::metadata(&path) {
                        let gen = PREVIEW_GEN.fetch_add(1, Ordering::SeqCst) + 1;
                        let info = EmbeddedInfo {
                            exe_path: std::path::PathBuf::from(path),
                            video_offset: 0,
                            video_len: meta.len(),
                            audio_offset: 0,
                            audio_len: 0,
                            audio_start_ms: 0,
                            audio_end_ms: 0,
                            mute: true,
                        };
                        let preview_raw = preview_hwnd.0 as isize;
                        std::thread::spawn(move || unsafe {
                            let preview_hwnd = HWND(preview_raw as *mut core::ffi::c_void);
                            let _ = CoInitializeEx(Some(std::ptr::null()), COINIT_APARTMENTTHREADED);
                            let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
                            play_preview_loop(&info, preview_hwnd, gen);
                            let _ = MFShutdown();
                            CoUninitialize();
                        });
                    }
                }
            }
        }
    }
}

fn audio_mode() -> i32 {
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    unsafe {
        if let Ok(cb) = GetDlgItem(Some(panel), IDC_CB_AUDIO_MODE) {
            return SendMessageW(cb, CB_GETCURSEL, None, None).0 as i32;
        }
    }
    0
}

fn audio_trim_ms() -> (u32, u32) {
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    let read_sec = |id: i32| -> u32 {
        unsafe {
            if let Ok(ed) = GetDlgItem(Some(panel), id) {
                let mut buf = [0u16; 32];
                let n = GetWindowTextW(ed, &mut buf);
                if n > 0 {
                    let s = String::from_utf16_lossy(&buf[..n as usize]);
                    if let Ok(v) = s.trim().parse::<f64>() {
                        if v > 0.0 {
                            return (v * 1000.0) as u32;
                        }
                    }
                }
            }
        }
        0
    };
    (read_sec(IDC_EDIT_START), read_sec(IDC_EDIT_END))
}

fn create_background() {
    log("create: start");
    let video_path = VIDEO_PATH.lock().unwrap().clone().unwrap_or_default();
    if video_path.is_empty() || !std::path::Path::new(&video_path).is_file() {
        unsafe { set_info("اختر ملف فيديو أولاً") };
        return;
    }
    let own = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return,
    };
    if own_embedded_video().is_some() {
        unsafe { set_info("هذا الملف يحتوي فيديو مضمّناً بالفعل") };
        return;
    }
    let stub_data = match std::fs::read(&own) {
        Ok(d) if !d.is_empty() => d,
        _ => {
            unsafe { set_info("تعذر قراءة ملف البرنامج") };
            return;
        }
    };
    unsafe { set_info("جاري إنشاء الخلفية...") };
    let stem = std::path::Path::new(&video_path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "video".to_string());
    let wp_dir = wallpapers_dir();
    let mut out_path = wp_dir.join(format!("{}_wallpaper.exe", stem));
    let mut written = std::fs::write(&out_path, &stub_data).is_ok();
    let mut n = 1;
    while !written && n < 50 {
        n += 1;
        out_path = wp_dir.join(format!("{}_wallpaper {}.exe", stem, n));
        written = std::fs::write(&out_path, &stub_data).is_ok();
    }
    if !written {
        unsafe { set_info("تعذر إنشاء الملف — أغلق النسخة القديمة وحاول") };
        return;
    }
    let icon = ICON_PATH.lock().unwrap().clone().or_else(|| {
        own.parent()
            .map(|d| d.join("wpmagic.ico"))
            .filter(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned())
    });
    if let Some(icon) = icon {
        let ok = patch_icon(out_path.to_string_lossy().as_ref(), &icon);
        log(&format!("icon patch {}", ok));
    }
    let mode = audio_mode();
    let mute_video = mode != 1;
    let custom_audio = if mode == 2 {
        AUDIO_PATH.lock().unwrap().clone().filter(|p| std::path::Path::new(p).is_file())
    } else {
        None
    };
    let (start_ms, end_ms) = audio_trim_ms();
    let video_len = std::fs::metadata(&video_path).map(|m| m.len()).unwrap_or(0);
    let audio_len = custom_audio
        .as_ref()
        .and_then(|p| std::fs::metadata(p).ok().map(|m| m.len()))
        .unwrap_or(0);
    {
        use std::io::Write;
        let mut f = match std::fs::OpenOptions::new().append(true).open(&out_path) {
            Ok(f) => f,
            Err(_) => return,
        };
        if let Ok(mut vf) = std::fs::File::open(&video_path) {
            let _ = std::io::copy(&mut vf, &mut f);
        }
        if let Some(ap) = &custom_audio {
            if let Ok(mut af) = std::fs::File::open(ap) {
                let _ = std::io::copy(&mut af, &mut f);
            }
        }
        let _ = f.write_all(&video_len.to_le_bytes());
        let _ = f.write_all(&audio_len.to_le_bytes());
        let _ = f.write_all(&start_ms.to_le_bytes());
        let _ = f.write_all(&end_ms.to_le_bytes());
        let mut flags: u8 = if mute_video { 1 } else { 0 };
        if audio_len > 0 {
            flags |= 2;
        }
        let _ = f.write_all(&[flags]);
        let _ = f.write_all(MAGIC_V2);
    }
    stop_all_players();
    if let Some(desktop) = desktop_dir() {
        let lnk = desktop.join(format!("{}.lnk", stem));
        create_shortcut(&out_path, &lnk, Some(&out_path));
    }
    unsafe { refresh_wallpapers_list() };
    let _ = std::process::Command::new(&out_path).spawn();
    unsafe {
        set_info(&format!(
            "تم إنشاء {} داخل مجلد Wallpapers ✓\nتم إنشاء اختصار «{}.lnk» على سطح المكتب بأيقونتك",
            file_name(&out_path.to_string_lossy()),
            stem
        ));
    }
}

fn patch_icon(exe: &str, ico: &str) -> bool {
    let ico_data = match std::fs::read(ico) {
        Ok(d) => d,
        Err(_) => return false,
    };
    if ico_data.len() < 6 || ico_data[0] != 0 || ico_data[1] != 0 || ico_data[2] != 1 || ico_data[3] != 0 {
        return false;
    }
    let count = u16::from_le_bytes([ico_data[4], ico_data[5]]) as usize;
    if count == 0 || 6 + count * 16 > ico_data.len() {
        return false;
    }
    unsafe {
        let handle = match BeginUpdateResourceW(wide(exe), false) {
            Ok(h) => h,
            Err(_) => return false,
        };
        let mut group: Vec<u8> = Vec::new();
        group.extend_from_slice(&[0u8, 26, 0, 0, 0, 0, 0, 0, 0, 0]);
        group.extend_from_slice(&[0u8; 6]);
        group.extend_from_slice(&[0u8; 5]);
        group.extend_from_slice(&[0u8; 5]);
        for i in 0..count {
            let e = 6 + i * 16;
            let bytes = u32::from_le_bytes([ico_data[e], ico_data[e + 1], ico_data[e + 2], ico_data[e + 3]]) as usize;
            let off =
                u32::from_le_bytes([ico_data[e + 4], ico_data[e + 5], ico_data[e + 6], ico_data[e + 7]]) as usize;
            if off + bytes as usize > ico_data.len() {
                let _ = EndUpdateResourceW(handle, true);
                return false;
            }
            let id = (i + 1) as u16;
            let _ = UpdateResourceW(
                handle,
                RT_ICON,
                PCWSTR(id as usize as *const u16),
                0,
                Some(ico_data[off..off + bytes as usize].as_ptr() as *const core::ffi::c_void),
                bytes as u32,
            );
            let mut img: Vec<u8> = Vec::with_capacity(32);
            img.extend_from_slice(&32u32.to_le_bytes());
            img.extend_from_slice(&u32::from(ico_data[e + 8]).to_le_bytes());
            img.extend_from_slice(&u32::from(ico_data[e + 10]).to_le_bytes());
            img.extend_from_slice(&0u32.to_le_bytes());
            img.extend_from_slice(&0u32.to_le_bytes());
            img.extend_from_slice(&1u16.to_le_bytes());
            img.extend_from_slice(&32u16.to_le_bytes());
            img.extend_from_slice(&bytes.to_le_bytes());
            img.extend_from_slice(&off.to_le_bytes());
            group.extend_from_slice(&img);
        }
        let _ = UpdateResourceW(
            handle,
            RT_GROUP_ICON,
            PCWSTR(1usize as *const u16),
            0,
            Some(group.as_ptr() as *const core::ffi::c_void),
            group.len() as u32,
        );
        let _ = EndUpdateResourceW(handle, false);
    }
    true
}

fn mute_checked() -> bool {
    unsafe {
        let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
        if let Ok(chk) = GetDlgItem(Some(panel), IDC_CHK_MUTE) {
            return SendMessageW(chk, BM_GETCHECK, None, None).0 != 0;
        }
    }
    true
}

fn play_selected() {
    let video_path = VIDEO_PATH.lock().unwrap().clone().unwrap_or_default();
    if video_path.is_empty() || !std::path::Path::new(&video_path).is_file() {
        unsafe { set_info("اختر ملف فيديو أولاً") };
        return;
    }
    let video_len = std::fs::metadata(&video_path).map(|m| m.len()).unwrap_or(0);
    if video_len == 0 {
        unsafe { set_info("ملف الفيديو فارغ") };
        return;
    }
    let mode = audio_mode();
    let mute = mode != 1;
    let custom_audio = if mode == 2 {
        AUDIO_PATH.lock().unwrap().clone().filter(|p| std::path::Path::new(p).is_file())
    } else {
        None
    };
    let (start_ms, end_ms) = audio_trim_ms();
    stop_all_players();
    for _ in 0..20 {
        if !PLAYING.load(Ordering::SeqCst) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if PLAYING.swap(true, Ordering::SeqCst) {
        return;
    }
    PAUSED.store(false, Ordering::SeqCst);
    unsafe { set_info("جاري تشغيل الخلفية...") };
    let info = EmbeddedInfo {
        exe_path: std::path::PathBuf::from(video_path),
        video_offset: 0,
        video_len,
        audio_offset: 0,
        audio_len: 0,
        audio_start_ms: start_ms,
        audio_end_ms: end_ms,
        mute,
    };
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(Some(std::ptr::null()), COINIT_APARTMENTTHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
        if let Some(ap) = &custom_audio {
            mci_play_audio(ap, start_ms, end_ms);
        }
        play_video(&info, None);
        mci_stop_audio();
        let _ = MFShutdown();
        CoUninitialize();
        PLAYING.store(false, Ordering::SeqCst);
        set_info("تم إيقاف الخلفية");
    });
}

unsafe fn start_selected_preview() {
    let gen = PREVIEW_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let exes = background_exes();
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    let idx = if let Ok(lb) = GetDlgItem(Some(panel), IDC_LB_WALLPAPERS as i32) {
        SendMessageW(lb, LB_GETCURSEL, None, None).0 as i32
    } else {
        -1
    };
    if idx < 0 || (idx as usize) >= exes.len() {
        return;
    }
    let path = exes[idx as usize].clone();
    let Some(info) = read_embedded_info(&path) else {
        return;
    };
    let Ok(preview_hwnd) = GetDlgItem(Some(panel), IDC_PREVIEW_BOX) else {
        return;
    };
    let preview_raw = preview_hwnd.0 as isize;
    std::thread::spawn(move || unsafe {
        let preview_hwnd = HWND(preview_raw as *mut core::ffi::c_void);
        let _ = CoInitializeEx(Some(std::ptr::null()), COINIT_APARTMENTTHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
        play_preview_loop(&info, preview_hwnd, gen);
        let _ = MFShutdown();
        CoUninitialize();
    });
}

unsafe fn attach_to_desktop(hwnd: HWND, w: i32, h: i32) {
    if let Ok(progman) = FindWindowW(wide("Progman"), PCWSTR(std::ptr::null())) {
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0), LPARAM(0), SMTO_NORMAL, 1000, None);
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0x0D), LPARAM(1), SMTO_NORMAL, 1000, None);
    }

    // Preferred: the WorkerW that sits directly after the desktop-icon window
    // in Z-order. That is the layer between the wallpaper and the icons.
    FOUND_DEFVIEW.store(0, Ordering::SeqCst);
    let _ = EnumWindows(Some(enum_find_defview), LPARAM(0));
    let def_top = FOUND_DEFVIEW.load(Ordering::SeqCst);

    let mut worker: Option<HWND> = None;
    if def_top != 0 {
        let def_hwnd = HWND(def_top as *mut core::ffi::c_void);
        if let Ok(next) =
            FindWindowExW(None, Some(def_hwnd), wide("WorkerW"), PCWSTR(std::ptr::null()))
        {
            if IsWindowVisible(next) == true {
                worker = Some(next);
            }
        }
    }
    if worker.is_none() {
        FOUND_WORKERW.store(0, Ordering::SeqCst);
        let _ = EnumWindows(Some(enum_find_workerw), LPARAM(0));
        let ww = FOUND_WORKERW.load(Ordering::SeqCst);
        if ww != 0 {
            worker = Some(HWND(ww as *mut core::ffi::c_void));
        }
    }
    let worker = match worker {
        Some(w) => w,
        None => {
            log("WorkerW not found");
            return;
        }
    };

    let res = SetParent(hwnd, Some(worker));
    // Turn it into a real child so the desktop composites and clips it.
    let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    let new_style = (style & !(WS_POPUP.0 as isize)) | WS_CHILD.0 as isize;
    SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
    let _ = SetWindowPos(hwnd, None, 0, 0, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let mut r = RECT::default();
    let _ = GetWindowRect(worker, &mut r);
    log(&format!(
        "attached to WorkerW {:?} ok={} rect=({},{})-({},{})",
        worker.0, res.is_ok(), r.left, r.top, r.right, r.bottom
    ));
}

unsafe fn is_desktop_occluded() -> bool {
    if let Ok(state) = SHQueryUserNotificationState() {
        if state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
            return true;
        }
    }
    let fg = GetForegroundWindow();
    if !fg.0.is_null() && IsZoomed(fg) == true {
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, &mut buf);
        if n > 0 {
            let cls = String::from_utf16_lossy(&buf[..n as usize]);
            if cls != "Progman" && cls != "WorkerW" {
                return true;
            }
        }
    }
    false
}

unsafe fn play_video(info: &EmbeddedInfo, _unused: Option<()>) {
    let mute = info.mute;
    let wc = WNDCLASSW {
        style: WNDCLASS_STYLES(0),
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: HINSTANCE(std::ptr::null_mut()),
        hIcon: HICON(std::ptr::null_mut()),
        hCursor: HCURSOR(std::ptr::null_mut()),
        hbrBackground: HBRUSH(std::ptr::null_mut()),
        lpszMenuName: PCWSTR(std::ptr::null()),
        lpszClassName: wide("WPMAGIC"),
    };
    let _ = RegisterClassW(&wc);

    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let title = PLAYER_TITLE.lock().unwrap().clone().unwrap_or_else(|| "WPMAGIC".to_string());
    let hwnd = match CreateWindowExW(
        WINDOW_EX_STYLE(0),
        wide("WPMAGIC"),
        wide(&title),
        WS_POPUP,
        0,
        0,
        sw,
        sh,
        None,
        None,
        Some(HINSTANCE(std::ptr::null_mut())),
        None,
    ) {
        Ok(h) => h,
        Err(e) => {
            log(&format!("window fail {:?}", e));
            return;
        }
    };
    attach_to_desktop(hwnd, sw, sh);
    let _ = ShowWindow(hwnd, SW_SHOW);

    // Tray icon so the wallpaper can always be stopped: right-click -> Exit.
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = TRAY_MSG;
    nid.hIcon = app_icon();
    let tip: Vec<u16> = "WPMAGIC - right click to stop".encode_utf16().collect();
    let n = tip.len().min(127);
    nid.szTip[..n].copy_from_slice(&tip[..n]);
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    log("tray icon added");

    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
    let mut device: Option<ID3D11Device> = None;
    let mut ctx: Option<ID3D11DeviceContext> = None;
    let mut swapchain: Option<IDXGISwapChain> = None;
    let adapter: Option<&IDXGIAdapter> = None;
    let mut desc: DXGI_SWAP_CHAIN_DESC = Default::default();
    desc.BufferDesc.Width = sw as u32;
    desc.BufferDesc.Height = sh as u32;
    desc.BufferDesc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    desc.SampleDesc.Count = 1;
    desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    desc.BufferCount = 1;
    desc.OutputWindow = hwnd;
    desc.Windowed = BOOL(1);
    desc.SwapEffect = DXGI_SWAP_EFFECT_DISCARD;
    if let Err(e) = D3D11CreateDeviceAndSwapChain(
        adapter,
        D3D_DRIVER_TYPE_HARDWARE,
        HMODULE(std::ptr::null_mut()),
        flags,
        None,
        D3D11_SDK_VERSION,
        Some(&desc),
        Some(&mut swapchain),
        Some(&mut device),
        None,
        Some(&mut ctx),
    ) {
        log(&format!("d3d fail {:?}", e));
        return;
    }
    let swap = match swapchain {
        Some(s) => s,
        None => return,
    };
    let ctx = match ctx {
        Some(c) => c,
        None => return,
    };
    let dev = match device {
        Some(d) => d,
        None => return,
    };
    let backbuffer: ID3D11Texture2D = match swap.GetBuffer(0) {
        Ok(b) => b,
        Err(e) => {
            log(&format!("getbuffer fail {:?}", e));
            return;
        }
    };
    log("d3d ok");

    let video_device: ID3D11VideoDevice = match dev.cast() {
        Ok(v) => v,
        Err(e) => {
            log(&format!("videodevice fail {:?}", e));
            return;
        }
    };
    let video_ctx: ID3D11VideoContext = match ctx.cast() {
        Ok(v) => v,
        Err(e) => {
            log(&format!("videoctx fail {:?}", e));
            return;
        }
    };

    let mut quit = false;
    'outer: loop {
        let mut attrs: Option<IMFAttributes> = None;
        let _ = MFCreateAttributes(std::ptr::addr_of_mut!(attrs), 1);
        let attrs = match attrs {
            Some(a) => a,
            None => return,
        };
        // Audio playback is handled by the video stream only; selecting the audio
        // stream here just prevents the decoder from stalling on audio-less setups.
        let _ = attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
        let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
        let _ = attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
        let stream = match FileSliceStream::open(&info.exe_path, info.video_offset, info.video_len) {
            Some(s) => s,
            None => {
                log("FileSliceStream fail");
                return;
            }
        };
        let byte_stream = match MFCreateMFByteStreamOnStream(&stream) {
            Ok(b) => b,
            Err(e) => {
                log(&format!("bytestream fail {:?}", e));
                return;
            }
        };
        let reader = match MFCreateSourceReaderFromByteStream(&byte_stream, &attrs) {
            Ok(r) => r,
            Err(e) => {
                log(&format!("reader fail {:?}", e));
                return;
            }
        };
        // The source reader can order the audio stream first, so locate the
        // actual video stream instead of assuming index 0.
        let mut vstream: Option<u32> = None;
        let mut vw = 0u32;
        let mut vh = 0u32;
        let mut fps_num: u32 = 30;
        let mut fps_den: u32 = 1;
        for idx in 0..16u32 {
            match reader.GetNativeMediaType(idx, 0) {
                Ok(mt) => {
                    let is_video = mt
                        .GetGUID(&MF_MT_MAJOR_TYPE)
                        .map(|g| g == MFMediaType_Video)
                        .unwrap_or(false);
                    if is_video {
                        if let Ok(size) = mt.GetUINT64(&MF_MT_FRAME_SIZE) {
                            vw = (size >> 32) as u32;
                            vh = (size & 0xFFFF_FFFF) as u32;
                        }
                        if let Ok(rate) = mt.GetUINT64(&MF_MT_FRAME_RATE) {
                            let n = (rate >> 32) as u32;
                            let d = (rate & 0xFFFF_FFFF) as u32;
                            if n > 0 && d > 0 {
                                fps_num = n;
                                fps_den = d;
                            }
                        }
                        vstream = Some(idx);
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let vs = match vstream {
            Some(i) => i,
            None => {
                log("no video stream");
                return;
            }
        };
        if vw == 0 || vh == 0 {
            log("video size unknown");
            return;
        }
        let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
        let _ = reader.SetStreamSelection(vs, true);

        // Ask the decoder for an uncompressed format it can actually produce.
        let mut fmt = DXGI_FORMAT_NV12;
        let mut stride = vw;
        let mut chosen = "NV12";
        let mut ok = false;
        for (sub, f, s, name) in [
            (&MFVideoFormat_NV12, DXGI_FORMAT_NV12, vw, "NV12"),
            (&MFVideoFormat_P010, DXGI_FORMAT_P010, vw * 2, "P010"),
            (&MFVideoFormat_YUY2, DXGI_FORMAT_YUY2, vw * 2, "YUY2"),
            (&MFVideoFormat_RGB32, DXGI_FORMAT_B8G8R8A8_UNORM, vw * 4, "RGB32"),
        ] {
            if let Ok(mt) = MFCreateMediaType() {
                let _ = mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video);
                let _ = mt.SetGUID(&MF_MT_SUBTYPE, sub);
                let _ = mt.SetUINT64(&MF_MT_FRAME_SIZE, ((vw as u64) << 32) | vh as u64);
                let _ = mt.SetUINT64(&MF_MT_FRAME_RATE, ((fps_num as u64) << 32) | fps_den as u64);
                let _ = mt.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1u64);
                let _ = mt.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32);
                if reader.SetCurrentMediaType(vs, None, &mt).is_ok() {
                    fmt = f;
                    stride = s;
                    chosen = name;
                    ok = true;
                    break;
                }
            }
        }
        if !ok {
            log("no supported output format");
            return;
        }
        log(&format!(
            "video stream={} display={}x{} fps={}/{} fmt={} stride={} mute={}",
            vs, vw, vh, fps_num, fps_den, chosen, stride, mute
        ));

        // Read the first frame before sizing the texture: decoders usually emit
        // a taller (macroblock-aligned) surface than the visible frame.
        let mut first: Option<IMFSample> = None;
        let mut first_tries = 0;
        while first.is_none() {
            let mut sample: Option<IMFSample> = None;
            let mut actual = 0u32;
            let mut flags = 0u32;
            let mut ts = 0i64;
            let hr = reader.ReadSample(vs, 0, Some(&mut actual), Some(&mut flags), Some(&mut ts), Some(&mut sample));
            if hr.is_err() {
                first_tries += 1;
                if first_tries > 20 {
                    log(&format!("read fail {:?}", hr));
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            first = sample;
        }
        let first = match first {
            Some(s) => s,
            None => {
                log("no frames");
                return;
            }
        };

        // Actual decoder surface size (>= visible size).
        let mut dw = vw;
        let mut dh = vh;
        if let Ok(mt) = reader.GetCurrentMediaType(vs) {
            if let Ok(size) = mt.GetUINT64(&MF_MT_FRAME_SIZE) {
                let w = (size >> 32) as u32;
                let h = (size & 0xFFFF_FFFF) as u32;
                if w > 0 && h > 0 {
                    dw = w;
                    dh = h;
                }
            }
            if let Ok(s) = mt.GetUINT32(&MF_MT_DEFAULT_STRIDE) {
                let cand = s & 0x7FFF_FFFF;
                if cand >= dw && cand <= dw * 8 {
                    stride = cand;
                }
            }
        }
        let mut tex_h = dh;
        if let Ok(mb) = first.ConvertToContiguousBuffer() {
            let len = mb.GetCurrentLength().unwrap_or(0) as u64;
            if len > 0 && stride > 0 {
                let aligned = (len * 2) / (3 * stride as u64);
                if aligned >= dh as u64 && aligned <= dh as u64 + 64 {
                    tex_h = aligned as u32;
                }
            }
        }
        if dw < vw || tex_h < vh {
            dw = vw;
            tex_h = vh;
        }
        log(&format!(
            "decoder surface={}x{} visible={}x{} stride={}",
            dw, tex_h, vw, vh, stride
        ));

        let mut td = D3D11_TEXTURE2D_DESC::default();
        td.Width = dw;
        td.Height = tex_h;
        td.MipLevels = 1;
        td.ArraySize = 1;
        td.Format = fmt;
        td.SampleDesc.Count = 1;
        td.Usage = D3D11_USAGE_DEFAULT;
        td.BindFlags = (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32;
        let mut tex_opt: Option<ID3D11Texture2D> = None;
        if let Err(e) = dev.CreateTexture2D(&td, None, Some(&mut tex_opt)) {
            log(&format!("texture fail {:?}", e));
            return;
        }
        let tex = match tex_opt {
            Some(t) => t,
            None => return,
        };

        let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: DXGI_RATIONAL {
                Numerator: fps_num,
                Denominator: fps_den,
            },
            InputWidth: dw,
            InputHeight: tex_h,
            OutputFrameRate: DXGI_RATIONAL {
                Numerator: fps_num,
                Denominator: fps_den,
            },
            OutputWidth: sw as u32,
            OutputHeight: sh as u32,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
        };
        let enumerator = match video_device.CreateVideoProcessorEnumerator(&content) {
            Ok(e) => e,
            Err(e) => {
                log(&format!("vpenum fail {:?}", e));
                return;
            }
        };
        let processor = match video_device.CreateVideoProcessor(&enumerator, 0) {
            Ok(p) => p,
            Err(e) => {
                log(&format!("vp fail {:?}", e));
                return;
            }
        };
        let mut out_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC::default();
        out_desc.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2D;
        out_desc.Anonymous.Texture2D = D3D11_TEX2D_VPOV { MipSlice: 0 };
        let mut out_view_opt: Option<ID3D11VideoProcessorOutputView> = None;
        if let Err(e) =
            video_device.CreateVideoProcessorOutputView(&backbuffer, &enumerator, &out_desc, Some(&mut out_view_opt))
        {
            log(&format!("vpout fail {:?}", e));
            return;
        }
        let out_view = match out_view_opt {
            Some(v) => v,
            None => return,
        };

        let mut in_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC::default();
        in_desc.ViewDimension = D3D11_VPIV_DIMENSION_TEXTURE2D;
        in_desc.Anonymous.Texture2D = D3D11_TEX2D_VPIV {
            MipSlice: 0,
            ArraySlice: 0,
        };
        let mut in_view_opt: Option<ID3D11VideoProcessorInputView> = None;
        if let Err(e) =
            video_device.CreateVideoProcessorInputView(&tex, &enumerator, &in_desc, Some(&mut in_view_opt))
        {
            log(&format!("vpin fail {:?}", e));
            return;
        }
        let in_view = match in_view_opt {
            Some(v) => v,
            None => return,
        };
        if dw != vw || tex_h != vh {
            // Crop the decoder's padding so only the visible frame is scaled.
            let r = RECT {
                left: 0,
                top: 0,
                right: vw as i32,
                bottom: vh as i32,
            };
            video_ctx.VideoProcessorSetStreamSourceRect(&processor, 0, true, Some(&r));
        }
        let trim_every = 15u32;
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);

        let mut frames: u32 = 0;
        let mut errors: u32 = 0;
        let mut start_time: Option<std::time::Instant> = None;
        let mut media_start: i64 = 0;
        let mut pending: Option<IMFSample> = Some(first);
        loop {
            // Pump window/tray messages every frame so Exit always works.
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) == true {
                if msg.message == WM_QUIT {
                    quit = true;
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if quit {
                break;
            }
            if PAUSED.load(Ordering::SeqCst) || is_desktop_occluded() {
                if is_desktop_occluded() && !PAUSED.load(Ordering::SeqCst) {
                    SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
                    while !quit && !PAUSED.load(Ordering::SeqCst) && is_desktop_occluded() {
                        let mut m: MSG = std::mem::zeroed();
                        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) == true {
                            if m.message == WM_QUIT {
                                quit = true;
                                break;
                            }
                            let _ = TranslateMessage(&m);
                            DispatchMessageW(&m);
                        }
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    start_time = None;
                    continue;
                }
                std::thread::sleep(Duration::from_millis(80));
                start_time = None;
                continue;
            }

            let sample = if let Some(s) = pending.take() {
                s
            } else {
                let mut sample: Option<IMFSample> = None;
                let mut actual: u32 = 0;
                let mut flags: u32 = 0;
                let mut ts: i64 = 0;
                let hr = reader.ReadSample(
                    vs,
                    0,
                    Some(&mut actual),
                    Some(&mut flags),
                    Some(&mut ts),
                    Some(&mut sample),
                );
                if hr.is_err() {
                    errors += 1;
                    if errors == 1 {
                        log(&format!("read fail {:?}", hr));
                    }
                    if errors > 20 {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                errors = 0;
                match sample {
                    Some(s) => s,
                    None => break,
                }
            };
            frames += 1;
            if frames == 5 || frames % trim_every == 0 {
                SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }

            let st = sample.GetSampleTime().unwrap_or(0);
            if start_time.is_none() {
                start_time = Some(std::time::Instant::now());
                media_start = st;
            }
            let target = Duration::from_micros(((st - media_start).max(0) / 10) as u64);
            if let Some(t0) = start_time {
                let elapsed = t0.elapsed();
                if target > elapsed {
                    std::thread::sleep(target - elapsed);
                }
            }

            // The video always keeps playing; pausing on shell state misfired on
            // our own full-screen wallpaper window and froze the frame.


            if let Ok(mb) = sample.ConvertToContiguousBuffer() {
                let mut ptr: *mut u8 = std::ptr::null_mut();
                if mb.Lock(&mut ptr, None, None).is_ok() {
                    if !ptr.is_null() {
                        ctx.UpdateSubresource(
                            &tex,
                            0,
                            None,
                            ptr as *const core::ffi::c_void,
                            stride,
                            stride * tex_h,
                        );
                    }
                    let _ = mb.Unlock();
                }
            }

            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM::default();
            stream.Enable = BOOL(1);
            stream.pInputSurface = core::mem::ManuallyDrop::new(Some(in_view.clone()));
            let mut streams = [stream];
            let blt = video_ctx.VideoProcessorBlt(&processor, &out_view, 0, &streams);
            let _ = core::mem::ManuallyDrop::take(&mut streams[0].pInputSurface);
            if let Err(e) = blt {
                if frames == 1 {
                    log(&format!("blt fail {:?}", e));
                }
            }
            let _ = swap.Present(0, DXGI_PRESENT(0));
        }
        if quit {
            break 'outer;
        }
        std::thread::sleep(Duration::from_millis(30));
    }

    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    let _ = DestroyWindow(hwnd);
    log("wallpaper stopped");
}

unsafe fn toggle_auto_startup() {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        REG_SZ,
    };
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let val_name = wide("FeatherDesk");
    let wallpaper_val_name = wide("FeatherDeskWallpaper");
    let legacy_val_name = wide("ap0f_wallpaper");
    let mut hkey = HKEY::default();
    if RegCreateKeyW(HKEY_CURRENT_USER, subkey, &mut hkey).is_ok() {
        let mut sz = 0u32;
        let exists = RegQueryValueExW(hkey, val_name, None, None, None, Some(&mut sz)).is_ok();
        if exists {
            let _ = RegDeleteValueW(hkey, val_name);
            let _ = RegDeleteValueW(hkey, wallpaper_val_name);
            let _ = RegDeleteValueW(hkey, legacy_val_name);
            set_info("تم إيقاف التشغيل التلقائي مع ويندوز");
        } else if let (Some(selected), Ok(exe)) = (selected_wallpaper_path(), std::env::current_exe()) {
            let _ = RegDeleteValueW(hkey, legacy_val_name);
            let write_value = |name, path: &std::path::Path| {
                let cmd = format!("\"{}\"", path.to_string_lossy());
                let mut w: Vec<u16> = cmd.encode_utf16().collect();
                w.push(0);
                let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
                RegSetValueExW(hkey, name, Some(0), REG_SZ, Some(bytes)).is_ok()
            };
            let panel_ok = write_value(val_name, &exe);
            let wallpaper_ok = write_value(wallpaper_val_name, &selected);
            if panel_ok && wallpaper_ok {
                set_info(if LANG_AR.load(Ordering::SeqCst) { "سيعمل التطبيق والخلفية عند بدء ويندوز" } else { "The app and selected wallpaper will start with Windows" });
            } else if panel_ok {
                set_info(if LANG_AR.load(Ordering::SeqCst) { "سيعمل التطبيق عند بدء ويندوز؛ اختر خلفية لتشغيلها تلقائياً" } else { "App startup enabled; select a wallpaper first to start it too" });
            } else {
                set_info(if LANG_AR.load(Ordering::SeqCst) { "تعذر تفعيل التشغيل التلقائي" } else { "Could not enable auto startup" });
            }
        } else {
            set_info(if LANG_AR.load(Ordering::SeqCst) { "اختر خلفية من القائمة أولاً" } else { "Select a wallpaper from the list first" });
        }
        let _ = RegCloseKey(hkey);
    }
}

fn selected_wallpaper_path() -> Option<std::path::PathBuf> {
    let panel = HWND(PANEL.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    let lb = unsafe { GetDlgItem(Some(panel), IDC_LB_WALLPAPERS as i32).ok()? };
    let idx = unsafe { SendMessageW(lb, LB_GETCURSEL, None, None).0 as i32 };
    let exes = background_exes();
    if idx >= 0 { exes.get(idx as usize).cloned() } else { None }
}

unsafe fn apply_theme(hwnd: HWND, dark: bool) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let val = BOOL(if dark { 1 } else { 0 });
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &val as *const _ as *const core::ffi::c_void,
        std::mem::size_of::<BOOL>() as u32,
    );
    let col = if dark { 0x001E1E1E } else { 0x00F7F6F2 };
    let brush = CreateSolidBrush(COLORREF(col));
    PANEL_BG.store(brush.0 as isize, Ordering::SeqCst);
    let _ = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush.0 as isize);

    if let Ok(btn) = GetDlgItem(Some(hwnd), IDC_BTN_THEME as i32) {
        let ar = LANG_AR.load(Ordering::SeqCst);
        let txt = if dark {
            if ar { "☀ فاتح" } else { "☀ Light" }
        } else if ar {
            "🌙 داكن"
        } else {
            "🌙 Dark"
        };
        let _ = SetWindowTextW(btn, wide(txt));
    }

    if let Ok(hmod) = windows::Win32::System::LibraryLoader::GetModuleHandleW(wide("uxtheme.dll")) {
        if let Some(proc) = windows::Win32::System::LibraryLoader::GetProcAddress(
            hmod,
            windows::core::PCSTR(b"SetWindowTheme\0".as_ptr()),
        ) {
            type SetWindowThemeFn = unsafe extern "system" fn(HWND, PCWSTR, PCWSTR) -> HRESULT;
            let set_theme: SetWindowThemeFn = std::mem::transmute(proc);
            let theme_name = if dark { wide("DarkMode_Explorer") } else { wide("") };
            unsafe extern "system" fn enum_child(child: HWND, l: LPARAM) -> BOOL {
                let f: SetWindowThemeFn = std::mem::transmute(l.0 as usize);
                let dark = DARK_THEME.load(Ordering::SeqCst);
                let _ = f(child, if dark { wide("DarkMode_Explorer") } else { wide("") }, PCWSTR(std::ptr::null()));
                BOOL(1)
            }
            let _ = set_theme(hwnd, theme_name, PCWSTR(std::ptr::null()));
            let _ = EnumChildWindows(Some(hwnd), Some(enum_child), LPARAM(proc as usize as isize));
        }
    }
    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
}

unsafe fn monitor_refresh_hz() -> u32 {
    use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
    let mut dm = DEVMODEW::default();
    dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if EnumDisplaySettingsW(PCWSTR(std::ptr::null()), ENUM_CURRENT_SETTINGS, &mut dm) == true && dm.dmDisplayFrequency > 0 {
        dm.dmDisplayFrequency
    } else {
        60
    }
}

unsafe fn open_online_library(_hwnd: HWND) {
    let cls = wide("AP0F_LIBRARY");
    let wc = WNDCLASSW {
        style: WNDCLASS_STYLES(0),
        lpfnWndProc: Some(library_wnd_proc),
        hInstance: HINSTANCE(std::ptr::null_mut()),
        hbrBackground: CreateSolidBrush(COLORREF(if DARK_THEME.load(Ordering::SeqCst) { 0x001E1E1E } else { 0x00F7F6F2 })),
        lpszClassName: cls,
        ..Default::default()
    };
    let _ = RegisterClassW(&wc);
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let (w, h) = (720, 480);
    let Ok(win) = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        cls,
        wide("ap0f wallpaper — Library (© ap0f)"),
        WINDOW_STYLE(0x00CE0000),
        (sw - w) / 2,
        (sh - h) / 2,
        w,
        h,
        None,
        None,
        None,
        None,
    ) else {
        return;
    };
    let f = make_font(15, FW_NORMAL.0);
    let _ = make_ctl(Some(win), "EDIT", "", 0x50810000, 16, 16, 360, 28, 0x3001, f);
    let cb_cat = make_ctl(Some(win), "COMBOBOX", "", 0x50200003, 386, 16, 150, 140, 0x3002, f);
    for c in ["All", "Anime", "Cars", "Girls", "Gaming", "Nature", "Abstract"] {
        let mut v: Vec<u16> = c.encode_utf16().collect();
        v.push(0);
        let _ = SendMessageW(cb_cat, CB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
    }
    let _ = SendMessageW(cb_cat, CB_SETCURSEL, Some(WPARAM(0)), None);
    let _ = make_ctl(Some(win), "BUTTON", "Search / Filter", 0x50000000, 546, 16, 150, 28, 0x3003, f);

    let lb = make_ctl(Some(win), "LISTBOX", "", 0x50A10101, 16, 56, 430, 320, 0x3004, f);
    let _ = make_ctl(Some(win), "STATIC", "", 0x50800000, 456, 56, 240, 160, 0x3007, f);
    for item in [
        "[Anime | 4K | Video] Ghost of Tsushima — ap0f",
        "[Cars | 4K | Video] Nissan Skyline Pink Petals — ap0f",
        "[Anime | 1080p | Video] Cyberpunk Edgerunners — ap0f",
        "[Girls | 4K | Video] Neon Samurai Girl — ap0f",
        "[Cars | 4K | Video] Porsche 911 GT3 RS Night — ap0f",
        "[Gaming | 2K | Video] Elden Ring Erdtree — ap0f",
        "[Nature | 4K | Photo] Alpine Night Sky — ap0f",
        "[Abstract | 4K | Interactive] Neon Waves — ap0f",
        "[Anime | 4K | Video] Demon Slayer Hinokami — ap0f",
        "[Cars | 2K | Video] BMW M4 Rainy Drift — ap0f",
    ] {
        let mut v: Vec<u16> = item.encode_utf16().collect();
        v.push(0);
        let _ = SendMessageW(lb, LB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
    }
    let _ = make_ctl(Some(win), "BUTTON", "⬇ Download to PC", 0x50000000, 16, 390, 165, 38, 0x3005, f);
    let _ = make_ctl(Some(win), "BUTTON", "⚡ Auto-Make (.exe)", 0x50000000, 189, 390, 165, 38, 0x3006, f);
    let _ = make_ctl(Some(win), "BUTTON", "▶ Apply (No .exe)", 0x50000000, 362, 390, 165, 38, 0x3009, f);
    let _ = make_ctl(Some(win), "BUTTON", "◀ Prev", 0x50000000, 535, 390, 78, 38, 0x300A, f);
    let _ = make_ctl(Some(win), "BUTTON", "Next ▶", 0x50000000, 620, 390, 76, 38, 0x300B, f);
    let _ = ShowWindow(win, SW_SHOW);
}

unsafe extern "system" fn library_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_COMMAND {
        let id = (wparam.0 & 0xFFFF) as u32;
        if id == 0x3003 || id == 0x300A || id == 0x300B {
            if id == 0x300A {
                let p = LIB_PAGE.load(Ordering::SeqCst);
                if p > 1 {
                    LIB_PAGE.store(p - 1, Ordering::SeqCst);
                }
            } else if id == 0x300B {
                LIB_PAGE.fetch_add(1, Ordering::SeqCst);
            } else {
                LIB_PAGE.store(1, Ordering::SeqCst);
            }
            let page = LIB_PAGE.load(Ordering::SeqCst);
            let mut q_buf = [0u16; 128];
            let q_str = if let Ok(ed) = GetDlgItem(Some(hwnd), 0x3001) {
                let n = GetWindowTextW(ed, &mut q_buf) as usize;
                String::from_utf16_lossy(&q_buf[..n]).trim().replace(' ', "+")
            } else {
                String::new()
            };
            let tmp = std::env::temp_dir().join("ap0f_catalog.json");
            let url = if q_str.is_empty() {
                format!("https://wallhaven.cc/api/v1/search?sorting=toplist&purity=100&page={}", page)
            } else {
                format!("https://wallhaven.cc/api/v1/search?q={}&purity=100&page={}", q_str, page)
            };
            if let Ok(lb) = GetDlgItem(Some(hwnd), 0x3004) {
                let _ = SendMessageW(lb, LB_RESETCONTENT, None, None);
                let mut urls = LIB_URLS.lock().unwrap();
                urls.clear();
                let mut add_url = |img_url: String| {
                    let n = urls.len() + 1;
                    let ext = img_url.rsplit('.').next().unwrap_or("jpg");
                    let ext = if ext.len() <= 4 { ext } else { "jpg" };
                    let label = format!("ap0f_wallpaper_{}.{}", n, ext);
                    urls.push(img_url);
                    let mut v: Vec<u16> = label.encode_utf16().collect();
                    v.push(0);
                    let _ = SendMessageW(lb, LB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
                };
                if URLDownloadToFileW(std::ptr::null_mut(), wide(&url), wide(&tmp.to_string_lossy()), 0, std::ptr::null_mut()).is_ok() {
                    if let Ok(json) = std::fs::read_to_string(&tmp) {
                        for part in json.split("\"path\":\"").skip(1).take(30) {
                            if let Some(end) = part.find('"') {
                                add_url(part[..end].replace("\\/", "/"));
                            }
                        }
                    }
                }
                let ac_url = format!(
                    "https://wall.alphacoders.com/api2.0/get.php?auth=2cb97b6a7a77f0580b5326bf4cae2d29&method=search&term={}&page={}",
                    if q_str.is_empty() { "anime" } else { &q_str },
                    page
                );
                if URLDownloadToFileW(std::ptr::null_mut(), wide(&ac_url), wide(&tmp.to_string_lossy()), 0, std::ptr::null_mut()).is_ok() {
                    if let Ok(json) = std::fs::read_to_string(&tmp) {
                        for part in json.split("\"url_image\":\"").skip(1).take(30) {
                            if let Some(end) = part.find('"') {
                                add_url(part[..end].replace("\\/", "/"));
                            }
                        }
                    }
                }
            }
        } else if id == 0x3005 || id == 0x3006 || id == 0x3009 {
            if let Ok(lb) = GetDlgItem(Some(hwnd), 0x3004) {
                let idx = SendMessageW(lb, LB_GETCURSEL, None, None).0 as i32;
                let sel_url = {
                    let urls = LIB_URLS.lock().unwrap();
                    if idx >= 0 && (idx as usize) < urls.len() {
                        Some(urls[idx as usize].clone())
                    } else {
                        None
                    }
                };
                if let Some(sel_url) = sel_url {
                    let ext = sel_url.rsplit('.').next().unwrap_or("jpg");
                    let ext = if ext.len() <= 4 { ext } else { "jpg" };
                    let fname = format!("ap0f_wallpaper_{}.{}", idx + 1, ext);
                    let dest = wallpapers_dir().join(&fname);
                    if URLDownloadToFileW(
                        std::ptr::null_mut(),
                        wide(&sel_url),
                        wide(&dest.to_string_lossy()),
                        0,
                        std::ptr::null_mut(),
                    )
                    .is_ok()
                    {
                        if id == 0x3009 {
                            let _ = set_wallpaper(&dest.to_string_lossy());
                            set_info(&format!("تم تطبيق الخلفية: {} ✓", fname));
                        } else {
                            set_info(&format!("تم التحميل إلى Wallpapers\\{} ✓", fname));
                        }
                    } else {
                        set_info("تعذر تحميل الملف");
                    }
                }
            }
        }
    } else if msg == WM_CLOSE {
        let _ = DestroyWindow(hwnd);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn update_panel_language(hwnd: HWND) {
    let ar = LANG_AR.load(Ordering::SeqCst);
    let set = |id: i32, txt: &str| {
        if let Ok(ctl) = GetDlgItem(Some(hwnd), id) {
            let _ = SetWindowTextW(ctl, wide(txt));
        }
    };
    set(IDC_BTN_LANG as i32, if ar { "English" } else { "عربي" });
    set(IDC_BTN_STARTUP as i32, if ar { "تشغيل مع ويندوز" } else { "Auto Startup" });
    set(
        IDC_BTN_THEME as i32,
        if DARK_THEME.load(Ordering::SeqCst) {
            if ar { "☀ فاتح" } else { "☀ Light" }
        } else if ar {
            "🌙 داكن"
        } else {
            "🌙 Dark"
        },
    );
    set(
        IDC_STATIC_SUBTITLE,
        if ar {
            "خلفيات فيديو متحركة لسطح المكتب — © ap0f"
        } else {
            "Live Video Desktop Wallpapers — © ap0f"
        },
    );
    set(IDC_STATIC_AUDIO_LBL, if ar { "إعدادات الصوت:" } else { "Audio:" });
    set(IDC_STATIC_FROM, if ar { "من (ث):" } else { "From (s):" });
    set(IDC_STATIC_TO, if ar { "إلى (ث):" } else { "To (s):" });
    set(IDC_STATIC_FPS_LBL, if ar { "الفريمات (FPS):" } else { "FPS Limit:" });
    set(IDC_STATIC_LOG_LBL, if ar { "سجل الخلفيات:" } else { "Wallpapers Log:" });
    set(
        IDC_STATIC_VIDEO,
        if ar { "الفيديو: لم يُحدَّد بعد" } else { "Video: None selected" },
    );
    set(
        IDC_STATIC_ICON,
        if ar { "الأيقونة: الافتراضية" } else { "Icon: Default" },
    );
    set(
        IDC_STATIC_AUDIO,
        if ar { "الصوت الخارجي: لم يُحدَّد" } else { "Custom Audio: None" },
    );
    set(
        IDC_STATIC_INFO,
        if ar {
            "جاهز — اختر فيديو ثم اضغط تشغيل أو إنشاء خلفية مستقلة"
        } else {
            "Ready — Select a video then click Play or Create Standalone"
        },
    );
    if let Ok(cb) = GetDlgItem(Some(hwnd), IDC_CB_AUDIO_MODE) {
        let sel = SendMessageW(cb, CB_GETCURSEL, None, None).0.max(0) as usize;
        let _ = SendMessageW(cb, CB_RESETCONTENT, None, None);
        let opts = if ar {
            ["كتم الصوت (بدون صوت)", "صوت الفيديو الأصلي", "صوت خارجي مخصص"]
        } else {
            ["Mute Audio", "Original Video Audio", "Custom Audio File"]
        };
        for opt in opts {
            let mut v: Vec<u16> = opt.encode_utf16().collect();
            v.push(0);
            let _ = SendMessageW(cb, CB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
        }
        let _ = SendMessageW(cb, CB_SETCURSEL, Some(WPARAM(sel)), None);
    }
    set(IDC_BTN_SELECT as i32, if ar { "اختيار فيديو..." } else { "Select Video..." });
    set(IDC_BTN_ICON as i32, if ar { "اختيار أيقونة (.ico)" } else { "Select Icon (.ico)" });
    set(IDC_BTN_AUDIO as i32, if ar { "اختيار ملف صوت..." } else { "Select Audio..." });
    set(IDC_BTN_PLAY as i32, if ar { "▶ تشغيل الخلفية" } else { "▶ Play" });
    set(
        IDC_BTN_PAUSE as i32,
        if PAUSED.load(Ordering::SeqCst) {
            if ar { "▶ استئناف" } else { "▶ Resume" }
        } else if ar {
            "⏸ تجميد"
        } else {
            "⏸ Freeze"
        },
    );
    set(
        IDC_BTN_MUTE_TOGGLE as i32,
        if AUDIO_MUTED.load(Ordering::SeqCst) {
            if ar { "🔊 تشغيل الصوت" } else { "🔊 Unmute" }
        } else if ar {
            "🔇 كتم/تشغيل"
        } else {
            "🔇 Mute/Unmute"
        },
    );
    set(
        IDC_BTN_STOP as i32,
        if ar {
            "■ إيقاف البرنامج والرجوع للخلفية القديمة"
        } else {
            "■ Stop & Restore Wallpaper"
        },
    );
    set(
        IDC_BTN_CREATE as i32,
        if ar {
            "⚙ إنشاء خلفية مستقلة (.exe) + اختصار سطح المكتب"
        } else {
            "⚙ Create Standalone (.exe) + Desktop Shortcut"
        },
    );
    set(IDC_BTN_PLAY_SEL as i32, if ar { "▶ تشغيل المحددة" } else { "▶ Play Selected" });
    set(IDC_BTN_DEL as i32, if ar { "🗑 حذف المحددة" } else { "🗑 Delete Selected" });
}

unsafe fn play_preview_loop(info: &EmbeddedInfo, hwnd: HWND, gen: u64) {
    use windows::Win32::Graphics::Gdi::{
        GetDC, ReleaseDC, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
    };
    while PREVIEW_GEN.load(Ordering::SeqCst) == gen && IsWindow(Some(hwnd)) == true {
        let mut attrs: Option<IMFAttributes> = None;
        let _ = MFCreateAttributes(std::ptr::addr_of_mut!(attrs), 1);
        let Some(attrs) = attrs else { return };
        let _ = attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
        let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
        let _ = attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
        let Some(stream) = FileSliceStream::open(&info.exe_path, info.video_offset, info.video_len) else { return };
        let Ok(byte_stream) = MFCreateMFByteStreamOnStream(&stream) else { return };
        let Ok(reader) = MFCreateSourceReaderFromByteStream(&byte_stream, &attrs) else { return };
        let mut vs = None;
        let mut vw = 0u32;
        let mut vh = 0u32;
        for idx in 0..8u32 {
            if let Ok(mt) = reader.GetNativeMediaType(idx, 0) {
                if mt.GetGUID(&MF_MT_MAJOR_TYPE).map(|g| g == MFMediaType_Video).unwrap_or(false) {
                    if let Ok(sz) = mt.GetUINT64(&MF_MT_FRAME_SIZE) {
                        vw = (sz >> 32) as u32;
                        vh = (sz & 0xFFFF_FFFF) as u32;
                    }
                    vs = Some(idx);
                    break;
                }
            }
        }
        let Some(vs) = vs else { return };
        if vw == 0 || vh == 0 {
            return;
        }
        let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
        let _ = reader.SetStreamSelection(vs, true);
        if let Ok(mt) = MFCreateMediaType() {
            let _ = mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video);
            let _ = mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32);
            let _ = reader.SetCurrentMediaType(vs, None, &mt);
        }
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let dw = (rect.right - rect.left).max(1);
        let dh = (rect.bottom - rect.top).max(1);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = vw as i32;
        bmi.bmiHeader.biHeight = -(vh as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        loop {
            if PREVIEW_GEN.load(Ordering::SeqCst) != gen || IsWindow(Some(hwnd)) != true {
                return;
            }
            let mut sample: Option<IMFSample> = None;
            let mut actual = 0u32;
            let mut flags = 0u32;
            let mut ts = 0i64;
            let hr = reader.ReadSample(vs, 0, Some(&mut actual), Some(&mut flags), Some(&mut ts), Some(&mut sample));
            if hr.is_err() || (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 || ts > 25_000_000 {
                break;
            }
            if let Some(s) = sample {
                if let Ok(buf) = s.ConvertToContiguousBuffer() {
                    let mut ptr: *mut u8 = std::ptr::null_mut();
                    let mut len = 0u32;
                    if buf.Lock(&mut ptr, None, Some(&mut len)).is_ok() && !ptr.is_null() {
                        let hdc = GetDC(Some(hwnd));
                        if !hdc.0.is_null() {
                            let _ = windows::Win32::Graphics::Gdi::SetStretchBltMode(
                                hdc,
                                windows::Win32::Graphics::Gdi::HALFTONE,
                            );
                            let _ = windows::Win32::Graphics::Gdi::SetBrushOrgEx(hdc, 0, 0, None);
                            let _ = StretchDIBits(
                                hdc,
                                0,
                                0,
                                dw,
                                dh,
                                0,
                                0,
                                vw as i32,
                                vh as i32,
                                Some(ptr as *const core::ffi::c_void),
                                &bmi,
                                DIB_RGB_COLORS,
                                SRCCOPY,
                            );
                            let _ = ReleaseDC(Some(hwnd), hdc);
                        }
                        let _ = buf.Unlock();
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(33));
        }
    }
}

unsafe fn create_panel() -> HWND {
    let bg_brush = CreateSolidBrush(COLORREF(0x00F7F6F2));
    PANEL_BG.store(bg_brush.0 as isize, Ordering::SeqCst);
    let wc = WNDCLASSW {
        style: WNDCLASS_STYLES(0),
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: HINSTANCE(std::ptr::null_mut()),
        hIcon: HICON(std::ptr::null_mut()),
        hCursor: HCURSOR(std::ptr::null_mut()),
        hbrBackground: bg_brush,
        lpszMenuName: PCWSTR(std::ptr::null()),
        lpszClassName: wide("WPMAGIC_PANEL"),
    };
    if RegisterClassW(&wc) == 0 {
        return HWND(std::ptr::null_mut());
    }
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let win_w = 860;
    let win_h = 620;
    let hwnd = match CreateWindowExW(
        WINDOW_EX_STYLE(0),
        wide("WPMAGIC_PANEL"),
        wide("FeatherDesk — © ap0f"),
        WINDOW_STYLE(0x00CE0000),
        (sw - win_w) / 2,
        (sh - win_h) / 2,
        win_w,
        win_h,
        None,
        None,
        Some(HINSTANCE(std::ptr::null_mut())),
        None,
    ) {
        Ok(h) => h,
        Err(_) => return HWND(std::ptr::null_mut()),
    };
    let _ = ShowWindow(hwnd, SW_SHOW);

    let parent = Some(hwnd);
    let font_title = make_font(32, FW_BOLD.0);
    let font_sub = make_font(15, FW_NORMAL.0);
    let font_small = make_font(14, FW_NORMAL.0);
    let font_btn = make_font(15, FW_BOLD.0);
    let font_big = make_font(17, FW_BOLD.0);

    // Header
    let ar = LANG_AR.load(Ordering::SeqCst);
    let _ = make_ctl(parent, "STATIC", "FeatherDesk", 0x50000000, 24, 14, 400, 38, IDC_STATIC_HINT as u32, font_title);
    let _ = make_ctl(parent, "BUTTON", if ar { "تشغيل مع ويندوز" } else { "Auto Startup" }, 0x50000000, 440, 16, 160, 30, IDC_BTN_STARTUP, font_small);
    let _ = make_ctl(parent, "BUTTON", if ar { "English" } else { "عربي" }, 0x50000000, 610, 16, 100, 30, IDC_BTN_LANG, font_small);
    let _ = make_ctl(parent, "BUTTON", if DARK_THEME.load(Ordering::SeqCst) { "☀ فاتح" } else { "🌙 داكن" }, 0x50000000, 720, 16, 110, 30, IDC_BTN_THEME, font_small);
    let _ = make_ctl(
        parent,
        "STATIC",
        if ar { "خلفيات فيديو متحركة لسطح المكتب — © ap0f" } else { "Live Video Desktop Wallpapers — © ap0f" },
        0x50000000,
        24,
        54,
        790,
        22,
        IDC_STATIC_SUBTITLE as u32,
        font_sub,
    );

    // Left Column: Controls (x=24, w=450)
    let _ = make_ctl(parent, "BUTTON", "اختيار فيديو...", 0x50000000, 24, 92, 215, 36, IDC_BTN_SELECT, font_btn);
    let _ = make_ctl(parent, "BUTTON", "اختيار أيقونة (.ico)", 0x50000000, 250, 92, 224, 36, IDC_BTN_ICON, font_btn);
    let _ = make_ctl(parent, "STATIC", "الفيديو: لم يُحدَّد بعد", 0x50000000, 24, 134, 450, 20, IDC_STATIC_VIDEO as u32, font_small);
    let _ = make_ctl(parent, "STATIC", "الأيقونة: أيقونة WPMAGIC الافتراضية", 0x50000000, 24, 156, 450, 20, IDC_STATIC_ICON as u32, font_small);

    // Audio & FPS options
    let _ = make_ctl(parent, "STATIC", if ar { "إعدادات الصوت:" } else { "Audio:" }, 0x50000000, 24, 188, 120, 22, IDC_STATIC_AUDIO_LBL as u32, font_btn);
    let cb_audio = make_ctl(parent, "COMBOBOX", "", 0x50200003, 150, 186, 175, 120, IDC_CB_AUDIO_MODE as u32, font_small);
    if !cb_audio.0.is_null() {
        for opt in ["كتم الصوت (بدون صوت)", "صوت الفيديو الأصلي", "صوت خارجي مخصص"] {
            let mut v: Vec<u16> = opt.encode_utf16().collect();
            v.push(0);
            let _ = SendMessageW(cb_audio, CB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
        }
        let _ = SendMessageW(cb_audio, CB_SETCURSEL, Some(WPARAM(0)), None);
    }
    let _ = make_ctl(parent, "STATIC", if ar { "الفريمات:" } else { "FPS:" }, 0x50000000, 332, 188, 60, 22, IDC_STATIC_FPS_LBL as u32, font_small);
    let cb_fps = make_ctl(parent, "COMBOBOX", "", 0x50200003, 394, 186, 80, 140, IDC_CB_FPS as u32, font_small);
    if !cb_fps.0.is_null() {
        let hz = monitor_refresh_hz();
        let auto_lbl = format!("{}Hz", hz);
        for opt in [auto_lbl.as_str(), "15", "24", "30", "60", "90", "144"] {
            let mut v: Vec<u16> = opt.encode_utf16().collect();
            v.push(0);
            let _ = SendMessageW(cb_fps, CB_ADDSTRING, None, Some(LPARAM(v.as_ptr() as isize)));
        }
        let _ = SendMessageW(cb_fps, CB_SETCURSEL, Some(WPARAM(0)), None);
        FPS_CAP.store(hz, Ordering::SeqCst);
    }
    let _ = make_ctl(parent, "BUTTON", "اختيار ملف صوت...", 0x50000000, 24, 222, 180, 32, IDC_BTN_AUDIO, font_small);
    let _ = make_ctl(parent, "STATIC", if ar { "من (ث):" } else { "From (s):" }, 0x50000000, 214, 228, 52, 22, IDC_STATIC_FROM as u32, font_small);
    let _ = make_ctl(parent, "EDIT", "0", 0x50810000, 268, 224, 65, 26, IDC_EDIT_START as u32, font_small);
    let _ = make_ctl(parent, "STATIC", if ar { "إلى (ث):" } else { "To (s):" }, 0x50000000, 342, 228, 52, 22, IDC_STATIC_TO as u32, font_small);
    let _ = make_ctl(parent, "EDIT", "0", 0x50810000, 398, 224, 76, 26, IDC_EDIT_END as u32, font_small);
    let _ = make_ctl(parent, "STATIC", "الصوت الخارجي: لم يُحدَّد", 0x50000000, 24, 260, 450, 20, IDC_STATIC_AUDIO as u32, font_small);

    // Playback & Creation Buttons
    let _ = make_ctl(parent, "BUTTON", if ar { "▶ تشغيل الخلفية" } else { "▶ Play" }, 0x50000000, 24, 294, 145, 42, IDC_BTN_PLAY, font_btn);
    let _ = make_ctl(parent, "BUTTON", if ar { "⏸ تجميد" } else { "⏸ Freeze" }, 0x50000000, 176, 294, 145, 42, IDC_BTN_PAUSE, font_btn);
    let _ = make_ctl(parent, "BUTTON", if ar { "🔇 كتم/تشغيل" } else { "🔇 Mute/Unmute" }, 0x50000000, 328, 294, 146, 42, IDC_BTN_MUTE_TOGGLE, font_btn);
    let _ = make_ctl(parent, "BUTTON", "■ إيقاف البرنامج والرجوع للخلفية القديمة", 0x50000000, 24, 344, 450, 40, IDC_BTN_STOP, font_btn);
    let _ = make_ctl(
        parent,
        "BUTTON",
        "⚙ إنشاء خلفية مستقلة (.exe) + اختصار سطح المكتب",
        0x50000000,
        24,
        394,
        450,
        44,
        IDC_BTN_CREATE,
        font_big,
    );

    // Right Column: Preview Box + Wallpapers Log (x=500, w=330)
    let _ = make_ctl(parent, "STATIC", if ar { "سجل الخلفيات:" } else { "Wallpapers Log:" }, 0x50000000, 500, 92, 330, 22, IDC_STATIC_LOG_LBL as u32, font_btn);
    let _ = make_ctl(parent, "STATIC", "", 0x50800000, 500, 118, 330, 180, IDC_PREVIEW_BOX as u32, font_small);
    let _ = make_ctl(parent, "LISTBOX", "", 0x50A10101, 500, 306, 330, 132, IDC_LB_WALLPAPERS, font_small);
    let _ = make_ctl(parent, "BUTTON", "▶ تشغيل المحددة", 0x50000000, 500, 444, 160, 34, IDC_BTN_PLAY_SEL, font_btn);
    let _ = make_ctl(parent, "BUTTON", "🗑 حذف المحددة", 0x50000000, 670, 444, 160, 34, IDC_BTN_DEL, font_btn);

    // Status & Hint
    let _ = make_ctl(
        parent,
        "STATIC",
        "جاهز — اختر فيديو ثم اضغط تشغيل أو إنشاء خلفية مستقلة",
        0x50000000,
        24,
        494,
        806,
        46,
        IDC_STATIC_INFO as u32,
        font_small,
    );

    refresh_wallpapers_list();
    let icon_h = app_icon();
    if !icon_h.0.is_null() {
        let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(icon_h.0 as isize)));
        let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(icon_h.0 as isize)));
    }
    hwnd
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        log(&format!("PANIC: {}", info));
    }));
    unsafe { run() };
}

unsafe fn run() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "--set-icon" {
        let ok = patch_icon(&args[2], &args[3]);
        let _ = MFShutdown();
        let _ = CoUninitialize();
        return if ok { 0 } else { 1 };
    }
    if let Ok(l) = std::env::var("WPMAGIC_LANG") {
        LANG_AR.store(l.trim().eq_ignore_ascii_case("ar"), Ordering::SeqCst);
    }
    log_reset();
    let _ = windows::Win32::Media::timeBeginPeriod(1);
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let _coinit = CoInitializeEx(Some(std::ptr::null()), COINIT_APARTMENTTHREADED);
    let _mfstartup = MFStartup(MF_VERSION, MFSTARTUP_FULL);

    if let Some(info) = own_embedded_video() {
        log(&format!("embedded video {} bytes mute={}", info.video_len, info.mute));
        // Single-instance toggle: a second run stops the running wallpaper.
        if let Some(player) = find_player_window() {
            log("toggle: stopping running wallpaper");
            let _ = PostMessageW(Some(player), WM_COMMAND, WPARAM(TRAY_EXIT_ID as usize), LPARAM(0));
            std::thread::sleep(Duration::from_millis(300));
            let _ = MFShutdown();
            CoUninitialize();
            return 0;
        }
        unsafe {
            *PREV_WALLPAPER.lock().unwrap() = get_wallpaper();
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(stem) = exe.file_stem().map(|s| s.to_string_lossy().into_owned()) {
                *PLAYER_TITLE.lock().unwrap() = Some(stem);
            }
        }
        let mut temp_audio: Option<std::path::PathBuf> = None;
        if info.audio_len > 0 {
            use std::io::{Read, Seek, SeekFrom, Write};
            let tmp = std::env::temp_dir().join("wpmagic_bgm.mp3");
            if let (Ok(mut src), Ok(mut dst)) = (std::fs::File::open(&info.exe_path), std::fs::File::create(&tmp)) {
                if src.seek(SeekFrom::Start(info.audio_offset)).is_ok() {
                    let mut limited = src.take(info.audio_len);
                    if std::io::copy(&mut limited, &mut dst).is_ok() {
                        let _ = dst.flush();
                        mci_play_audio(&tmp.to_string_lossy(), info.audio_start_ms, info.audio_end_ms);
                        temp_audio = Some(tmp);
                    }
                }
            }
        }
        play_video(&info, None);
        mci_stop_audio();
        if let Some(tmp) = temp_audio {
            let _ = std::fs::remove_file(tmp);
        }
        unsafe {
            restore_prev_wallpaper();
        }
        let _ = MFShutdown();
        CoUninitialize();
        return 0;
    }

    let panel = create_panel();
    PANEL.store(panel.0 as isize, Ordering::SeqCst);
    start_wallpaper_search(panel);
    if let Ok(v) = std::env::var("WPMAGIC_VIDEO") {
        if !v.is_empty() {
            *VIDEO_PATH.lock().unwrap() = Some(v.clone());
            unsafe { set_label(IDC_STATIC_VIDEO, &format!("الفيديو: {}", file_name(&v))); }
        }
    }
    if let Ok(v) = std::env::var("WPMAGIC_ICON") {
        if !v.is_empty() {
            *ICON_PATH.lock().unwrap() = Some(v.clone());
            unsafe { set_label(IDC_STATIC_ICON, &format!("الأيقونة: {}", file_name(&v))); }
        }
    }
    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, None, 0, 0) == true {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    let _ = MFShutdown();
    CoUninitialize();
    0
}

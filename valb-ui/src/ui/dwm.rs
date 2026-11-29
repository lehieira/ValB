use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, IsWindowVisible};

const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: u32 = 19;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWCP_ROUND: u32 = 2;

unsafe extern "system" fn find_visible_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if IsWindowVisible(hwnd) != 0 {
        let out_ptr = lparam as *mut HWND;
        if !out_ptr.is_null() {
            *out_ptr = hwnd;
            return 0; // Stop enumeration
        }
    }
    1
}

/// Applies native Windows 11 / Windows 10 Dark Titlebar, seamless `#202020` caption color,
/// subtle `#383838` window border, and Win11 rounded corners via standard Win32 DWM API.
/// Gracefully ignores attributes unsupported on Windows 10 without errors.
pub fn apply_win11_dark_frame() -> bool {
    unsafe {
        let mut hwnd: HWND = std::ptr::null_mut();
        let tid = GetCurrentThreadId();
        EnumThreadWindows(
            tid,
            Some(find_visible_window_proc),
            (&mut hwnd as *mut HWND) as LPARAM,
        );
        if hwnd.is_null() {
            return false;
        }

        let dark: BOOL = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1,
            &dark as *const _ as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );

        let corner: u32 = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        // COLORREF is 0x00BBGGRR: #202020 -> 0x00202020, #383838 -> 0x00383838
        let caption_color: u32 = 0x0020_2020;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption_color as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        let border_color: u32 = 0x0038_3838;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_color as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        true
    }
}

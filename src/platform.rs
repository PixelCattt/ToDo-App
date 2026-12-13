//! The few Win32 calls the widget needs. Everything is a no-op off Windows so the crate still
//! builds (and the core still tests) on other systems.

use todo_app::geometry::Rect;

pub const WINDOW_TITLE: &str = "ToDo-App";

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ptr::null;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, TRUE};
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn set_dpi_aware() {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
    }

    pub fn system_scale() -> f32 {
        let dpi = unsafe { GetDpiForSystem() };
        if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
    }

    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        unsafe {
            let out = &mut *(data as *mut Vec<(Rect, bool)>);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(m, &mut mi) != 0 {
                let r = mi.rcWork;
                out.push((Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top), mi.dwFlags & MONITORINFOF_PRIMARY != 0));
            }
        }
        TRUE
    }

    /// Work areas of all displays in logical points (physical pixels / system scale), and the primary.
    pub fn work_areas() -> (Vec<Rect>, usize) {
        let mut v: Vec<(Rect, bool)> = Vec::new();
        unsafe {
            EnumDisplayMonitors(std::ptr::null_mut(), null(), Some(collect), &mut v as *mut _ as LPARAM);
        }
        if v.is_empty() {
            return (vec![Rect::new(0, 0, 1920, 1040)], 0);
        }
        let s = system_scale();
        let primary = v.iter().position(|(_, p)| *p).unwrap_or(0);
        let areas = v.iter().map(|(r, _)| Rect::new((r.x as f32 / s).round() as i32, (r.y as f32 / s).round() as i32, (r.w as f32 / s).round() as i32, (r.h as f32 / s).round() as i32)).collect();
        (areas, primary)
    }

    pub fn find_window() -> isize {
        unsafe { FindWindowW(null(), wide(WINDOW_TITLE).as_ptr()) as isize }
    }
    pub fn show(h: isize) {
        unsafe {
            ShowWindow(h as HWND, SW_SHOW);
            SetForegroundWindow(h as HWND);
        }
    }
    pub fn hide(h: isize) {
        unsafe {
            ShowWindow(h as HWND, SW_HIDE);
        }
    }
    pub fn is_visible(h: isize) -> bool {
        unsafe { IsWindowVisible(h as HWND) != 0 }
    }
    pub fn is_foreground(h: isize) -> bool {
        unsafe { GetForegroundWindow() as isize == h }
    }
    pub fn set_topmost(h: isize, on: bool) {
        unsafe {
            let after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
            SetWindowPos(h as HWND, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
    pub fn open_folder(path: &std::path::Path) {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }

    /// The user's regional date order ("en-GB" → day first).
    pub fn locale_name() -> String {
        use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if n <= 1 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..(n as usize - 1)])
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn set_dpi_aware() {}
    pub fn system_scale() -> f32 { 1.0 }
    pub fn work_areas() -> (Vec<Rect>, usize) { (vec![Rect::new(0, 0, 1920, 1040)], 0) }
    pub fn find_window() -> isize { 0 }
    pub fn show(_: isize) {}
    pub fn hide(_: isize) {}
    pub fn is_visible(_: isize) -> bool { true }
    pub fn is_foreground(_: isize) -> bool { true }
    pub fn set_topmost(_: isize, _: bool) {}
    pub fn open_folder(path: &std::path::Path) {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
    pub fn locale_name() -> String {
        std::env::var("LANG").unwrap_or_default().split('.').next().unwrap_or("").replace('_', "-")
    }
}

pub use imp::*;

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
    use windows_sys::Win32::Globalization::{
        GetLocaleInfoEx, GetUserDefaultLocaleName, LOCALE_SSHORTDATE, LOCALE_STIMEFORMAT,
        LOCALE_SMONTHNAME1, LOCALE_SABBREVMONTHNAME1,
        LOCALE_SDAYNAME1, LOCALE_SABBREVDAYNAME1,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Query a string locale value from the user's default locale.
    fn get_locale_info(lctype: u32) -> String {
        let mut locale_buf = [0u16; 85];
        let n = unsafe {
            GetUserDefaultLocaleName(locale_buf.as_mut_ptr(), locale_buf.len() as i32)
        };
        if n <= 1 {
            return String::new();
        }
        let locale = String::from_utf16_lossy(&locale_buf[..(n as usize - 1)]);
        let mut buf = [0u16; 256];
        let m = unsafe {
            GetLocaleInfoEx(locale.as_ptr() as *const u16, lctype, buf.as_mut_ptr(), buf.len() as i32)
        };
        if m <= 1 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..(m as usize - 1)])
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

    #[allow(dead_code)]
    /// The user's locale name (e.g. "de-DE", "en-US").
    pub fn system_locale() -> String {
        get_locale_info(0x0000005C) // LOCALE_SNAME
    }

    /// The user's short date format pattern (e.g. "M/d/yyyy", "dd.MM.yyyy").
    pub fn short_date_format() -> String {
        get_locale_info(LOCALE_SSHORTDATE)
    }

    /// The user's time format pattern (e.g. "h:mm tt", "HH:mm").
    pub fn time_format() -> String {
        get_locale_info(LOCALE_STIMEFORMAT)
    }

    /// Full month names (January..December), localized.
    pub fn month_names() -> [String; 12] {
        std::array::from_fn(|i| get_locale_info(LOCALE_SMONTHNAME1 + i as u32))
    }

    /// Abbreviated month names (Jan..Dec), localized.
    pub fn abbreviated_month_names() -> [String; 12] {
        std::array::from_fn(|i| get_locale_info(LOCALE_SABBREVMONTHNAME1 + i as u32))
    }

    /// Full weekday names (Sunday..Saturday), localized.
    pub fn weekday_names() -> [String; 7] {
        std::array::from_fn(|i| get_locale_info(LOCALE_SDAYNAME1 + i as u32))
    }

    /// Abbreviated weekday names (Sun..Sat), localized.
    pub fn abbreviated_weekday_names() -> [String; 7] {
        std::array::from_fn(|i| get_locale_info(LOCALE_SABBREVDAYNAME1 + i as u32))
    }

    /// AM designator (e.g. "AM", "vorm.").
    pub fn am_designator() -> String {
        get_locale_info(0x0000002E) // LOCALE_S1159
    }

    /// PM designator (e.g. "PM", "nachm.").
    pub fn pm_designator() -> String {
        get_locale_info(0x0000002F) // LOCALE_S2359
    }

    /// Time separator (e.g. ":").
    pub fn time_separator() -> String {
        get_locale_info(0x0000002D) // LOCALE_STIME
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

    #[allow(dead_code)]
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
    #[allow(dead_code)]
    #[allow(dead_code)]
    pub fn system_locale() -> String {
        std::env::var("LANG").unwrap_or_default().split('.').next().unwrap_or("").replace('_', "-")
    }
    #[allow(dead_code)]
    pub fn short_date_format() -> String { String::new() }
    #[allow(dead_code)]
    pub fn time_format() -> String { String::new() }
    #[allow(dead_code)]
    pub fn month_names() -> [String; 12] {
        std::array::from_fn(|i| match i {
            0 => "January", 1 => "February", 2 => "March", 3 => "April", 4 => "May", 5 => "June",
            6 => "July", 7 => "August", 8 => "September", 9 => "October", 10 => "November", 11 => "December",
            _ => "January",
        }.to_string())
    }
    #[allow(dead_code)]
    pub fn abbreviated_month_names() -> [String; 12] {
        std::array::from_fn(|i| match i {
            0 => "Jan", 1 => "Feb", 2 => "Mar", 3 => "Apr", 4 => "May", 5 => "Jun",
            6 => "Jul", 7 => "Aug", 8 => "Sep", 9 => "Oct", 10 => "Nov", 11 => "Dec",
            _ => "Jan",
        }.to_string())
    }
    #[allow(dead_code)]
    pub fn weekday_names() -> [String; 7] {
        std::array::from_fn(|i| match i {
            0 => "Sunday", 1 => "Monday", 2 => "Tuesday", 3 => "Wednesday", 4 => "Thursday", 5 => "Friday", 6 => "Saturday",
            _ => "Sunday",
        }.to_string())
    }
    #[allow(dead_code)]
    pub fn abbreviated_weekday_names() -> [String; 7] {
        std::array::from_fn(|i| match i {
            0 => "Sun", 1 => "Mon", 2 => "Tue", 3 => "Wed", 4 => "Thu", 5 => "Fri", 6 => "Sat",
            _ => "Sun",
        }.to_string())
    }
    #[allow(dead_code)]
    pub fn am_designator() -> String { String::new() }
    #[allow(dead_code)]
    pub fn pm_designator() -> String { String::new() }
    #[allow(dead_code)]
    pub fn time_separator() -> String { ":".to_string() }
    #[allow(dead_code)]
    pub fn locale_name() -> String {
        std::env::var("LANG").unwrap_or_default().split('.').next().unwrap_or("").replace('_', "-")
    }
}

pub use imp::*;

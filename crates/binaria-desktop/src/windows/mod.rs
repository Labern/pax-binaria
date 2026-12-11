//! The Windows shell: the taskbar, full-screen apps, overlay windows, theme.
//! Learned on Windows 11 25H2; written for every taskbar edge, since add-ons
//! and other Windows versions move the taskbar.

use crate::geometry::{edge_from_rect, is_full_screen, on_screen_in, shown_rect, tray_laid_out, usable_in, Edge, Rect};
use std::ffi::c_void;
use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, SHQueryUserNotificationState, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_GETTASKBARPOS, APPBARDATA,
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect,
    IsWindowVisible, IsZoomed, GWL_STYLE, WS_CAPTION, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

fn hwnd(raw: *mut c_void) -> HWND {
    HWND(raw)
}

fn rect_of(h: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok()? };
    Some(Rect::new(r.left, r.top, r.right, r.bottom))
}

/// The primary screen's size, physical px.
pub fn screen() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

/// The primary taskbar, physical px.
#[derive(Clone, Copy, Debug)]
pub struct Taskbar {
    /// Where it is now (an auto-hiding one may be mostly off screen).
    pub rect: Rect,
    /// Where it is when it's showing.
    pub shown: Rect,
    pub edge: Edge,
    /// The notification area (tray icons and clock).
    pub tray: Rect,
    pub auto_hide: bool,
    /// Its window handle (`Shell_TrayWnd`), as a raw value.
    pub hwnd: isize,
}

impl Taskbar {
    /// Showing (an auto-hiding taskbar leaves a sliver on screen while it's away).
    pub fn on_screen(&self) -> bool {
        let (sw, sh) = screen();
        on_screen_in(&self.rect, self.edge, sw, sh)
    }
}

/// The primary taskbar, or None while Explorer is (re)starting and the tray
/// isn't laid out yet.
pub fn taskbar() -> Option<Taskbar> {
    unsafe {
        let bar = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        let rect = rect_of(bar)?;
        let mut abd = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        let auto_hide = SHAppBarMessage(ABM_GETSTATE, &mut abd) & 1 != 0; // ABS_AUTOHIDE
        let mut pos = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        let (sw, sh) = screen();
        let edge = if SHAppBarMessage(ABM_GETTASKBARPOS, &mut pos) != 0 {
            match pos.uEdge {
                e if e == ABE_LEFT => Edge::Left,
                e if e == ABE_TOP => Edge::Top,
                e if e == ABE_RIGHT => Edge::Right,
                _ => Edge::Bottom,
            }
        } else {
            edge_from_rect(&rect, sw, sh)
        };
        let shown = shown_rect(&rect, edge, sw, sh);
        let tray = FindWindowExW(Some(bar), None, w!("TrayNotifyWnd"), None).ok().and_then(rect_of).unwrap_or(if edge.vertical() {
            Rect { top: rect.bottom - 200, ..rect }
        } else {
            Rect { left: rect.right - 200, ..rect }
        });
        if !tray_laid_out(edge, &rect, &tray) {
            return None;
        }
        Some(Taskbar { rect, shown, edge, tray, auto_hide, hwnd: bar.0 as isize })
    }
}

thread_local! {
    static UIA: Option<IUIAutomation> = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
    };
}

/// The far edge (physical px, along the bar) of the taskbar's last button
/// before the tray: Start, Search, Task View, Widgets and the app buttons,
/// read through UI Automation. None if they can't be read. It walks the
/// taskbar's whole tree: call it about once a second, from one thread.
pub fn taskbar_buttons_end(bar: &Taskbar) -> Option<i32> {
    UIA.with(|uia| unsafe {
        let uia = uia.as_ref()?;
        let root = uia.ElementFromHandle(hwnd(bar.hwnd as *mut c_void)).ok()?;
        let all = root.FindAll(TreeScope_Descendants, &uia.CreateTrueCondition().ok()?).ok()?;
        let mut end: Option<i32> = None;
        for i in 0..all.Length().ok()? {
            let Ok(e) = all.GetElement(i) else { continue };
            let class = e.CurrentClassName().map(|b| b.to_string()).unwrap_or_default();
            if class != "Taskbar.TaskListButtonAutomationPeer" && class != "ToggleButton" {
                continue;
            }
            let Ok(r) = e.CurrentBoundingRectangle() else { continue };
            if r.right <= r.left || r.bottom <= r.top {
                continue;
            }
            let v = if bar.edge.vertical() {
                if r.top >= bar.tray.top {
                    continue;
                }
                r.bottom
            } else {
                if r.left >= bar.tray.left {
                    continue;
                }
                r.right
            };
            end = Some(end.map_or(v, |x| x.max(v)));
        }
        end
    })
}

/// A work area (physical px: l, t, r, b) with an auto-hiding taskbar's band
/// taken out when it's on that screen, so windows never sit under it.
pub fn usable_work_area(l: f64, t: f64, r: f64, b: f64) -> (f64, f64, f64, f64) {
    let Some(bar) = taskbar() else { return (l, t, r, b) };
    usable_in(bar.edge, &bar.shown, (l, t, r, b))
}

/// A full-screen video, game or presentation is in front. Windows' own "busy"
/// state (QUNS_BUSY) is also raised by invisible full-screen overlays, so
/// instead: is the visible, uncloaked window in front (not the desktop or the
/// taskbar) covering the whole screen, and not merely maximised?
pub fn full_screen_app_in_front() -> bool {
    unsafe {
        if matches!(SHQueryUserNotificationState(), Ok(s) if s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE) {
            return true;
        }
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(fg, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        if cloaked != 0 || !IsWindowVisible(fg).as_bool() {
            return false;
        }
        let Some(r) = rect_of(fg) else { return false };
        let titled = GetWindowLongPtrW(fg, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        is_full_screen(&r, screen(), IsZoomed(fg).as_bool() && titled)
    }
}

/// Makes a window an overlay: it never takes focus and stays off Alt+Tab and
/// the taskbar (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW). Pass the raw HWND.
pub fn make_overlay(raw_hwnd: *mut c_void) {
    unsafe {
        let h = hwnd(raw_hwnd);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
    }
}

/// Puts a window back above the taskbar without activating it. The taskbar
/// comes forward whenever it's clicked, so call this every placement pass.
pub fn keep_on_top(raw_hwnd: *mut c_void) {
    unsafe {
        let _ = SetWindowPos(hwnd(raw_hwnd), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// The taskbar is light (Settings › Personalisation › Colours › "Choose your
/// mode" for Windows). Windows has no template images: draw to match this.
pub fn light_taskbar() -> bool {
    let mut value = 0u32;
    let mut size = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut c_void),
            Some(&mut size),
        )
        .is_ok()
            && value == 1
    }
}

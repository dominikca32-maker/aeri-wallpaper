//! The place behind the desktop's icons, and how much of the desktop can be seen.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Monitor {
    pub rect: RECT,
    /// Without the taskbar.
    pub work: RECT,
    pub main: bool,
    pub scale: f32,
}

pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut dpi, mut dpi_y) = (96, 96);
        // SAFETY: `out` is the caller's list, alive during the enumeration.
        unsafe {
            if GetMonitorInfoW(m, &mut info).as_bool() {
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
                (*(out.0 as *mut Vec<Monitor>)).push(Monitor { rect: info.rcMonitor, work: info.rcWork, main: info.dwFlags & MONITORINFOF_PRIMARY != 0, scale: dpi as f32 / 96.0 });
            }
        }
        true.into()
    }
    let mut out: Vec<Monitor> = Vec::new();
    // SAFETY: as above.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut out as *mut _ as isize)) };
    out
}

/// Where a window goes to be over the wallpaper and under the icons.
#[derive(Clone, Copy)]
pub struct Place {
    pub parent: HWND,
    /// The icons, when they're in the same parent: ours goes right under them.
    icons: Option<HWND>,
}

fn child(parent: Option<HWND>, after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
    // SAFETY: looking for a window by class.
    unsafe { FindWindowExW(parent, after, class, PCWSTR::null()) }.ok().filter(|h| !h.is_invalid())
}

pub fn place() -> Option<Place> {
    let progman = child(None, None, w!("Progman"))?;
    // Explorer's own message for a wallpaper that fades: it splits wallpaper and icons.
    // SAFETY: with a timeout, so a hung Explorer doesn't hang this.
    unsafe { SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None) };
    if let Some(icons) = child(Some(progman), None, w!("SHELLDLL_DefView")) {
        // Windows 11 24H2 and later: icons, ours and the wallpaper are all in Progman.
        return Some(Place { parent: progman, icons: Some(icons) });
    }
    // Before: the icons are in one WorkerW, and the next one behind it is the wallpaper's.
    let mut worker = None;
    while let Some(w) = child(None, worker, w!("WorkerW")) {
        if child(Some(w), None, w!("SHELLDLL_DefView")).is_some() {
            return Some(Place { parent: child(None, Some(w), w!("WorkerW"))?, icons: None });
        }
        worker = Some(w);
    }
    None
}

impl Place {
    /// Moves a window over its monitor and right under the icons.
    pub fn put(&self, hwnd: HWND, rect: RECT, show: bool) {
        let mut at = POINT { x: rect.left, y: rect.top };
        // SAFETY: plain window calls.
        unsafe {
            let _ = ScreenToClient(self.parent, &mut at);
            let show = if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            let _ = SetWindowPos(hwnd, Some(self.icons.unwrap_or(HWND_TOP)), at.x, at.y, rect.right - rect.left, rect.bottom - rect.top, SWP_NOACTIVATE | show);
        }
    }

    pub fn alive(&self) -> bool {
        // SAFETY: asking about a window that may be gone is fine.
        unsafe { IsWindow(Some(self.parent)).as_bool() && self.icons.is_none_or(|i| GetParent(i).is_ok_and(|p| p == self.parent)) }
    }

    /// Whether these windows are still under the icons and over everything else.
    pub fn in_order(&self, ours: &[HWND]) -> bool {
        let Some(mut at) = self.icons else { return true };
        ours.iter().all(|_| {
            // SAFETY: walking the parent's children.
            at = unsafe { GetWindow(at, GW_HWNDNEXT) }.unwrap_or_default();
            ours.contains(&at)
        })
    }
}

/// For each monitor, whether other windows leave (next to) nothing of its desktop to see.
pub fn covered(monitors: &[Monitor]) -> Vec<bool> {
    struct Seen {
        left: Vec<HRGN>,
        done: Vec<bool>,
    }
    unsafe extern "system" fn each(hwnd: HWND, seen: LPARAM) -> BOOL {
        // SAFETY: `seen` is the caller's, alive during the enumeration; the rest are plain calls.
        unsafe {
            let seen = &mut *(seen.0 as *mut Seen);
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return true.into();
            }
            // Overlays can be see-through, whatever size they are.
            let style = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
            if (style & (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW)).0 != 0 {
                return true.into();
            }
            let mut class = [0u16; 16];
            let n = GetClassNameW(hwnd, &mut class) as usize;
            if ["Progman", "WorkerW"].iter().any(|c| c.encode_utf16().eq(class[..n].iter().copied())) {
                return true.into();
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            let mut r = RECT::default();
            if cloaked != 0 || DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
                return true.into();
            }
            let window = CreateRectRgnIndirect(&r);
            for (left, done) in seen.left.iter().zip(&mut seen.done).filter(|(_, d)| !**d) {
                let kind = CombineRgn(Some(*left), Some(*left), Some(window), RGN_DIFF);
                *done = kind == NULLREGION || (kind == SIMPLEREGION && sliver(*left));
            }
            let _ = DeleteObject(window.into());
            (!seen.done.iter().all(|&d| d)).into()
        }
    }
    /// A strip a few pixels wide, as beside a maximized window.
    unsafe fn sliver(region: HRGN) -> bool {
        let mut r = RECT::default();
        // SAFETY: a region of the caller's.
        unsafe { GetRgnBox(region, &mut r) };
        r.right - r.left <= 8 || r.bottom - r.top <= 8
    }
    // SAFETY: the regions are made here and deleted here.
    unsafe {
        let mut seen = Seen { left: monitors.iter().map(|m| CreateRectRgnIndirect(&m.work)).collect(), done: vec![false; monitors.len()] };
        let _ = EnumWindows(Some(each), LPARAM(&mut seen as *mut _ as isize));
        for r in seen.left {
            let _ = DeleteObject(r.into());
        }
        seen.done
    }
}

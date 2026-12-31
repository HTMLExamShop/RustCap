use crate::capture::Area;
use std::ptr::null_mut as nil;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

// The window region excludes the entire captured rectangle, even with CAPTUREBLT.
pub struct Border(HWND);
impl Drop for Border {
    fn drop(&mut self) {
        unsafe {
            RemoveWindowSubclass(self.0, Some(paint), 1);
            DestroyWindow(self.0);
        }
    }
}
unsafe extern "system" fn paint(
    w: HWND,
    msg: u32,
    k: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_NCHITTEST {
            return HTTRANSPARENT as isize;
        }
        if msg == WM_ERASEBKGND {
            return 1;
        }
        if msg == WM_PAINT {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(w, &mut ps);
            let mut rect = RECT::default();
            GetClientRect(w, &mut rect);
            let blue = CreateSolidBrush(0x00ff7010);
            FillRect(dc, &rect, blue);
            DeleteObject(blue);
            FrameRect(dc, &rect, GetStockObject(WHITE_BRUSH) as HBRUSH);
            EndPaint(w, &ps);
            return 0;
        }
        DefSubclassProc(w, msg, k, l)
    }
}
impl Border {
    pub fn show(a: Area) -> Option<Self> {
        unsafe {
            let w = CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                windows_sys::w!("STATIC"),
                nil(),
                WS_POPUP,
                a.x,
                a.y,
                1,
                1,
                nil(),
                nil(),
                nil(),
                nil(),
            );
            if w.is_null() {
                return None;
            }
            let guard = Self(w);
            let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(w).max(96) as i32;
            let t = 1 + (dpi * 2 + 48) / 96;
            let width = a.w + 2 * t;
            let height = a.h + 2 * t;
            if SetWindowSubclass(w, Some(paint), 1, 0) == 0
                || SetLayeredWindowAttributes(w, 0, 255, LWA_ALPHA) == 0
            {
                return None;
            }
            let outer = CreateRectRgn(0, 0, width, height);
            let inner = CreateRectRgn(t, t, t + a.w, t + a.h);
            let ok = !outer.is_null()
                && !inner.is_null()
                && CombineRgn(outer, outer, inner, RGN_DIFF) != 0;
            DeleteObject(inner);
            if !ok || SetWindowRgn(w, outer, 0) == 0 {
                DeleteObject(outer);
                return None;
            }
            // Windows now owns the region. The four strips are entirely outside the selection.
            if SetWindowPos(
                w,
                HWND_TOPMOST,
                a.x - t,
                a.y - t,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) == 0
            {
                return None;
            }
            UpdateWindow(w);
            Some(guard)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn perimeter_is_outside_and_click_through() {
        let a = Area {
            x: -12000,
            y: -12000,
            w: 321,
            h: 183,
            ..Default::default()
        };
        let frame = Border::show(a).unwrap();
        let w = frame.0;
        unsafe {
            let mut bounds = RECT::default();
            assert_ne!(GetWindowRect(w, &mut bounds), 0);
            let t = a.x - bounds.left;
            assert!(t >= 3);
            assert_eq!(bounds.top, a.y - t);
            let region = CreateRectRgn(0, 0, 0, 0);
            assert_eq!(GetWindowRgn(w, region), COMPLEXREGION);
            for (x, y) in [(t - 1, t), (t, t - 1), (a.w + t, t), (t, a.h + t)] {
                assert_ne!(PtInRegion(region, x, y), 0);
            }
            for (x, y) in [(t, t), (a.w + t - 1, a.h + t - 1), (t + 100, t + 80)] {
                assert_eq!(PtInRegion(region, x, y), 0);
            }
            DeleteObject(region);
            assert_eq!(SendMessageW(w, WM_NCHITTEST, 0, 0), HTTRANSPARENT as isize);
            assert_ne!(GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT, 0);
            drop(frame);
            assert_eq!(IsWindow(w), 0);
        }
    }
}

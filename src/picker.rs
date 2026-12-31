use super::capture::{Area, point};
use std::{
    mem::{size_of, zeroed},
    ptr::null_mut as nil,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Box2(i32, i32, i32, i32);
impl From<RECT> for Box2 {
    fn from(r: RECT) -> Self {
        Self(r.left, r.top, r.right, r.bottom)
    }
}
impl Box2 {
    fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.0 && x < self.2 && y >= self.1 && y < self.3
    }
    fn clip(self, b: Self) -> Option<Self> {
        let r = Self(
            self.0.max(b.0),
            self.1.max(b.1),
            self.2.min(b.2),
            self.3.min(b.3),
        );
        (r.2 > r.0 && r.3 > r.1).then_some(r)
    }
    fn inset(self, n: i32) -> Self {
        Self(self.0 + n, self.1 + n, self.2 - n, self.3 - n)
    }
}
#[derive(Default, PartialEq, Eq)]
struct Scene {
    bounds: Box2,
    above: Vec<Box2>,
    page: isize,
    target: Option<(isize, Box2, Box2)>,
}
#[derive(Default)]
struct WebHit {
    point: (i32, i32),
    page: Option<(isize, Box2)>,
}

// Chromium exposes the visible renderer as a native child. Its rectangle
// already reflects DPI, bookmark bars, full screen and docked side panels.
unsafe extern "system" fn renderer(child: HWND, data: LPARAM) -> i32 {
    unsafe {
        let hit = &mut *(data as *mut WebHit);
        let mut class = [0u16; 64];
        let n = GetClassNameW(child, class.as_mut_ptr(), class.len() as i32);
        if !class[..n as usize]
            .iter()
            .copied()
            .eq("Chrome_RenderWidgetHostHWND".encode_utf16())
            || IsWindowVisible(child) == 0
        {
            return 1;
        }
        if let Some(rect) = crate::capture::page_rect(child)
            && Box2::from(rect).contains(hit.point)
        {
            hit.page = Some((child as isize, rect.into()));
            return 0;
        }
        1
    }
}
fn browser_page(h: HWND, pt: (i32, i32), whole: bool) -> Option<(isize, Box2)> {
    if whole {
        return None;
    }
    let mut hit = WebHit {
        point: pt,
        page: None,
    };
    unsafe {
        EnumChildWindows(h, Some(renderer), (&mut hit as *mut WebHit) as isize);
    }
    hit.page
}
struct Scan {
    scene: Scene,
    point: (i32, i32),
    overlay: HWND,
}
unsafe extern "system" fn scan(h: HWND, data: LPARAM) -> i32 {
    unsafe {
        let s = &mut *(data as *mut Scan);
        if h == s.overlay
            || IsWindowVisible(h) == 0
            || IsIconic(h) != 0
            || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0
        {
            return 1;
        }
        let mut raw: RECT = zeroed();
        if GetWindowRect(h, &mut raw) == 0 || s.scene.bounds.clip(raw.into()).is_none() {
            return 1;
        }
        let mut cloak = 0u32;
        if DwmGetWindowAttribute(h, DWMWA_CLOAKED as _, (&mut cloak as *mut u32).cast(), 4) >= 0
            && cloak != 0
        {
            return 1;
        }
        let mut visible: RECT = zeroed();
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS as _,
            (&mut visible as *mut RECT).cast(),
            size_of::<RECT>() as _,
        ) < 0
        {
            visible = raw
        }
        let rect = Box2::from(visible);
        if !rect.contains(s.point) {
            s.scene.above.push(rect);
            return 1;
        }
        let mut id = 0;
        GetWindowThreadProcessId(h, &mut id);
        let mut class = [0u16; 128];
        let len = GetClassNameW(h, class.as_mut_ptr(), 128);
        let class = String::from_utf16_lossy(&class[..len as usize]);
        if id != std::process::id()
            && !matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "#32768"
            )
            && raw.right - raw.left >= 16
            && raw.bottom - raw.top >= 16
        {
            s.scene.target = Some((h as isize, raw.into(), rect));
            if class.starts_with("Chrome_WidgetWin_")
                && let Some((child, page)) = browser_page(h, s.point, super::capture::pressed(0x10))
                && page.clip(raw.into()) == Some(page)
            {
                s.scene.page = child;
                s.scene.target = Some((h as isize, page, page));
            }
        }
        0
    }
}
const DIM: u32 = 0xab060d20;
const BLUE: u32 = 0xff1875ff;
// Nonzero alpha keeps the entire layered window hit-testable, including the lit area.
const LIT: u32 = 0x01000000;
impl Scene {
    fn area(&self) -> Option<Area> {
        self.target.map(|(win, r, _)| Area {
            win,
            page: self.page,
            x: r.0,
            y: r.1,
            w: r.2 - r.0,
            h: r.3 - r.1,
        })
    }
    fn paint(&self, pixels: &mut [u32], stroke: i32) {
        let b = self.bounds;
        let width = (b.2 - b.0) as usize;
        pixels.fill(DIM);
        let Some((_, _, target)) = self.target else {
            return;
        };
        let mut fill = |rect: Box2, value: u32| {
            if let Some(r) = b.clip(rect) {
                for y in r.1..r.3 {
                    let offset = (y - b.1) as usize * width;
                    pixels[offset + (r.0 - b.0) as usize..offset + (r.2 - b.0) as usize].fill(value)
                }
            }
        };
        fill(target, BLUE);
        fill(target.inset(stroke), 0xffe0f1ff);
        fill(target.inset(stroke + 1), LIT);
        for &r in &self.above {
            if let Some(overlap) = r.clip(target) {
                fill(overlap, DIM)
            }
        }
    }
}
#[derive(Default)]
struct Input {
    release: Option<(i32, i32)>,
}
unsafe extern "system" fn events(
    w: HWND,
    m: u32,
    k: WPARAM,
    l: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        if m == WM_LBUTTONUP {
            (*(data as *mut Input)).release = {
                let mut pt = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                ClientToScreen(w, &mut pt);
                Some((pt.x, pt.y))
            };
            return 0;
        }
        if m == WM_LBUTTONDOWN {
            return 0;
        }
        DefSubclassProc(w, m, k, l)
    }
}
pub struct Picker {
    hwnd: HWND,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    bounds: Box2,
    last: Option<(Scene, Box2)>,
    input: Box<Input>,
}
impl Drop for Picker {
    fn drop(&mut self) {
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(events), 1);
            DestroyWindow(self.hwnd);
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
impl Picker {
    pub fn new() -> Option<Self> {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            Self::create(x, y, w, h)
        }
    }
    fn create(x: i32, y: i32, w: i32, h: i32) -> Option<Self> {
        unsafe {
            if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > 100_000_000 {
                return None;
            }
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                windows_sys::w!("STATIC"),
                nil(),
                WS_POPUP | 0x100,
                x,
                y,
                w,
                h,
                nil(),
                nil(),
                nil(),
                nil(),
            );
            if hwnd.is_null() {
                return None;
            }
            let dc = CreateCompatibleDC(nil());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biBitCount = 32;
            let mut bits = nil();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, nil(), 0);
            let old = SelectObject(dc, bmp);
            let mut p = Self {
                hwnd,
                dc,
                bmp,
                old,
                bits: bits.cast(),
                bounds: Box2(x, y, x + w, y + h),
                last: None,
                input: Box::default(),
            };
            if old.is_null()
                || bits.is_null()
                || SetWindowSubclass(
                    hwnd,
                    Some(events),
                    1,
                    (&mut *p.input as *mut Input) as usize,
                ) == 0
            {
                return None;
            }
            p.refresh(point()).ok()?;
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(p)
        }
    }
    pub fn poll(&mut self) -> Result<Option<Area>, ()> {
        let click = self.input.release.take();
        self.refresh(click.unwrap_or_else(point))?;
        if click.is_some() {
            Ok(self.last.as_ref().and_then(|(s, _)| s.area()))
        } else {
            Ok(None)
        }
    }
    fn refresh(&mut self, pt: (i32, i32)) -> Result<(), ()> {
        unsafe {
            let b = self.bounds;
            let mut scan_state = Scan {
                scene: Scene {
                    bounds: b,
                    ..Default::default()
                },
                point: pt,
                overlay: self.hwnd,
            };
            EnumWindows(Some(scan), (&mut scan_state as *mut Scan) as isize);
            let scene = scan_state.scene;
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as _;
            let monitor = if GetMonitorInfoW(
                MonitorFromPoint(POINT { x: pt.0, y: pt.1 }, MONITOR_DEFAULTTONEAREST),
                &mut info,
            ) != 0
            {
                Box2::from(info.rcMonitor)
            } else {
                b
            };
            if self
                .last
                .as_ref()
                .is_some_and(|(prev, m)| prev == &scene && *m == monitor)
            {
                return Ok(());
            }
            let w = b.2 - b.0;
            let h = b.3 - b.1;
            let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(self.hwnd).max(96) as i32;
            let pixels = std::slice::from_raw_parts_mut(self.bits, (w * h) as usize);
            scene.paint(pixels, (dpi / 48).max(2));
            let message = if scene.page != 0 {
                "網頁內容 · Shift 整個視窗 · Esc 取消"
            } else if scene.target.is_some() {
                "整個視窗 · 點一下選取 · Esc 取消"
            } else {
                "點選目標視窗，Esc 取消"
            };
            hint(
                self.dc,
                pixels,
                b,
                monitor,
                dpi,
                crate::lang::native(message),
            );
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if UpdateLayeredWindow(
                self.hwnd,
                nil(),
                &POINT { x: b.0, y: b.1 },
                &SIZE { cx: w, cy: h },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(());
            }
            self.last = Some((scene, monitor));
            Ok(())
        }
    }
}
// Draw into the alpha surface directly; no desktop pixels are read.
unsafe fn hint(dc: HDC, pixels: &mut [u32], bounds: Box2, monitor: Box2, scale: i32, label: &str) {
    unsafe {
        let w = bounds.2 - bounds.0;
        let width = (450 * scale / 96).min(monitor.2 - monitor.0);
        let height = 42 * scale / 96;
        let x = (monitor.0 + monitor.2 - width) / 2 - bounds.0;
        let y = monitor.1 - bounds.1 + 16 * scale / 96;
        if x < 0 || y < 0 || x + width > w || y + height > bounds.3 - bounds.1 {
            return;
        }
        let radius = height / 2;
        let limits = |dy: i32| {
            let d = dy - radius;
            let margin = radius - ((radius * radius - d * d).max(0) as f32).sqrt() as i32;
            let off = ((y + dy) * w + x) as usize;
            off + margin as usize..off + (width - margin) as usize
        };
        for dy in 0..height {
            let row = &mut pixels[limits(dy)];
            row.fill(if dy < 2 || dy >= height - 2 {
                0xffffffff
            } else {
                0xffdceaff
            });
            row[0] = 0xffffffff;
            let n = row.len();
            row[n - 1] = 0xffffffff;
        }
        let font = CreateFontW(
            -16 * scale / 96,
            0,
            0,
            0,
            550,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            windows_sys::w!("Microsoft JhengHei UI"),
        );
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00572b0b);
        let mut rect = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let mut label: Vec<u16> = label.encode_utf16().collect();
        DrawTextW(
            dc,
            label.as_mut_ptr(),
            label.len() as i32,
            &mut rect,
            DT_SINGLELINE | DT_CENTER | DT_VCENTER,
        );
        SelectObject(dc, old);
        DeleteObject(font);
        GdiFlush();
        for dy in 0..height {
            for px in &mut pixels[limits(dy)] {
                *px |= 0xff000000;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_mask_lifecycle() {
        unsafe {
            let mut picker = Picker::create(-12000, -12000, 640, 300).expect("layered picker");
            let h = picker.hwnd;
            assert_ne!(IsWindowVisible(h), 0);
            SendMessageW(h, WM_LBUTTONUP, 0, (50 << 16) | 100);
            assert_eq!(picker.input.release.take(), Some((-11900, -11950)));
            let pixels = std::slice::from_raw_parts_mut(picker.bits, 640 * 300);
            hint(picker.dc, pixels, picker.bounds, picker.bounds, 96, "Pick");
            assert_ne!(pixels[32 * 640 + 320], DIM);
            drop(picker);
            assert_eq!(IsWindow(h), 0);
        }
    }
    #[test]
    fn overlap_and_negative_coordinates() {
        let mut buf = vec![0; 120 * 80];
        let mut scene = Scene {
            page: 0,
            bounds: Box2(-60, -20, 60, 60),
            above: vec![Box2(-5, 0, 20, 40)],
            target: Some((8, Box2(-42, -12, 42, 52), Box2(-40, -10, 40, 50))),
        };
        scene.paint(&mut buf, 2);
        let i = |x: i32, y: i32| ((y + 20) * 120 + x + 60) as usize;
        assert_eq!(buf[i(-30, 10)], LIT);
        assert_eq!(buf[i(0, 10)], DIM);
        assert_eq!(buf[i(-40, 10)], BLUE);
        assert_eq!(buf[i(50, 10)], DIM);
        assert_eq!(scene.area().unwrap().w, 84);
        scene.target = None;
        scene.paint(&mut buf, 2);
        assert!(buf.iter().all(|v| *v == DIM));
    }
    #[test]
    fn page_and_toolbar_hit_testing() {
        use crate::capture::Grab;
        unsafe {
            // A private offscreen window with a Chromium-style child; no desktop reads.
            let mut class = WNDCLASSW::default();
            assert_ne!(
                GetClassInfoW(nil(), windows_sys::w!("STATIC"), &mut class),
                0
            );
            class.hInstance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(nil());
            class.lpszClassName = windows_sys::w!("Chrome_RenderWidgetHostHWND");
            assert_ne!(RegisterClassW(&class), 0);
            let parent = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                windows_sys::w!("STATIC"),
                nil(),
                WS_POPUP | 6,
                -16000,
                -15000,
                400,
                300,
                nil(),
                nil(),
                nil(),
                nil(),
            );
            assert!(!parent.is_null());
            let child = CreateWindowExW(
                0,
                class.lpszClassName,
                nil(),
                WS_CHILD | WS_VISIBLE | 6,
                10,
                75,
                380,
                215,
                parent,
                nil(),
                class.hInstance,
                nil(),
            );
            assert!(!child.is_null());
            ShowWindow(parent, SW_SHOWNOACTIVATE);
            let pt = (-15800, -14850);
            assert!(browser_page(parent, (-15800, -14970), false).is_none());
            assert!(browser_page(parent, pt, true).is_none());
            let (page, r) = browser_page(parent, pt, false).unwrap();
            assert_eq!(r, Box2(-15989, -14924, -15611, -14711));
            let scene = Scene {
                target: Some((parent as isize, r, r)),
                page,
                ..Default::default()
            };
            let a = scene.area().unwrap();
            assert_eq!(a.page, child as isize);
            let mut g = Grab::new(a).unwrap();
            assert_eq!(g.frame(false).unwrap().len(), 378 * 213 * 4);
            SetWindowPos(
                parent,
                nil(),
                -14000,
                -13000,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            assert!(g.frame(false).is_ok());
            ShowWindow(child, SW_HIDE);
            assert!(browser_page(parent, (-13800, -12850), false).is_none());
            assert!(g.frame(false).is_err());
            DestroyWindow(parent);
            UnregisterClassW(class.lpszClassName, class.hInstance);
        }
    }
}

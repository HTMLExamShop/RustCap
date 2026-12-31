use std::{
    mem::{size_of, zeroed},
    ptr::null_mut as nil,
};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
#[derive(Clone, Copy, Default, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub win: isize,
    pub page: isize,
}
pub fn full() -> Area {
    unsafe {
        Area {
            x: 0,
            y: 0,
            w: GetSystemMetrics(0),
            h: GetSystemMetrics(1),
            ..Default::default()
        }
    }
}
pub fn point() -> (i32, i32) {
    unsafe {
        let mut p = zeroed();
        GetCursorPos(&mut p);
        (p.x, p.y)
    }
}
pub fn pressed(k: i32) -> bool {
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(k) < 0 }
}
pub struct Grab {
    a: Area,
    dc: HDC,
    mem: HDC,
    bmp: HBITMAP,
    prev: HGDIOBJ,
    bits: *mut u8,
    surface: (i32, i32),
}
impl Drop for Grab {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem, self.prev);
            DeleteObject(self.bmp);
            DeleteDC(self.mem);
            ReleaseDC(nil(), self.dc);
        }
    }
}
// Exclude Chromium's one-pixel rounded-out edge at fractional DPI.
pub fn page_rect(child: HWND) -> Option<RECT> {
    let mut r = window_rect(child).ok()?;
    if unsafe { IsWindowVisible(child) } == 0 || r.right - r.left < 18 || r.bottom - r.top < 18 {
        return None;
    }
    r.left += 1;
    r.top += 1;
    r.right -= 1;
    r.bottom -= 1;
    Some(r)
}

fn window_rect(h: HWND) -> Result<RECT, String> {
    let mut rect = RECT::default();
    if unsafe { IsIconic(h) != 0 || GetWindowRect(h, &mut rect) == 0 } {
        return Err("視窗已關閉、最小化或改變大小".into());
    }
    Ok(rect)
}

impl Grab {
    pub fn new(a: Area) -> Result<Self, String> {
        unsafe {
            if a.w < 2 || a.h < 2 || a.w > 16384 || a.h > 16384 {
                return Err("範圍大小無效".into());
            }
            if a.win == 0 && a.page != 0 {
                return Err("範圍大小無效".into());
            }
            let surface = if a.page == 0 {
                (a.w, a.h)
            } else {
                let r = window_rect(a.win as HWND)?;
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                if !(a.w..=16384).contains(&w) || !(a.h..=16384).contains(&h) {
                    return Err("範圍大小無效".into());
                }
                (w, h)
            };
            let dc = GetDC(nil());
            let mem = CreateCompatibleDC(dc);
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
            info.bmiHeader.biWidth = surface.0;
            info.bmiHeader.biHeight = -surface.1;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut ptr = nil();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, nil(), 0);
            let prev = SelectObject(mem, bmp);
            let g = Self {
                a,
                dc,
                mem,
                bmp,
                prev,
                bits: ptr.cast(),
                surface,
            };
            if prev.is_null() || ptr.is_null() {
                return Err("無法建立畫面緩衝區".into());
            }
            Ok(g)
        }
    }
    pub fn frame(&mut self, cursor: bool) -> Result<&[u8], String> {
        unsafe {
            let mut a = self.a;
            let mut offset = 0;
            if a.win != 0 {
                let h = a.win as HWND;
                let r = window_rect(h)?;
                if (r.right - r.left, r.bottom - r.top) != self.surface {
                    return Err("視窗已關閉、最小化或改變大小".into());
                }
                let mut crop = r;
                if a.page != 0 {
                    let child = a.page as HWND;
                    crop = page_rect(child).ok_or("網頁範圍已變更，請重新選取")?;
                    if IsChild(h, child) == 0
                        || crop.right - crop.left != a.w
                        || crop.bottom - crop.top != a.h
                        || crop.left < r.left
                        || crop.top < r.top
                        || crop.right > r.right
                        || crop.bottom > r.bottom
                    {
                        return Err("網頁範圍已變更，請重新選取".into());
                    }
                }
                a.x = r.left;
                a.y = r.top;
                offset = ((crop.top - r.top) as usize * self.surface.0 as usize
                    + (crop.left - r.left) as usize)
                    * 4;
                // Ask the top-level compositor to paint. The renderer HWND
                // itself is only an accessibility/input surface in Chromium.
                const PW_RENDERFULLCONTENT: u32 = 2;
                if PrintWindow(h, self.mem, PW_RENDERFULLCONTENT) == 0 {
                    return Err("此視窗不支援擷取".into());
                }
                // Reject a tab switch or layout change during painting.
                if a.page != 0 {
                    let end = window_rect(h)?;
                    let after = page_rect(a.page as HWND).ok_or("網頁範圍已變更，請重新選取")?;
                    if after.left - end.left != crop.left - r.left
                        || after.top - end.top != crop.top - r.top
                        || after.right - after.left != a.w
                        || after.bottom - after.top != a.h
                    {
                        return Err("網頁範圍已變更，請重新選取".into());
                    }
                }
            } else if BitBlt(
                self.mem,
                0,
                0,
                a.w,
                a.h,
                self.dc,
                a.x,
                a.y,
                SRCCOPY | CAPTUREBLT,
            ) == 0
            {
                return Err("擷取失敗".into());
            }
            if cursor {
                let mut c: CURSORINFO = zeroed();
                c.cbSize = size_of::<CURSORINFO>() as _;
                let mut i = zeroed();
                if GetCursorInfo(&mut c) != 0
                    && c.flags == CURSOR_SHOWING
                    && GetIconInfo(c.hCursor, &mut i) != 0
                {
                    DrawIconEx(
                        self.mem,
                        c.ptScreenPos.x - a.x - i.xHotspot as i32,
                        c.ptScreenPos.y - a.y - i.yHotspot as i32,
                        c.hCursor,
                        0,
                        0,
                        0,
                        nil(),
                        DI_NORMAL,
                    );
                    DeleteObject(i.hbmMask);
                    DeleteObject(i.hbmColor);
                }
            }
            GdiFlush();
            if a.page != 0 {
                // Compact top-down BGRA rows in place. Each destination
                // starts at or before its validated source and may overlap.
                let stride = self.surface.0 as usize * 4;
                let row = a.w as usize * 4;
                for y in 0..a.h as usize {
                    std::ptr::copy(
                        self.bits.add(offset + y * stride),
                        self.bits.add(y * row),
                        row,
                    );
                }
            }
            Ok(std::slice::from_raw_parts(
                self.bits,
                a.w as usize * a.h as usize * 4,
            ))
        }
    }
}
#[link(name = "user32")]
unsafe extern "system" {
    fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> i32;
}
pub fn videos() -> std::path::PathBuf {
    unsafe {
        use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
        let mut p = nil();
        if SHGetKnownFolderPath(&FOLDERID_Videos, 0, nil(), &mut p) == 0 {
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            CoTaskMemFree(p.cast());
            return std::path::PathBuf::from(s).join("RustCap");
        }
        std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
            .join("Videos/RustCap")
    }
}

// Layered windows intercept clicks so selecting a region cannot drag desktop files.
pub struct Overlay(HWND, HWND);
impl Overlay {
    pub fn show() -> Option<Self> {
        unsafe {
            let create = |style| {
                CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    windows_sys::w!("STATIC"),
                    nil(),
                    WS_POPUP | style,
                    0,
                    0,
                    1,
                    1,
                    nil(),
                    nil(),
                    nil(),
                    nil(),
                )
            };
            let o = Self(create(4), create(6));
            if o.0.is_null()
                || o.1.is_null()
                || SetLayeredWindowAttributes(o.0, 0, 68, LWA_ALPHA) == 0
                || SetLayeredWindowAttributes(o.1, 0, 86, LWA_ALPHA) == 0
            {
                return None;
            }
            if SetWindowPos(
                o.0,
                HWND_TOPMOST,
                GetSystemMetrics(76),
                GetSystemMetrics(77),
                GetSystemMetrics(78),
                GetSystemMetrics(79),
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            ) == 0
            {
                return None;
            }
            Some(o)
        }
    }
    pub fn mark(&self, a: Area) {
        unsafe {
            SetWindowPos(
                self.1,
                HWND_TOPMOST,
                a.x,
                a.y,
                a.w.max(1),
                a.h.max(1),
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.1);
            DestroyWindow(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_only_private_test_window() {
        unsafe {
            // Only our own offscreen test surface. No screen or clipboard access.
            let w = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                nil(),
                WS_POPUP | 6,
                0,
                0,
                320,
                180,
                nil(),
                nil(),
                nil(),
                nil(),
            );
            assert!(!w.is_null());
            SetWindowPos(
                w,
                HWND_BOTTOM,
                -10000,
                -10000,
                320,
                180,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            UpdateWindow(w);
            let a = Area {
                x: 0,
                y: 0,
                w: 320,
                h: 180,
                win: w as isize,
                ..Default::default()
            };
            let mut g = Grab::new(a).unwrap();
            let frame = g.frame(false).unwrap();
            assert_eq!(frame.len(), 320 * 180 * 4);
            assert!(
                frame
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[0] > 230 && p[1] > 230 && p[2] > 230)
            );
            DestroyWindow(w);
            assert!(g.frame(false).is_err());
        }
    }

    #[test]
    fn paused_window_recording() {
        use crate::worker::{Cmd, Options, record};
        use std::{sync::mpsc, thread, time::Duration};
        let root = std::env::temp_dir().join(format!(
            "rustcap-check-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_micros()
        ));
        unsafe {
            let w = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                nil(),
                WS_POPUP | 6,
                0,
                0,
                320,
                180,
                nil(),
                nil(),
                nil(),
                nil(),
            );
            assert!(!w.is_null());
            SetWindowPos(
                w,
                HWND_BOTTOM,
                -10000,
                -10000,
                320,
                180,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            UpdateWindow(w);
            let opts = Options {
                root: root.clone(),
                a: Area {
                    x: -10000,
                    y: -10000,
                    w: 320,
                    h: 180,
                    win: w as isize,
                    ..Default::default()
                },
                system: false,
                mic: false,
                cursor: false,
                gpu: false,
                ..Default::default()
            };
            let (png, rgba) = opts.png_file().unwrap();
            assert_eq!(rgba.len(), 320 * 180 * 4);
            assert_eq!(&std::fs::read(&png).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
            std::fs::remove_file(&png).unwrap();
            std::fs::remove_dir(png.parent().unwrap()).unwrap();
            let (tx, rx) = mpsc::channel();
            let (send, ready) = mpsc::channel();
            let controller = thread::spawn(move || {
                ready.recv_timeout(Duration::from_secs(10)).unwrap();
                for c in [Cmd::Pause(true), Cmd::Pause(false), Cmd::Stop] {
                    thread::sleep(Duration::from_millis(250));
                    tx.send(c).unwrap();
                }
            });
            let result = record(opts, false, rx, send);
            DestroyWindow(w);
            let file = result.unwrap();
            controller.join().unwrap();
            assert_eq!(file.extension().unwrap(), "mp4");
            let data = std::fs::read(&file).unwrap();
            let offset = data.windows(4).position(|x| x == b"mvhd").unwrap();
            let n = |at: usize| {
                u32::from_be_bytes(data[offset + at..offset + at + 4].try_into().unwrap())
            };
            let seconds = n(20) as f64 / n(16) as f64;
            assert!((0.3..0.72).contains(&seconds), "{seconds}");
            std::fs::remove_file(&file).unwrap();
            std::fs::remove_dir(file.parent().unwrap()).unwrap();
            std::fs::remove_dir(root).unwrap();
        }
    }
}

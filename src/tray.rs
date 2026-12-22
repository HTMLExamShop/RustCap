use std::sync::atomic::{AtomicUsize, Ordering};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
static EVENT: AtomicUsize = AtomicUsize::new(0);
pub fn event() -> usize {
    EVENT.swap(0, Ordering::Relaxed)
}
const MSG: u32 = WM_APP + 21;
unsafe extern "system" fn handler(
    w: HWND,
    m: u32,
    k: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    unsafe {
        if m == WM_HOTKEY {
            EVENT.store(k, Ordering::Relaxed);
            return 0;
        }
        if m == MSG {
            if l as u32 == WM_LBUTTONUP {
                EVENT.store(4, Ordering::Relaxed)
            }
            if l as u32 == WM_RBUTTONUP {
                let menu = CreatePopupMenu();
                let mut p = std::mem::zeroed();
                GetCursorPos(&mut p);
                for (id, title) in [(4, "顯示／隱藏"), (2, "暫停／繼續"), (5, "停止")] {
                    let s: Vec<u16> = crate::lang::native(title)
                        .encode_utf16()
                        .chain([0])
                        .collect();
                    AppendMenuW(menu, MF_STRING, id, s.as_ptr());
                }
                SetForegroundWindow(w);
                let id = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    p.x,
                    p.y,
                    0,
                    w,
                    std::ptr::null(),
                );
                DestroyMenu(menu);
                EVENT.store(id as usize, Ordering::Relaxed);
            }
            return 0;
        }
        DefSubclassProc(w, m, k, l)
    }
}
pub struct Tray {
    data: NOTIFYICONDATAW,
    pub exclude: bool,
    pub ok: bool,
}
impl Tray {
    pub fn new(hwnd: isize) -> Self {
        unsafe {
            let w = hwnd as HWND;
            let mut d: NOTIFYICONDATAW = std::mem::zeroed();
            d.cbSize = std::mem::size_of_val(&d) as _;
            d.hWnd = w;
            d.uID = 1;
            d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            d.uCallbackMessage = MSG;
            d.hIcon = LoadIconW(
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
                std::ptr::without_provenance::<u16>(1),
            );
            for (a, b) in d.szTip.iter_mut().zip("RustCap".encode_utf16()) {
                *a = b
            }
            let ok = SetWindowSubclass(w, Some(handler), 1, 0) != 0
                && Shell_NotifyIconW(NIM_ADD, &d) != 0;
            Self {
                data: d,
                exclude: false,
                ok,
            }
        }
    }
    pub fn set_capture_exclusion(&mut self, enabled: bool) {
        let affinity = if enabled {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        if unsafe { SetWindowDisplayAffinity(self.data.hWnd, affinity) } != 0 {
            self.exclude = enabled;
        }
    }
    pub fn register(&self, keys: [u32; 4]) -> String {
        unsafe {
            let mut errors = vec![];
            for i in 1..=4 {
                UnregisterHotKey(self.data.hWnd, i);
            }
            for (i, k) in keys.into_iter().enumerate() {
                if RegisterHotKey(
                    self.data.hWnd,
                    i as i32 + 1,
                    MOD_CONTROL | MOD_NOREPEAT,
                    111 + k,
                ) == 0
                {
                    errors.push(format!("Ctrl+F{k}"))
                }
            }
            if errors.is_empty() {
                String::new()
            } else {
                format!("{}: {}", crate::lang::tr("快捷鍵衝突"), errors.join(", "))
            }
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            for i in 1..=4 {
                UnregisterHotKey(self.data.hWnd, i);
            }
            Shell_NotifyIconW(NIM_DELETE, &self.data);
            RemoveWindowSubclass(self.data.hWnd, Some(handler), 1);
        }
    }
}

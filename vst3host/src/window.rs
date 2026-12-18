//! Finestra (HWND) che ospita l'interfaccia di un plug-in: usata da VST3, VST2 e CLAP.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

/// Finestra principale dell'host: le finestre dei plug-in le restano sopra.
static OWNER: AtomicIsize = AtomicIsize::new(0);

pub fn set_owner_window(hwnd: isize) {
    OWNER.store(hwnd, Ordering::Relaxed);
}

/// Finestra dell'interfaccia di un plug-in. Chiudendola (X) viene solo nascosta e `is_open` diventa falso.
pub struct HostWindow {
    hwnd: isize,
    closed: Box<AtomicBool>,
}

impl HostWindow {
    pub fn hwnd(&self) -> isize {
        self.hwnd
    }
    pub fn is_open(&self) -> bool {
        !self.closed.load(Ordering::Relaxed)
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::Once;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const CLASS: &str = "SonoraPluginWindow";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_CLOSE {
            let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const AtomicBool;
            if !p.is_null() {
                unsafe { (*p).store(true, Ordering::Relaxed) };
            }
            unsafe { ShowWindow(hwnd, SW_HIDE) };
            return 0;
        }
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }

    fn register() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| unsafe {
            let name = wide(CLASS);
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: GetModuleHandleW(std::ptr::null()),
                hIcon: std::ptr::null_mut(),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: name.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };
            RegisterClassExW(&wc);
            std::mem::forget(name);
        });
    }

    const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;

    pub fn outer_size(w: i32, h: i32) -> (i32, i32) {
        let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
        unsafe { AdjustWindowRectEx(&mut r, STYLE, 0, 0) };
        (r.right - r.left, r.bottom - r.top)
    }

    pub fn resize_window(hwnd: isize, w: i32, h: i32) {
        if hwnd == 0 {
            return;
        }
        let (ow, oh) = outer_size(w, h);
        unsafe { SetWindowPos(hwnd as HWND, std::ptr::null_mut(), 0, 0, ow, oh, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    impl HostWindow {
        /// Crea la finestra (nascosta) con l'area interna di `w`×`h` pixel.
        pub fn create(title: &str, w: i32, h: i32) -> Result<HostWindow, String> {
            register();
            let (ow, oh) = outer_size(w.max(100), h.max(60));
            let class = wide(CLASS);
            let t = wide(title);
            unsafe {
                let hwnd = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    t.as_ptr(),
                    STYLE,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    ow,
                    oh,
                    OWNER.load(Ordering::Relaxed) as HWND,
                    std::ptr::null_mut(),
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                );
                if hwnd.is_null() {
                    return Err(engine::lang::tx("impossibile creare la finestra del plug-in", "could not create the plug-in window").into());
                }
                let closed = Box::new(AtomicBool::new(false));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, &*closed as *const AtomicBool as isize);
                Ok(HostWindow { hwnd: hwnd as isize, closed })
            }
        }

        pub fn show(&self) {
            unsafe {
                ShowWindow(self.hwnd as HWND, SW_SHOW);
                SetForegroundWindow(self.hwnd as HWND);
            }
        }

        pub fn resize(&self, w: i32, h: i32) {
            resize_window(self.hwnd, w, h);
        }

        /// Gestisce i messaggi in coda (i plug-in VST2 e CLAP disegnano con il thread dell'interfaccia).
        pub fn pump() {}
    }

    impl Drop for HostWindow {
        fn drop(&mut self) {
            unsafe {
                SetWindowLongPtrW(self.hwnd as HWND, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd as HWND);
            }
        }
    }
}

#[cfg(windows)]
pub use imp::resize_window;

#[cfg(not(windows))]
pub fn resize_window(_hwnd: isize, _w: i32, _h: i32) {}

#[cfg(not(windows))]
impl HostWindow {
    pub fn create(_title: &str, _w: i32, _h: i32) -> Result<HostWindow, String> {
        let _ = AtomicIsize::new(0);
        Err(engine::lang::tx("le interfacce dei plug-in sono disponibili solo su Windows", "plug-in editors are only available on Windows").into())
    }
    pub fn show(&self) {}
    pub fn resize(&self, _w: i32, _h: i32) {}
    pub fn pump() {}
}

#[cfg(not(windows))]
impl Drop for HostWindow {
    fn drop(&mut self) {
        let _ = (self.hwnd, &self.closed);
    }
}

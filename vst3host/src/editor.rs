//! Interfaccia grafica di un plug-in VST3 dentro una `HostWindow`.

use std::sync::atomic::{AtomicIsize, Ordering};

use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{ComPtr, ComWrapper};

use crate::com::PlugFrame;
use crate::window::HostWindow;

pub use crate::window::{resize_window, set_owner_window};

pub struct Editor {
    view: ComPtr<IPlugView>,
    frame: ComWrapper<PlugFrame>,
    window: HostWindow,
}

impl Editor {
    pub fn is_open(&self) -> bool {
        self.window.is_open()
    }

    pub fn open(controller: &ComPtr<IEditController>, title: &str) -> Result<Editor, String> {
        unsafe {
            let raw = controller.createView(c"editor".as_ptr());
            let view = ComPtr::from_raw(raw).ok_or(engine::lang::tx("questo plug-in non ha un'interfaccia grafica", "this plug-in has no graphical interface"))?;
            if cfg!(windows) && view.isPlatformTypeSupported(kPlatformTypeHWND) != kResultTrue {
                return Err(engine::lang::tx("interfaccia non compatibile con Windows", "editor not compatible with Windows").into());
            }
            let mut rect = ViewRect { left: 0, top: 0, right: 640, bottom: 480 };
            view.getSize(&mut rect);
            let (w, h) = ((rect.right - rect.left).max(100), (rect.bottom - rect.top).max(60));
            let window = HostWindow::create(title, w, h)?;
            let frame = ComWrapper::new(PlugFrame { hwnd: AtomicIsize::new(window.hwnd()) });
            view.setFrame(frame.as_com_ref::<IPlugFrame>().unwrap().as_ptr());
            if view.attached(window.hwnd() as *mut _, kPlatformTypeHWND) != kResultOk {
                view.setFrame(std::ptr::null_mut());
                return Err(engine::lang::tx("il plug-in non ha aperto la sua interfaccia", "the plug-in did not open its editor").into());
            }
            window.show();
            Ok(Editor { view, frame, window })
        }
    }

    pub fn focus(&self) {
        self.window.show();
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        unsafe {
            self.view.removed();
            self.view.setFrame(std::ptr::null_mut());
        }
        self.frame.hwnd.store(0, Ordering::Relaxed);
    }
}

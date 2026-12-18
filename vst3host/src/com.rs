//! Oggetti COM implementati dall'host e passati ai plug-in.

use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::atomic::{AtomicI32, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComRef, ComWrapper, Interface};

pub fn guid_of(t: *const TUID) -> [u8; 16] {
    unsafe { *(t as *const [u8; 16]) }
}

fn copy_wstring(src: &str, dst: &mut [TChar]) {
    let mut n = 0;
    for (s, d) in src.encode_utf16().zip(dst.iter_mut()) {
        *d = s as TChar;
        n += 1;
    }
    dst[n.min(dst.len() - 1)] = 0;
}

/// Restituisce l'oggetto `obj` tramite queryInterface su `iid` (il chiamante riceve un riferimento).
unsafe fn hand_out<C: Class>(w: ComWrapper<C>, iid: *const TUID, obj: *mut *mut c_void) -> tresult
where
    C::Interfaces: vst3::com_scrape_types::InterfaceList,
{
    let Some(u) = w.to_com_ptr::<FUnknown>() else { return kNoInterface };
    let p = u.as_ptr();
    unsafe { ((*(*p).vtbl).queryInterface)(p, iid as *mut TUID, obj) }
}

// ------------------------------------------------------------ IHostApplication

pub struct HostApp;

impl Class for HostApp {
    type Interfaces = (IHostApplication,);
}

impl IHostApplicationTrait for HostApp {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        copy_wstring("Sonora", unsafe { &mut *name });
        kResultOk
    }

    unsafe fn createInstance(&self, cid: *mut TUID, iid: *mut TUID, obj: *mut *mut c_void) -> tresult {
        let c = guid_of(cid);
        if c == IMessage::IID {
            unsafe { hand_out(ComWrapper::new(Message::new()), iid, obj) }
        } else if c == IAttributeList::IID {
            unsafe { hand_out(ComWrapper::new(AttributeList::default()), iid, obj) }
        } else {
            unsafe { *obj = std::ptr::null_mut() };
            kResultFalse
        }
    }
}

static HOST: OnceLock<ComWrapper<HostApp>> = OnceLock::new();

/// Puntatore al contesto host da passare a `initialize`.
pub fn host_context() -> *mut FUnknown {
    let h = HOST.get_or_init(|| ComWrapper::new(HostApp));
    h.as_com_ref::<IHostApplication>().unwrap().as_ptr() as *mut FUnknown
}

// ------------------------------------------------------------ IMessage / IAttributeList

enum Attr {
    Int(i64),
    Float(f64),
    Str(Vec<u16>),
    Bin(Vec<u8>),
}

#[derive(Default)]
pub struct AttributeList {
    map: RefCell<HashMap<Vec<u8>, Attr>>,
}

impl Class for AttributeList {
    type Interfaces = (IAttributeList,);
}

fn key(id: IAttributeList_::AttrID) -> Vec<u8> {
    if id.is_null() { Vec::new() } else { unsafe { CStr::from_ptr(id) }.to_bytes().to_vec() }
}

impl IAttributeListTrait for AttributeList {
    unsafe fn setInt(&self, id: IAttributeList_::AttrID, value: int64) -> tresult {
        self.map.borrow_mut().insert(key(id), Attr::Int(value));
        kResultOk
    }
    unsafe fn getInt(&self, id: IAttributeList_::AttrID, value: *mut int64) -> tresult {
        match self.map.borrow().get(&key(id)) {
            Some(Attr::Int(v)) => {
                unsafe { *value = *v };
                kResultOk
            }
            _ => kResultFalse,
        }
    }
    unsafe fn setFloat(&self, id: IAttributeList_::AttrID, value: f64) -> tresult {
        self.map.borrow_mut().insert(key(id), Attr::Float(value));
        kResultOk
    }
    unsafe fn getFloat(&self, id: IAttributeList_::AttrID, value: *mut f64) -> tresult {
        match self.map.borrow().get(&key(id)) {
            Some(Attr::Float(v)) => {
                unsafe { *value = *v };
                kResultOk
            }
            _ => kResultFalse,
        }
    }
    unsafe fn setString(&self, id: IAttributeList_::AttrID, s: *const TChar) -> tresult {
        let mut v = Vec::new();
        if !s.is_null() {
            let mut i = 0;
            while unsafe { *s.add(i) } != 0 {
                v.push(unsafe { *s.add(i) } as u16);
                i += 1;
            }
        }
        self.map.borrow_mut().insert(key(id), Attr::Str(v));
        kResultOk
    }
    unsafe fn getString(&self, id: IAttributeList_::AttrID, s: *mut TChar, size_bytes: uint32) -> tresult {
        match self.map.borrow().get(&key(id)) {
            Some(Attr::Str(v)) => {
                let cap = (size_bytes as usize / 2).saturating_sub(1);
                let n = v.len().min(cap);
                for (i, c) in v.iter().take(n).enumerate() {
                    unsafe { *s.add(i) = *c as TChar };
                }
                if size_bytes >= 2 {
                    unsafe { *s.add(n) = 0 };
                }
                kResultOk
            }
            _ => kResultFalse,
        }
    }
    unsafe fn setBinary(&self, id: IAttributeList_::AttrID, data: *const c_void, size: uint32) -> tresult {
        let v = if data.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(data as *const u8, size as usize) }.to_vec() };
        self.map.borrow_mut().insert(key(id), Attr::Bin(v));
        kResultOk
    }
    unsafe fn getBinary(&self, id: IAttributeList_::AttrID, data: *mut *const c_void, size: *mut uint32) -> tresult {
        match self.map.borrow().get(&key(id)) {
            Some(Attr::Bin(v)) => {
                // Il puntatore resta valido finché la lista esiste e la voce non cambia.
                unsafe {
                    *data = v.as_ptr() as *const c_void;
                    *size = v.len() as uint32;
                }
                kResultOk
            }
            _ => kResultFalse,
        }
    }
}

pub struct Message {
    id: RefCell<CString>,
    attrs: ComWrapper<AttributeList>,
}

impl Message {
    fn new() -> Self {
        Message { id: RefCell::new(CString::default()), attrs: ComWrapper::new(AttributeList::default()) }
    }
}

impl Class for Message {
    type Interfaces = (IMessage,);
}

impl IMessageTrait for Message {
    unsafe fn getMessageID(&self) -> FIDString {
        self.id.borrow().as_ptr()
    }
    unsafe fn setMessageID(&self, id: FIDString) {
        let s = if id.is_null() { CString::default() } else { unsafe { CStr::from_ptr(id) }.to_owned() };
        *self.id.borrow_mut() = s;
    }
    unsafe fn getAttributes(&self) -> *mut IAttributeList {
        self.attrs.as_com_ref::<IAttributeList>().unwrap().as_ptr()
    }
}

// ------------------------------------------------------------ IComponentHandler

/// Riceve le modifiche ai parametri fatte nell'interfaccia del plug-in e le
/// inoltra al processore (thread audio) tramite una coda.
pub struct ComponentHandler {
    pub queue: Arc<Mutex<Vec<(u32, f64)>>>,
    pub restart_flags: AtomicI32,
    /// Copia delle modifiche per l'interfaccia di Sonora (registrazione dell'automazione).
    pub ui_edits: Arc<Mutex<Vec<(u32, f64)>>>,
    /// Parametri che l'utente sta muovendo nell'interfaccia del plug-in (beginEdit … endEdit).
    pub touched: Arc<Mutex<Vec<u32>>>,
}

impl Class for ComponentHandler {
    type Interfaces = (IComponentHandler,);
}

impl IComponentHandlerTrait for ComponentHandler {
    unsafe fn beginEdit(&self, id: ParamID) -> tresult {
        if let Ok(mut t) = self.touched.lock() {
            if !t.contains(&id) {
                t.push(id);
            }
        }
        kResultOk
    }
    unsafe fn performEdit(&self, id: ParamID, value: ParamValue) -> tresult {
        if let Ok(mut q) = self.queue.lock() {
            if q.len() < 4096 {
                q.push((id, value));
            }
        }
        if let Ok(mut q) = self.ui_edits.lock() {
            if q.len() < 4096 {
                q.push((id, value));
            }
        }
        kResultOk
    }
    unsafe fn endEdit(&self, id: ParamID) -> tresult {
        if let Ok(mut t) = self.touched.lock() {
            t.retain(|x| *x != id);
        }
        kResultOk
    }
    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        self.restart_flags.fetch_or(flags, Ordering::Relaxed);
        kResultOk
    }
}

// ------------------------------------------------------------ IPlugFrame

/// Cornice della finestra dell'editor: permette al plug-in di ridimensionarsi.
pub struct PlugFrame {
    /// HWND della finestra (0 se non ancora creata).
    pub hwnd: AtomicIsize,
}

impl Class for PlugFrame {
    type Interfaces = (IPlugFrame,);
}

impl IPlugFrameTrait for PlugFrame {
    unsafe fn resizeView(&self, view: *mut IPlugView, new_size: *mut ViewRect) -> tresult {
        if view.is_null() || new_size.is_null() {
            return kInvalidArgument;
        }
        let r = unsafe { *new_size };
        crate::editor::resize_window(self.hwnd.load(Ordering::Relaxed), r.right - r.left, r.bottom - r.top);
        if let Some(v) = unsafe { ComRef::from_raw(view) } {
            unsafe { v.onSize(new_size) };
        }
        kResultOk
    }
}

// ------------------------------------------------------------ IBStream

/// Flusso in memoria per salvare e ripristinare lo stato dei plug-in.
#[derive(Default)]
pub struct MemoryStream {
    pub data: RefCell<Vec<u8>>,
    pos: Cell<usize>,
}

impl MemoryStream {
    pub fn from_bytes(b: &[u8]) -> Self {
        MemoryStream { data: RefCell::new(b.to_vec()), pos: Cell::new(0) }
    }
    pub fn rewind(&self) {
        self.pos.set(0);
    }
}

impl Class for MemoryStream {
    type Interfaces = (IBStream,);
}

impl IBStreamTrait for MemoryStream {
    unsafe fn read(&self, buffer: *mut c_void, n: int32, read: *mut int32) -> tresult {
        let data = self.data.borrow();
        let pos = self.pos.get();
        let k = (n.max(0) as usize).min(data.len().saturating_sub(pos));
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr().add(pos), buffer as *mut u8, k) };
        self.pos.set(pos + k);
        if !read.is_null() {
            unsafe { *read = k as int32 };
        }
        kResultOk
    }
    unsafe fn write(&self, buffer: *mut c_void, n: int32, written: *mut int32) -> tresult {
        let n = n.max(0) as usize;
        let src = unsafe { std::slice::from_raw_parts(buffer as *const u8, n) };
        let mut data = self.data.borrow_mut();
        let pos = self.pos.get();
        if data.len() < pos + n {
            data.resize(pos + n, 0);
        }
        data[pos..pos + n].copy_from_slice(src);
        self.pos.set(pos + n);
        if !written.is_null() {
            unsafe { *written = n as int32 };
        }
        kResultOk
    }
    unsafe fn seek(&self, pos: int64, mode: int32, result: *mut int64) -> tresult {
        let len = self.data.borrow().len() as i64;
        let base = match mode {
            0 => 0,
            1 => self.pos.get() as i64,
            2 => len,
            _ => return kInvalidArgument,
        };
        let p = (base + pos).clamp(0, len);
        self.pos.set(p as usize);
        if !result.is_null() {
            unsafe { *result = p };
        }
        kResultOk
    }
    unsafe fn tell(&self, pos: *mut int64) -> tresult {
        if !pos.is_null() {
            unsafe { *pos = self.pos.get() as int64 };
        }
        kResultOk
    }
}

// ------------------------------------------------------------ IEventList

/// Lista eventi usata dal thread audio (mai condivisa tra thread).
pub struct EventList {
    pub events: UnsafeCell<Vec<Event>>,
}

impl EventList {
    pub fn new() -> Self {
        EventList { events: UnsafeCell::new(Vec::with_capacity(512)) }
    }
}

impl Class for EventList {
    type Interfaces = (IEventList,);
}

impl IEventListTrait for EventList {
    unsafe fn getEventCount(&self) -> int32 {
        unsafe { (*self.events.get()).len() as int32 }
    }
    unsafe fn getEvent(&self, index: int32, e: *mut Event) -> tresult {
        match unsafe { (&*self.events.get()).get(index as usize) } {
            Some(ev) => {
                unsafe { *e = *ev };
                kResultOk
            }
            None => kInvalidArgument,
        }
    }
    unsafe fn addEvent(&self, e: *mut Event) -> tresult {
        let v = unsafe { &mut *self.events.get() };
        if v.len() < v.capacity() {
            v.push(unsafe { *e });
            kResultOk
        } else {
            kOutOfMemory
        }
    }
}

// ------------------------------------------------------------ IParameterChanges

pub struct ParamQueue {
    id: Cell<ParamID>,
    pub points: UnsafeCell<Vec<(i32, f64)>>,
}

impl Class for ParamQueue {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for ParamQueue {
    unsafe fn getParameterId(&self) -> ParamID {
        self.id.get()
    }
    unsafe fn getPointCount(&self) -> int32 {
        unsafe { (*self.points.get()).len() as int32 }
    }
    unsafe fn getPoint(&self, index: int32, offset: *mut int32, value: *mut ParamValue) -> tresult {
        match unsafe { (&*self.points.get()).get(index as usize) } {
            Some(&(o, v)) => {
                unsafe {
                    *offset = o;
                    *value = v;
                }
                kResultOk
            }
            None => kInvalidArgument,
        }
    }
    unsafe fn addPoint(&self, offset: int32, value: ParamValue, index: *mut int32) -> tresult {
        let p = unsafe { &mut *self.points.get() };
        if p.len() >= p.capacity() {
            return kOutOfMemory;
        }
        p.push((offset, value));
        if !index.is_null() {
            unsafe { *index = p.len() as int32 - 1 };
        }
        kResultOk
    }
}

/// Insieme di code di parametri preallocate (nessuna allocazione nel thread audio).
pub struct ParameterChanges {
    queues: Vec<ComWrapper<ParamQueue>>,
    used: Cell<usize>,
}

impl ParameterChanges {
    pub fn new(capacity: usize) -> Self {
        let queues = (0..capacity).map(|_| ComWrapper::new(ParamQueue { id: Cell::new(0), points: UnsafeCell::new(Vec::with_capacity(64)) })).collect();
        ParameterChanges { queues, used: Cell::new(0) }
    }

    pub fn clear(&self) {
        for q in &self.queues[..self.used.get()] {
            unsafe { (*q.points.get()).clear() };
        }
        self.used.set(0);
    }

    pub fn is_empty(&self) -> bool {
        self.used.get() == 0
    }

    /// Aggiunge un punto (offset, valore) per il parametro `id`.
    pub fn add(&self, id: ParamID, offset: i32, value: f64) {
        let used = self.used.get();
        let q = match self.queues[..used].iter().find(|q| q.id.get() == id) {
            Some(q) => q,
            None => {
                if used >= self.queues.len() {
                    return;
                }
                let q = &self.queues[used];
                q.id.set(id);
                self.used.set(used + 1);
                q
            }
        };
        let p = unsafe { &mut *q.points.get() };
        if p.len() < p.capacity() {
            // I punti di una coda devono avere offset crescenti.
            if let Some(last) = p.last_mut() {
                if last.0 >= offset {
                    last.1 = value;
                    return;
                }
            }
            p.push((offset, value));
        }
    }
}

impl Class for ParameterChanges {
    type Interfaces = (IParameterChanges,);
}

impl IParameterChangesTrait for ParameterChanges {
    unsafe fn getParameterCount(&self) -> int32 {
        self.used.get() as int32
    }
    unsafe fn getParameterData(&self, index: int32) -> *mut IParamValueQueue {
        if (index as usize) < self.used.get() { self.queues[index as usize].as_com_ref::<IParamValueQueue>().unwrap().as_ptr() } else { std::ptr::null_mut() }
    }
    unsafe fn addParameterData(&self, id: *const ParamID, index: *mut int32) -> *mut IParamValueQueue {
        let id = unsafe { *id };
        let used = self.used.get();
        let i = match self.queues[..used].iter().position(|q| q.id.get() == id) {
            Some(i) => i,
            None => {
                if used >= self.queues.len() {
                    return std::ptr::null_mut();
                }
                self.queues[used].id.set(id);
                self.used.set(used + 1);
                used
            }
        };
        if !index.is_null() {
            unsafe { *index = i as int32 };
        }
        self.queues[i].as_com_ref::<IParamValueQueue>().unwrap().as_ptr()
    }
}

pub fn c_buf_to_string(b: &[c_char]) -> String {
    let bytes: Vec<u8> = b.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

//! Plug-in VST3 di collaudo per l'host di Sonora (non viene distribuito).
//!
//! Classi esportate:
//! - "Sonora Test Synth" (strumento): una sinusoide per nota, parametro 0 = volume.
//! - "Sonora Test Gain" (effetto): moltiplica l'ingresso per il parametro 0.
//! - Un controller condiviso con mappatura CC7 → parametro 0, connessione tramite
//!   messaggi (IMessage allocato dall'host) e, su Windows, un'interfaccia grafica.
//!
//! Lo stato del componente è: f64 volume (LE) + u8 "messaggio ricevuto" (1 se il
//! controller ha raggiunto il processore tramite l'host).

#![allow(non_snake_case, non_upper_case_globals)]

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_void};
use std::ptr;
use std::slice;

use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComRef, ComWrapper, uid};

const SYNTH_CID: TUID = uid(0x5A0E7A11, 0x0B1E4C3D, 0x9A1F2E3D, 0x4C5B6A70);
const GAIN_CID: TUID = uid(0x5A0E7A11, 0x0B1E4C3D, 0x9A1F2E3D, 0x4C5B6A71);
const CTRL_CID: TUID = uid(0x5A0E7A11, 0x0B1E4C3D, 0x9A1F2E3D, 0x4C5B6A72);

fn copy_cstring(src: &str, dst: &mut [c_char]) {
    for (i, b) in src.bytes().take(dst.len() - 1).enumerate() {
        dst[i] = b as c_char;
    }
    dst[src.len().min(dst.len() - 1)] = 0;
}

fn copy_wstring(src: &str, dst: &mut [TChar]) {
    let mut n = 0;
    for (s, d) in src.encode_utf16().zip(dst.iter_mut()) {
        *d = s as TChar;
        n += 1;
    }
    dst[n.min(dst.len() - 1)] = 0;
}

unsafe fn stream_write(s: *mut IBStream, data: &[u8]) -> bool {
    match unsafe { ComRef::from_raw(s) } {
        Some(s) => {
            let mut w = 0;
            unsafe { s.write(data.as_ptr() as *mut c_void, data.len() as i32, &mut w) == kResultOk && w as usize == data.len() }
        }
        None => false,
    }
}

unsafe fn stream_read(s: *mut IBStream, n: usize) -> Option<Vec<u8>> {
    let s = unsafe { ComRef::from_raw(s) }?;
    let mut buf = vec![0u8; n];
    let mut r = 0;
    let ok = unsafe { s.read(buf.as_mut_ptr() as *mut c_void, n as i32, &mut r) };
    (ok == kResultOk && r as usize == n).then_some(buf)
}

// ---------------------------------------------------------------- processore

struct Processor {
    instrument: bool,
    gain: Cell<f64>,
    sample_rate: Cell<f64>,
    /// (nota, fase) delle voci attive.
    voices: RefCell<Vec<(i16, f64)>>,
    msg_received: Cell<bool>,
    processing: Cell<bool>,
}

impl Class for Processor {
    type Interfaces = (IComponent, IAudioProcessor, IConnectionPoint);
}

impl Processor {
    fn new(instrument: bool) -> Self {
        Processor { instrument, gain: Cell::new(0.5), sample_rate: Cell::new(44100.0), voices: RefCell::new(Vec::new()), msg_received: Cell::new(false), processing: Cell::new(false) }
    }
}

impl IPluginBaseTrait for Processor {
    unsafe fn initialize(&self, _context: *mut FUnknown) -> tresult {
        kResultOk
    }
    unsafe fn terminate(&self) -> tresult {
        kResultOk
    }
}

impl IComponentTrait for Processor {
    unsafe fn getControllerClassId(&self, class_id: *mut TUID) -> tresult {
        unsafe { *class_id = CTRL_CID };
        kResultOk
    }
    unsafe fn setIoMode(&self, _mode: IoMode) -> tresult {
        kResultOk
    }
    unsafe fn getBusCount(&self, media: MediaType, dir: BusDirection) -> i32 {
        match (media as MediaTypes, dir as BusDirections) {
            (MediaTypes_::kAudio, BusDirections_::kOutput) => 1,
            (MediaTypes_::kAudio, BusDirections_::kInput) => (!self.instrument) as i32,
            (MediaTypes_::kEvent, BusDirections_::kInput) => self.instrument as i32,
            _ => 0,
        }
    }
    unsafe fn getBusInfo(&self, media: MediaType, dir: BusDirection, index: i32, bus: *mut BusInfo) -> tresult {
        if index != 0 || unsafe { self.getBusCount(media, dir) } == 0 {
            return kInvalidArgument;
        }
        let bus = unsafe { &mut *bus };
        bus.mediaType = media;
        bus.direction = dir;
        bus.channelCount = if media as MediaTypes == MediaTypes_::kAudio { 2 } else { 16 };
        copy_wstring(if media as MediaTypes == MediaTypes_::kAudio { "Main" } else { "MIDI" }, &mut bus.name);
        bus.busType = BusTypes_::kMain as BusType;
        bus.flags = BusInfo_::BusFlags_::kDefaultActive as u32;
        kResultOk
    }
    unsafe fn getRoutingInfo(&self, _i: *mut RoutingInfo, _o: *mut RoutingInfo) -> tresult {
        kNotImplemented
    }
    unsafe fn activateBus(&self, _m: MediaType, _d: BusDirection, _i: i32, _s: TBool) -> tresult {
        kResultOk
    }
    unsafe fn setActive(&self, _state: TBool) -> tresult {
        self.voices.borrow_mut().clear();
        kResultOk
    }
    unsafe fn setState(&self, state: *mut IBStream) -> tresult {
        match unsafe { stream_read(state, 9) } {
            Some(b) => {
                self.gain.set(f64::from_le_bytes(b[..8].try_into().unwrap()));
                kResultOk
            }
            None => kResultFalse,
        }
    }
    unsafe fn getState(&self, state: *mut IBStream) -> tresult {
        let mut b = self.gain.get().to_le_bytes().to_vec();
        b.push(self.msg_received.get() as u8);
        if unsafe { stream_write(state, &b) } { kResultOk } else { kResultFalse }
    }
}

impl IAudioProcessorTrait for Processor {
    unsafe fn setBusArrangements(&self, _i: *mut SpeakerArrangement, _ni: i32, _o: *mut SpeakerArrangement, _no: i32) -> tresult {
        kResultTrue
    }
    unsafe fn getBusArrangement(&self, _dir: BusDirection, index: i32, arr: *mut SpeakerArrangement) -> tresult {
        if index != 0 {
            return kInvalidArgument;
        }
        unsafe { *arr = SpeakerArr::kStereo };
        kResultOk
    }
    unsafe fn canProcessSampleSize(&self, size: i32) -> tresult {
        if size as SymbolicSampleSizes == SymbolicSampleSizes_::kSample32 { kResultOk } else { kNotImplemented }
    }
    unsafe fn getLatencySamples(&self) -> u32 {
        0
    }
    unsafe fn setupProcessing(&self, setup: *mut ProcessSetup) -> tresult {
        self.sample_rate.set(unsafe { (*setup).sampleRate });
        kResultOk
    }
    unsafe fn setProcessing(&self, state: TBool) -> tresult {
        self.processing.set(state != 0);
        kResultOk
    }
    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        let d = unsafe { &*data };
        // Parametri.
        if let Some(pc) = unsafe { ComRef::from_raw(d.inputParameterChanges) } {
            for i in 0..unsafe { pc.getParameterCount() } {
                if let Some(q) = unsafe { ComRef::from_raw(pc.getParameterData(i)) } {
                    let n = unsafe { q.getPointCount() };
                    if unsafe { q.getParameterId() } == 0 && n > 0 {
                        let (mut off, mut v) = (0, 0.0);
                        if unsafe { q.getPoint(n - 1, &mut off, &mut v) } == kResultOk {
                            self.gain.set(v);
                        }
                    }
                }
            }
        }
        if d.numOutputs < 1 || d.numSamples <= 0 {
            return kResultOk;
        }
        let ns = d.numSamples as usize;
        let outs = unsafe { slice::from_raw_parts(d.outputs, d.numOutputs as usize) };
        if outs[0].numChannels < 2 {
            return kResultOk;
        }
        let ch = unsafe { slice::from_raw_parts(outs[0].__field0.channelBuffers32, 2) };
        let (l, r) = unsafe { (slice::from_raw_parts_mut(ch[0], ns), slice::from_raw_parts_mut(ch[1], ns)) };
        let gain = self.gain.get() as f32;

        if !self.instrument {
            if d.numInputs < 1 {
                return kResultOk;
            }
            let ins = unsafe { slice::from_raw_parts(d.inputs, d.numInputs as usize) };
            let ich = unsafe { slice::from_raw_parts(ins[0].__field0.channelBuffers32, 2) };
            let (il, ir) = unsafe { (slice::from_raw_parts(ich[0], ns), slice::from_raw_parts(ich[1], ns)) };
            for i in 0..ns {
                l[i] = il[i] * gain;
                r[i] = ir[i] * gain;
            }
            return kResultOk;
        }

        // Eventi ordinati per sampleOffset (garantito dall'host).
        let mut events: Vec<Event> = Vec::new();
        if let Some(list) = unsafe { ComRef::from_raw(d.inputEvents) } {
            for i in 0..unsafe { list.getEventCount() } {
                let mut e: Event = unsafe { std::mem::zeroed() };
                if unsafe { list.getEvent(i, &mut e) } == kResultOk {
                    events.push(e);
                }
            }
        }
        let sr = self.sample_rate.get();
        let mut voices = self.voices.borrow_mut();
        let mut ev = events.iter().peekable();
        for i in 0..ns {
            while let Some(e) = ev.peek() {
                if e.sampleOffset as usize > i {
                    break;
                }
                match e.r#type as u32 {
                    t if t == Event_::EventTypes_::kNoteOnEvent as u32 => voices.push((unsafe { e.__field0.noteOn.pitch }, 0.0)),
                    t if t == Event_::EventTypes_::kNoteOffEvent as u32 => {
                        let p = unsafe { e.__field0.noteOff.pitch };
                        voices.retain(|v| v.0 != p);
                    }
                    _ => {}
                }
                ev.next();
            }
            let mut s = 0.0f64;
            for v in voices.iter_mut() {
                let f = 440.0 * 2f64.powf((v.0 as f64 - 69.0) / 12.0);
                s += (v.1 * std::f64::consts::TAU).sin();
                v.1 = (v.1 + f / sr).fract();
            }
            let y = (s * 0.25) as f32 * gain;
            l[i] = y;
            r[i] = y;
        }
        kResultOk
    }
    unsafe fn getTailSamples(&self) -> u32 {
        0
    }
}

impl IConnectionPointTrait for Processor {
    unsafe fn connect(&self, _other: *mut IConnectionPoint) -> tresult {
        kResultOk
    }
    unsafe fn disconnect(&self, _other: *mut IConnectionPoint) -> tresult {
        kResultOk
    }
    unsafe fn notify(&self, message: *mut IMessage) -> tresult {
        let Some(m) = (unsafe { ComRef::from_raw(message) }) else { return kInvalidArgument };
        let id = unsafe { CStr::from_ptr(m.getMessageID()) };
        if id.to_bytes() == b"hello" {
            if let Some(attrs) = unsafe { ComRef::from_raw(m.getAttributes()) } {
                let mut v = 0i64;
                if unsafe { attrs.getInt(c"value".as_ptr(), &mut v) } == kResultOk && v == 42 {
                    self.msg_received.set(true);
                }
            }
        }
        kResultOk
    }
}

// ---------------------------------------------------------------- controller

struct Controller {
    gain: Cell<f64>,
    host: RefCell<Option<ComPtr<IHostApplication>>>,
}

impl Class for Controller {
    type Interfaces = (IEditController, IMidiMapping, IConnectionPoint);
}

impl IPluginBaseTrait for Controller {
    unsafe fn initialize(&self, context: *mut FUnknown) -> tresult {
        if let Some(c) = unsafe { ComRef::from_raw(context) } {
            *self.host.borrow_mut() = c.cast::<IHostApplication>();
        }
        kResultOk
    }
    unsafe fn terminate(&self) -> tresult {
        self.host.borrow_mut().take();
        kResultOk
    }
}

impl IConnectionPointTrait for Controller {
    unsafe fn connect(&self, other: *mut IConnectionPoint) -> tresult {
        // Allocazione del messaggio tramite l'host (come fanno molti plug-in reali).
        let host = self.host.borrow();
        let (Some(host), Some(other)) = (host.as_ref(), unsafe { ComRef::from_raw(other) }) else { return kResultFalse };
        let mut cid = IMessage_iid();
        let mut iid = IMessage_iid();
        let mut obj: *mut c_void = ptr::null_mut();
        if unsafe { host.createInstance(&mut cid, &mut iid, &mut obj) } != kResultOk || obj.is_null() {
            return kResultOk;
        }
        let Some(msg) = (unsafe { ComPtr::from_raw(obj as *mut IMessage) }) else { return kResultOk };
        unsafe {
            msg.setMessageID(c"hello".as_ptr());
            if let Some(a) = ComRef::from_raw(msg.getAttributes()) {
                a.setInt(c"value".as_ptr(), 42);
            }
            other.notify(msg.as_ptr());
        }
        kResultOk
    }
    unsafe fn disconnect(&self, _other: *mut IConnectionPoint) -> tresult {
        kResultOk
    }
    unsafe fn notify(&self, _message: *mut IMessage) -> tresult {
        kResultOk
    }
}

fn IMessage_iid() -> TUID {
    let g = <IMessage as vst3::Interface>::IID;
    let mut t: TUID = [0; 16];
    for (d, s) in t.iter_mut().zip(g.iter()) {
        *d = *s as c_char;
    }
    t
}

impl IMidiMappingTrait for Controller {
    unsafe fn getMidiControllerAssignment(&self, bus: i32, _channel: i16, cc: CtrlNumber, id: *mut ParamID) -> tresult {
        if bus == 0 && cc == 7 {
            unsafe { *id = 0 };
            kResultTrue
        } else {
            kResultFalse
        }
    }
}

impl IEditControllerTrait for Controller {
    unsafe fn setComponentState(&self, state: *mut IBStream) -> tresult {
        if let Some(b) = unsafe { stream_read(state, 9) } {
            self.gain.set(f64::from_le_bytes(b[..8].try_into().unwrap()));
        }
        kResultOk
    }
    unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }
    unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }
    unsafe fn getParameterCount(&self) -> i32 {
        1
    }
    unsafe fn getParameterInfo(&self, index: i32, info: *mut ParameterInfo) -> tresult {
        if index != 0 {
            return kInvalidArgument;
        }
        let info = unsafe { &mut *info };
        info.id = 0;
        copy_wstring("Volume", &mut info.title);
        copy_wstring("Vol", &mut info.shortTitle);
        copy_wstring("", &mut info.units);
        info.stepCount = 0;
        info.defaultNormalizedValue = 0.5;
        info.unitId = 0;
        info.flags = ParameterInfo_::ParameterFlags_::kCanAutomate as i32;
        kResultOk
    }
    unsafe fn getParamStringByValue(&self, _id: u32, v: f64, s: *mut String128) -> tresult {
        copy_wstring(&format!("{v:.2}"), unsafe { &mut *s });
        kResultOk
    }
    unsafe fn getParamValueByString(&self, _id: u32, _s: *mut TChar, _v: *mut f64) -> tresult {
        kNotImplemented
    }
    unsafe fn normalizedParamToPlain(&self, _id: u32, v: f64) -> f64 {
        v
    }
    unsafe fn plainParamToNormalized(&self, _id: u32, v: f64) -> f64 {
        v
    }
    unsafe fn getParamNormalized(&self, id: u32) -> f64 {
        if id == 0 { self.gain.get() } else { 0.0 }
    }
    unsafe fn setParamNormalized(&self, id: u32, v: f64) -> tresult {
        if id == 0 {
            self.gain.set(v);
        }
        kResultOk
    }
    unsafe fn setComponentHandler(&self, _h: *mut IComponentHandler) -> tresult {
        kResultOk
    }
    unsafe fn createView(&self, name: *const c_char) -> *mut IPlugView {
        if name.is_null() || unsafe { CStr::from_ptr(name) }.to_bytes() != b"editor" {
            return ptr::null_mut();
        }
        #[cfg(windows)]
        {
            ComWrapper::new(view::View { child: Cell::new(0) }).to_com_ptr::<IPlugView>().unwrap().into_raw()
        }
        #[cfg(not(windows))]
        {
            ptr::null_mut()
        }
    }
}

#[cfg(windows)]
mod view {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub struct View {
        pub child: Cell<isize>,
    }

    impl Class for View {
        type Interfaces = (IPlugView,);
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    impl IPlugViewTrait for View {
        unsafe fn isPlatformTypeSupported(&self, t: FIDString) -> tresult {
            if unsafe { CStr::from_ptr(t) }.to_bytes() == b"HWND" { kResultTrue } else { kResultFalse }
        }
        unsafe fn attached(&self, parent: *mut c_void, _t: FIDString) -> tresult {
            let class = wide("STATIC");
            let text = wide("Sonora Test Synth - interfaccia del plug-in");
            let h = unsafe { CreateWindowExW(0, class.as_ptr(), text.as_ptr(), WS_CHILD | WS_VISIBLE, 0, 0, 420, 220, parent as _, ptr::null_mut(), ptr::null_mut(), ptr::null()) };
            self.child.set(h as isize);
            if h.is_null() { kResultFalse } else { kResultOk }
        }
        unsafe fn removed(&self) -> tresult {
            let h = self.child.replace(0);
            if h != 0 {
                unsafe { DestroyWindow(h as _) };
            }
            kResultOk
        }
        unsafe fn onWheel(&self, _d: f32) -> tresult {
            kResultFalse
        }
        unsafe fn onKeyDown(&self, _k: char16, _c: i16, _m: i16) -> tresult {
            kResultFalse
        }
        unsafe fn onKeyUp(&self, _k: char16, _c: i16, _m: i16) -> tresult {
            kResultFalse
        }
        unsafe fn getSize(&self, size: *mut ViewRect) -> tresult {
            unsafe { *size = ViewRect { left: 0, top: 0, right: 420, bottom: 220 } };
            kResultOk
        }
        unsafe fn onSize(&self, _s: *mut ViewRect) -> tresult {
            kResultOk
        }
        unsafe fn onFocus(&self, _s: TBool) -> tresult {
            kResultOk
        }
        unsafe fn setFrame(&self, _f: *mut IPlugFrame) -> tresult {
            kResultOk
        }
        unsafe fn canResize(&self) -> tresult {
            kResultFalse
        }
        unsafe fn checkSizeConstraint(&self, _r: *mut ViewRect) -> tresult {
            kResultOk
        }
    }
}

// ---------------------------------------------------------------- factory

struct Factory;

impl Class for Factory {
    type Interfaces = (IPluginFactory2,);
}

const CLASSES: [(TUID, &str, &str, &str); 3] =
    [(SYNTH_CID, "Audio Module Class", "Sonora Test Synth", "Instrument|Synth"), (GAIN_CID, "Audio Module Class", "Sonora Test Gain", "Fx"), (CTRL_CID, "Component Controller Class", "Sonora Test Controller", "")];

impl IPluginFactoryTrait for Factory {
    unsafe fn getFactoryInfo(&self, info: *mut PFactoryInfo) -> tresult {
        let info = unsafe { &mut *info };
        copy_cstring("Sonora Test", &mut info.vendor);
        copy_cstring("", &mut info.url);
        copy_cstring("", &mut info.email);
        info.flags = PFactoryInfo_::FactoryFlags_::kUnicode as int32;
        kResultOk
    }
    unsafe fn countClasses(&self) -> i32 {
        CLASSES.len() as i32
    }
    unsafe fn getClassInfo(&self, index: i32, info: *mut PClassInfo) -> tresult {
        let Some(c) = CLASSES.get(index as usize) else { return kInvalidArgument };
        let info = unsafe { &mut *info };
        info.cid = c.0;
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances as int32;
        copy_cstring(c.1, &mut info.category);
        copy_cstring(c.2, &mut info.name);
        kResultOk
    }
    unsafe fn createInstance(&self, cid: FIDString, iid: FIDString, obj: *mut *mut c_void) -> tresult {
        let cid = unsafe { *(cid as *const TUID) };
        let instance = if cid == SYNTH_CID {
            ComWrapper::new(Processor::new(true)).to_com_ptr::<FUnknown>()
        } else if cid == GAIN_CID {
            ComWrapper::new(Processor::new(false)).to_com_ptr::<FUnknown>()
        } else if cid == CTRL_CID {
            ComWrapper::new(Controller { gain: Cell::new(0.5), host: RefCell::new(None) }).to_com_ptr::<FUnknown>()
        } else {
            None
        };
        match instance {
            Some(i) => {
                let p = i.as_ptr();
                unsafe { ((*(*p).vtbl).queryInterface)(p, iid as *mut TUID, obj) }
            }
            None => kInvalidArgument,
        }
    }
}

impl IPluginFactory2Trait for Factory {
    unsafe fn getClassInfo2(&self, index: i32, info: *mut PClassInfo2) -> tresult {
        let Some(c) = CLASSES.get(index as usize) else { return kInvalidArgument };
        let info = unsafe { &mut *info };
        info.cid = c.0;
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances as int32;
        copy_cstring(c.1, &mut info.category);
        copy_cstring(c.2, &mut info.name);
        info.classFlags = 0;
        copy_cstring(c.3, &mut info.subCategories);
        copy_cstring("Sonora Test", &mut info.vendor);
        copy_cstring("1.0.0", &mut info.version);
        copy_cstring("VST 3.7", &mut info.sdkVersion);
        kResultOk
    }
}

#[cfg(windows)]
#[unsafe(no_mangle)]
extern "system" fn InitDll() -> bool {
    true
}

#[cfg(windows)]
#[unsafe(no_mangle)]
extern "system" fn ExitDll() -> bool {
    true
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
extern "system" fn ModuleEntry(_h: *mut c_void) -> bool {
    true
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
extern "system" fn ModuleExit() -> bool {
    true
}

#[unsafe(no_mangle)]
extern "system" fn GetPluginFactory() -> *mut IPluginFactory {
    ComWrapper::new(Factory).to_com_ptr::<IPluginFactory>().unwrap().into_raw()
}

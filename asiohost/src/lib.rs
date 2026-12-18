//! Host ASIO minimale per Windows, scritto da zero sull'interfaccia COM `IASIO`
//! pubblicata dai driver (registrati in `HKLM\SOFTWARE\ASIO`). Non usa l'SDK.
//!
//! Un solo driver alla volta (le callback ASIO non hanno un puntatore utente).

/// Driver ASIO installato.
#[derive(Clone, Debug)]
pub struct DriverInfo {
    pub name: String,
    pub clsid: String,
}

/// Elaborazione audio: ingressi e uscite non interleaved, in float.
pub trait AsioCallback: Send {
    fn process(&mut self, inputs: &[Vec<f32>], outputs: &mut [Vec<f32>]);
}

/// Informazioni sul flusso avviato.
#[derive(Clone, Debug)]
pub struct StreamInfo {
    pub driver: String,
    pub sample_rate: f64,
    pub buffer_size: usize,
    pub inputs: usize,
    pub outputs: usize,
    pub input_latency: usize,
    pub output_latency: usize,
    pub input_names: Vec<String>,
    pub output_names: Vec<String>,
}

/// Il driver ha chiesto di essere riavviato (cambio di buffer o frequenza dal suo pannello).
pub fn reset_requested() -> bool {
    imp::RESET.swap(false, std::sync::atomic::Ordering::Relaxed)
}

#[cfg(windows)]
pub use imp::{AsioStream, list_drivers, start};

#[cfg(not(windows))]
pub fn list_drivers() -> Vec<DriverInfo> {
    Vec::new()
}

#[cfg(not(windows))]
pub struct AsioStream {
    pub info: StreamInfo,
}

#[cfg(not(windows))]
impl AsioStream {
    pub fn control_panel(&self) {}
}

#[cfg(not(windows))]
pub fn start(_name: &str, _buffer: Option<usize>, _rate: Option<f64>, _cb: Box<dyn AsioCallback>) -> Result<AsioStream, String> {
    Err("ASIO è disponibile solo su Windows".into())
}

#[cfg(not(windows))]
mod imp {
    pub static RESET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
}

#[cfg(windows)]
mod imp {
    use super::{AsioCallback, DriverInfo, StreamInfo};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
    use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CLSIDFromString, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
    use windows_sys::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW};
    use windows_sys::core::GUID;

    pub static RESET: AtomicBool = AtomicBool::new(false);

    type AsioBool = i32;
    type AsioError = i32;
    const ASE_OK: AsioError = 0;
    const ASE_SUCCESS: AsioError = 0x3f4847a0;

    #[repr(C)]
    struct BufferInfo {
        is_input: AsioBool,
        channel_num: i32,
        buffers: [*mut c_void; 2],
    }

    #[repr(C)]
    struct ChannelInfo {
        channel: i32,
        is_input: AsioBool,
        is_active: AsioBool,
        channel_group: i32,
        sample_type: i32,
        name: [u8; 32],
    }

    #[repr(C)]
    struct Callbacks {
        buffer_switch: unsafe extern "C" fn(i32, AsioBool),
        sample_rate_did_change: unsafe extern "C" fn(f64),
        asio_message: unsafe extern "C" fn(i32, i32, *mut c_void, *mut f64) -> i32,
        buffer_switch_time_info: unsafe extern "C" fn(*mut c_void, i32, AsioBool) -> *mut c_void,
    }

    /// Tabella dei metodi di IASIO (dopo IUnknown), nell'ordine dell'interfaccia.
    #[repr(C)]
    struct Vtbl {
        query_interface: unsafe extern "system" fn(*mut Driver, *const GUID, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut Driver) -> u32,
        release: unsafe extern "system" fn(*mut Driver) -> u32,
        init: unsafe extern "system" fn(*mut Driver, *mut c_void) -> AsioBool,
        get_driver_name: unsafe extern "system" fn(*mut Driver, *mut u8),
        get_driver_version: unsafe extern "system" fn(*mut Driver) -> i32,
        get_error_message: unsafe extern "system" fn(*mut Driver, *mut u8),
        start: unsafe extern "system" fn(*mut Driver) -> AsioError,
        stop: unsafe extern "system" fn(*mut Driver) -> AsioError,
        get_channels: unsafe extern "system" fn(*mut Driver, *mut i32, *mut i32) -> AsioError,
        get_latencies: unsafe extern "system" fn(*mut Driver, *mut i32, *mut i32) -> AsioError,
        get_buffer_size: unsafe extern "system" fn(*mut Driver, *mut i32, *mut i32, *mut i32, *mut i32) -> AsioError,
        can_sample_rate: unsafe extern "system" fn(*mut Driver, f64) -> AsioError,
        get_sample_rate: unsafe extern "system" fn(*mut Driver, *mut f64) -> AsioError,
        set_sample_rate: unsafe extern "system" fn(*mut Driver, f64) -> AsioError,
        get_clock_sources: unsafe extern "system" fn(*mut Driver, *mut c_void, *mut i32) -> AsioError,
        set_clock_source: unsafe extern "system" fn(*mut Driver, i32) -> AsioError,
        get_sample_position: unsafe extern "system" fn(*mut Driver, *mut c_void, *mut c_void) -> AsioError,
        get_channel_info: unsafe extern "system" fn(*mut Driver, *mut ChannelInfo) -> AsioError,
        create_buffers: unsafe extern "system" fn(*mut Driver, *mut BufferInfo, i32, i32, *mut Callbacks) -> AsioError,
        dispose_buffers: unsafe extern "system" fn(*mut Driver) -> AsioError,
        control_panel: unsafe extern "system" fn(*mut Driver) -> AsioError,
        future: unsafe extern "system" fn(*mut Driver, i32, *mut c_void) -> AsioError,
        output_ready: unsafe extern "system" fn(*mut Driver) -> AsioError,
    }

    #[repr(C)]
    struct Driver {
        vtbl: *const Vtbl,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn cstr(b: &[u8]) -> String {
        let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        String::from_utf8_lossy(&b[..n]).into_owned()
    }

    /// Driver ASIO registrati nel sistema.
    pub fn list_drivers() -> Vec<DriverInfo> {
        let mut out = Vec::new();
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            let path = wide("SOFTWARE\\ASIO");
            if RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ, &mut key) != 0 {
                return out;
            }
            let mut i = 0;
            loop {
                let mut name = [0u16; 256];
                let mut len = name.len() as u32;
                if RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut len, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                    break;
                }
                i += 1;
                let sub = &name[..len as usize];
                let mut subz: Vec<u16> = sub.to_vec();
                subz.push(0);
                let value = wide("CLSID");
                let mut data = [0u16; 128];
                let mut size = (data.len() * 2) as u32;
                if RegGetValueW(key, subz.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), data.as_mut_ptr() as *mut c_void, &mut size) == 0 {
                    let n = data.iter().position(|c| *c == 0).unwrap_or(data.len());
                    out.push(DriverInfo { name: String::from_utf16_lossy(sub), clsid: String::from_utf16_lossy(&data[..n]) });
                }
            }
            RegCloseKey(key);
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    // ------------------------------------------------------------ stato della callback

    struct State {
        driver: *mut Driver,
        cb: Box<dyn AsioCallback>,
        infos: Vec<BufferInfo>,
        types: Vec<i32>,
        n_in: usize,
        size: usize,
        ins: Vec<Vec<f32>>,
        outs: Vec<Vec<f32>>,
        output_ready: bool,
    }

    unsafe impl Send for State {}

    static STATE: AtomicPtr<State> = AtomicPtr::new(std::ptr::null_mut());

    /// Converte un campione del tipo ASIO `t` in float.
    #[inline]
    unsafe fn read(t: i32, p: *const u8, i: usize) -> f32 {
        unsafe {
            match t {
                16 => *(p as *const i16).add(i) as f32 / 32768.0,
                17 => {
                    let b = p.add(i * 3);
                    let v = ((*b as i32) | ((*b.add(1) as i32) << 8) | ((*b.add(2) as i32) << 16)) << 8 >> 8;
                    v as f32 / 8388608.0
                }
                18 => *(p as *const i32).add(i) as f32 / 2147483648.0,
                19 => *(p as *const f32).add(i),
                20 => *(p as *const f64).add(i) as f32,
                24 => *(p as *const i32).add(i) as f32 / 32768.0,
                25 => *(p as *const i32).add(i) as f32 / 131072.0,
                26 => *(p as *const i32).add(i) as f32 / 524288.0,
                27 => *(p as *const i32).add(i) as f32 / 8388608.0,
                _ => 0.0,
            }
        }
    }

    #[inline]
    unsafe fn write(t: i32, p: *mut u8, i: usize, v: f32) {
        let v = v.clamp(-1.0, 1.0);
        unsafe {
            match t {
                16 => *(p as *mut i16).add(i) = (v * 32767.0) as i16,
                17 => {
                    let x = (v * 8388607.0) as i32;
                    let b = p.add(i * 3);
                    *b = x as u8;
                    *b.add(1) = (x >> 8) as u8;
                    *b.add(2) = (x >> 16) as u8;
                }
                18 => *(p as *mut i32).add(i) = (v as f64 * 2147483647.0) as i32,
                19 => *(p as *mut f32).add(i) = v,
                20 => *(p as *mut f64).add(i) = v as f64,
                24 => *(p as *mut i32).add(i) = (v * 32767.0) as i32,
                25 => *(p as *mut i32).add(i) = (v * 131071.0) as i32,
                26 => *(p as *mut i32).add(i) = (v * 524287.0) as i32,
                27 => *(p as *mut i32).add(i) = (v * 8388607.0) as i32,
                _ => {}
            }
        }
    }

    unsafe extern "C" fn buffer_switch(index: i32, _direct: AsioBool) {
        let p = STATE.load(Ordering::Acquire);
        if p.is_null() {
            return;
        }
        let s = unsafe { &mut *p };
        let idx = (index & 1) as usize;
        for (k, info) in s.infos.iter().enumerate() {
            let buf = info.buffers[idx] as *const u8;
            if buf.is_null() {
                continue;
            }
            let t = s.types[k];
            if k < s.n_in {
                for i in 0..s.size {
                    s.ins[k][i] = unsafe { read(t, buf, i) };
                }
            }
        }
        for o in &mut s.outs {
            o.iter_mut().for_each(|v| *v = 0.0);
        }
        s.cb.process(&s.ins, &mut s.outs);
        for (k, info) in s.infos.iter().enumerate().skip(s.n_in) {
            let buf = info.buffers[idx] as *mut u8;
            if buf.is_null() {
                continue;
            }
            let t = s.types[k];
            let o = &s.outs[k - s.n_in];
            for (i, v) in o.iter().enumerate().take(s.size) {
                unsafe { write(t, buf, i, *v) };
            }
        }
        if s.output_ready {
            unsafe { ((*(*s.driver).vtbl).output_ready)(s.driver) };
        }
    }

    unsafe extern "C" fn buffer_switch_time_info(params: *mut c_void, index: i32, direct: AsioBool) -> *mut c_void {
        unsafe { buffer_switch(index, direct) };
        params
    }

    unsafe extern "C" fn sample_rate_did_change(_rate: f64) {
        RESET.store(true, Ordering::Relaxed);
    }

    unsafe extern "C" fn asio_message(selector: i32, value: i32, _message: *mut c_void, _opt: *mut f64) -> i32 {
        match selector {
            // kAsioSelectorSupported
            1 => matches!(value, 1 | 2 | 3 | 4 | 5 | 6) as i32,
            // kAsioEngineVersion
            2 => 2,
            // kAsioResetRequest, kAsioBufferSizeChange, kAsioResyncRequest
            3 | 4 | 5 => {
                RESET.store(true, Ordering::Relaxed);
                1
            }
            // kAsioLatenciesChanged
            6 => 1,
            // kAsioSupportsTimeInfo / TimeCode: no (si usa bufferSwitch)
            _ => 0,
        }
    }

    static mut CALLBACKS: Callbacks = Callbacks { buffer_switch, sample_rate_did_change, asio_message, buffer_switch_time_info };

    /// Flusso ASIO attivo: si ferma e libera il driver quando viene distrutto.
    pub struct AsioStream {
        pub info: StreamInfo,
        driver: *mut Driver,
        state: *mut State,
    }

    unsafe impl Send for AsioStream {}

    impl AsioStream {
        /// Apre il pannello di controllo del driver.
        pub fn control_panel(&self) {
            unsafe { ((*(*self.driver).vtbl).control_panel)(self.driver) };
        }
    }

    impl Drop for AsioStream {
        fn drop(&mut self) {
            unsafe {
                let v = &*(*self.driver).vtbl;
                (v.stop)(self.driver);
                STATE.store(std::ptr::null_mut(), Ordering::Release);
                (v.dispose_buffers)(self.driver);
                (v.release)(self.driver);
                drop(Box::from_raw(self.state));
            }
        }
    }

    unsafe fn error_message(d: *mut Driver) -> String {
        let mut b = [0u8; 128];
        unsafe { ((*(*d).vtbl).get_error_message)(d, b.as_mut_ptr()) };
        cstr(&b)
    }

    /// Carica il driver `name` e avvia lo streaming.
    pub fn start(name: &str, buffer: Option<usize>, rate: Option<f64>, cb: Box<dyn AsioCallback>) -> Result<AsioStream, String> {
        if !STATE.load(Ordering::Acquire).is_null() {
            return Err("un altro driver ASIO è già attivo".into());
        }
        let info = list_drivers().into_iter().find(|d| d.name == name).ok_or_else(|| format!("driver ASIO «{name}» non trovato"))?;
        unsafe {
            let _ = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
            let mut clsid: GUID = std::mem::zeroed();
            let w = wide(&info.clsid);
            if CLSIDFromString(w.as_ptr(), &mut clsid) < 0 {
                return Err(format!("CLSID non valido: {}", info.clsid));
            }
            let mut obj: *mut c_void = std::ptr::null_mut();
            // I driver ASIO usano il proprio CLSID anche come IID dell'interfaccia.
            let hr = CoCreateInstance(&clsid, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &clsid, &mut obj);
            if hr < 0 || obj.is_null() {
                return Err(format!("impossibile caricare il driver (0x{:08x})", hr as u32));
            }
            let d = obj as *mut Driver;
            let v = &*(*d).vtbl;
            let release = |msg: String| -> Result<AsioStream, String> {
                (v.release)(d);
                Err(msg)
            };
            if (v.init)(d, std::ptr::null_mut()) == 0 {
                let m = error_message(d);
                return release(if m.is_empty() { "il driver non si è inizializzato (dispositivo scollegato o in uso?)".into() } else { m });
            }
            let (mut n_in, mut n_out) = (0i32, 0i32);
            if (v.get_channels)(d, &mut n_in, &mut n_out) != ASE_OK || n_out < 1 {
                return release("il driver non ha uscite".into());
            }
            if let Some(r) = rate {
                if (v.can_sample_rate)(d, r) == ASE_OK {
                    (v.set_sample_rate)(d, r);
                }
            }
            let mut sr = 0f64;
            (v.get_sample_rate)(d, &mut sr);
            if sr <= 0.0 {
                sr = 44100.0;
                (v.set_sample_rate)(d, sr);
            }
            let (mut min, mut max, mut pref, mut gran) = (0i32, 0i32, 0i32, 0i32);
            (v.get_buffer_size)(d, &mut min, &mut max, &mut pref, &mut gran);
            let mut size = buffer.map(|b| b as i32).unwrap_or(pref).clamp(min.max(16), max.max(min.max(16)));
            if gran > 0 && min > 0 {
                size = min + ((size - min) / gran) * gran;
            } else if gran == -1 {
                // Solo potenze di due.
                let mut p = min.max(16);
                while p * 2 <= size {
                    p *= 2;
                }
                size = p;
            }
            if size <= 0 {
                size = pref.max(256);
            }
            let n_in = n_in.max(0) as usize;
            let n_out = n_out as usize;
            let mut infos: Vec<BufferInfo> = (0..n_in).map(|c| BufferInfo { is_input: 1, channel_num: c as i32, buffers: [std::ptr::null_mut(); 2] }).collect();
            infos.extend((0..n_out).map(|c| BufferInfo { is_input: 0, channel_num: c as i32, buffers: [std::ptr::null_mut(); 2] }));
            let cbp = &raw mut CALLBACKS;
            if (v.create_buffers)(d, infos.as_mut_ptr(), infos.len() as i32, size, cbp) != ASE_OK {
                let m = error_message(d);
                return release(format!("creazione dei buffer non riuscita {m}"));
            }
            let mut types = Vec::with_capacity(infos.len());
            let mut in_names = Vec::new();
            let mut out_names = Vec::new();
            for b in &infos {
                let mut ci = ChannelInfo { channel: b.channel_num, is_input: b.is_input, is_active: 0, channel_group: 0, sample_type: 19, name: [0; 32] };
                (v.get_channel_info)(d, &mut ci);
                types.push(ci.sample_type);
                if b.is_input != 0 { in_names.push(cstr(&ci.name)) } else { out_names.push(cstr(&ci.name)) }
            }
            let (mut lin, mut lout) = (0i32, 0i32);
            (v.get_latencies)(d, &mut lin, &mut lout);
            let output_ready = (v.output_ready)(d) == ASE_OK;
            let state = Box::into_raw(Box::new(State { driver: d, cb, infos, types, n_in, size: size as usize, ins: vec![vec![0.0; size as usize]; n_in], outs: vec![vec![0.0; size as usize]; n_out], output_ready }));
            // I puntatori ai buffer sono stati scritti dal driver nel vettore spostato nello stato:
            // il vettore è lo stesso (spostare un Vec non sposta i dati).
            STATE.store(state, Ordering::Release);
            let rc = (v.start)(d);
            if rc != ASE_OK && rc != ASE_SUCCESS {
                STATE.store(std::ptr::null_mut(), Ordering::Release);
                (v.dispose_buffers)(d);
                drop(Box::from_raw(state));
                let m = error_message(d);
                return release(format!("avvio non riuscito {m}"));
            }
            let mut dn = [0u8; 64];
            (v.get_driver_name)(d, dn.as_mut_ptr());
            let shown = cstr(&dn);
            Ok(AsioStream {
                info: StreamInfo {
                    driver: if shown.is_empty() { name.to_string() } else { shown },
                    sample_rate: sr,
                    buffer_size: size as usize,
                    inputs: n_in,
                    outputs: n_out,
                    input_latency: lin.max(0) as usize,
                    output_latency: lout.max(0) as usize,
                    input_names: in_names,
                    output_names: out_names,
                },
                driver: d,
                state,
            })
        }
    }
}

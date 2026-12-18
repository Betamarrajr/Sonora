//! Driver ASIO finto per i test: 2 ingressi (seno 440 Hz e costante 0,25), 2 uscite float,
//! callback da un thread a tempo. Scrive le statistiche delle uscite nel file indicato da
//! FAKEASIO_LOG. Solo per Windows/Wine.
#![allow(clippy::missing_safety_doc)]

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::io::Write;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq)]
    pub struct Guid(u32, u16, u16, [u8; 8]);

    /// {5A1F0C1E-0B7E-4C2A-9B61-2D7F5E0A51F0}
    pub const CLSID: Guid = Guid(0x5A1F0C1E, 0x0B7E, 0x4C2A, [0x9B, 0x61, 0x2D, 0x7F, 0x5E, 0x0A, 0x51, 0xF0]);
    const IID_IUNKNOWN: Guid = Guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const IID_ICLASSFACTORY: Guid = Guid(1, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);

    const SR: f64 = 48000.0;

    #[repr(C)]
    struct BufferInfo {
        is_input: i32,
        channel_num: i32,
        buffers: [*mut c_void; 2],
    }

    #[repr(C)]
    struct ChannelInfo {
        channel: i32,
        is_input: i32,
        is_active: i32,
        channel_group: i32,
        sample_type: i32,
        name: [u8; 32],
    }

    #[repr(C)]
    struct Callbacks {
        buffer_switch: unsafe extern "C" fn(i32, i32),
        _rate: usize,
        _msg: usize,
        _time: usize,
    }

    #[repr(C)]
    struct Vtbl {
        qi: unsafe extern "system" fn(*mut Drv, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut Drv) -> u32,
        release: unsafe extern "system" fn(*mut Drv) -> u32,
        init: unsafe extern "system" fn(*mut Drv, *mut c_void) -> i32,
        name: unsafe extern "system" fn(*mut Drv, *mut u8),
        version: unsafe extern "system" fn(*mut Drv) -> i32,
        err: unsafe extern "system" fn(*mut Drv, *mut u8),
        start: unsafe extern "system" fn(*mut Drv) -> i32,
        stop: unsafe extern "system" fn(*mut Drv) -> i32,
        channels: unsafe extern "system" fn(*mut Drv, *mut i32, *mut i32) -> i32,
        latencies: unsafe extern "system" fn(*mut Drv, *mut i32, *mut i32) -> i32,
        buffer_size: unsafe extern "system" fn(*mut Drv, *mut i32, *mut i32, *mut i32, *mut i32) -> i32,
        can_rate: unsafe extern "system" fn(*mut Drv, f64) -> i32,
        get_rate: unsafe extern "system" fn(*mut Drv, *mut f64) -> i32,
        set_rate: unsafe extern "system" fn(*mut Drv, f64) -> i32,
        clocks: unsafe extern "system" fn(*mut Drv, *mut c_void, *mut i32) -> i32,
        set_clock: unsafe extern "system" fn(*mut Drv, i32) -> i32,
        pos: unsafe extern "system" fn(*mut Drv, *mut c_void, *mut c_void) -> i32,
        chinfo: unsafe extern "system" fn(*mut Drv, *mut ChannelInfo) -> i32,
        create: unsafe extern "system" fn(*mut Drv, *mut BufferInfo, i32, i32, *mut Callbacks) -> i32,
        dispose: unsafe extern "system" fn(*mut Drv) -> i32,
        panel: unsafe extern "system" fn(*mut Drv) -> i32,
        future: unsafe extern "system" fn(*mut Drv, i32, *mut c_void) -> i32,
        ready: unsafe extern "system" fn(*mut Drv) -> i32,
    }

    struct Bufs {
        size: usize,
        // [canale][metà] -> dati; canali 0-1 ingressi, 2-3 uscite.
        data: Vec<[Vec<f32>; 2]>,
        cb: usize,
    }

    #[repr(C)]
    pub struct Drv {
        vtbl: *const Vtbl,
        refs: AtomicU32,
        bufs: Option<Box<Bufs>>,
        run: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    struct SendPtr(*mut Bufs);
    unsafe impl Send for SendPtr {}

    unsafe extern "system" fn qi(d: *mut Drv, _riid: *const Guid, out: *mut *mut c_void) -> i32 {
        unsafe {
            *out = d as *mut c_void;
            add_ref(d);
        }
        0
    }
    unsafe extern "system" fn add_ref(d: *mut Drv) -> u32 {
        unsafe { (*d).refs.fetch_add(1, Ordering::Relaxed) + 1 }
    }
    unsafe extern "system" fn release(d: *mut Drv) -> u32 {
        unsafe {
            let n = (*d).refs.fetch_sub(1, Ordering::Relaxed) - 1;
            if n == 0 {
                stop(d);
                drop(Box::from_raw(d));
            }
            n
        }
    }
    unsafe extern "system" fn init(_d: *mut Drv, _h: *mut c_void) -> i32 {
        1
    }
    unsafe extern "system" fn name(_d: *mut Drv, s: *mut u8) {
        let n = b"Sonora Test ASIO\0";
        unsafe { std::ptr::copy_nonoverlapping(n.as_ptr(), s, n.len()) };
    }
    unsafe extern "system" fn version(_d: *mut Drv) -> i32 {
        1
    }
    unsafe extern "system" fn err(_d: *mut Drv, s: *mut u8) {
        unsafe { *s = 0 };
    }
    unsafe extern "system" fn start(d: *mut Drv) -> i32 {
        unsafe {
            let Some(b) = (*d).bufs.as_mut() else { return -997 };
            let p = SendPtr(&mut **b as *mut Bufs);
            let run = (*d).run.clone();
            run.store(true, Ordering::Relaxed);
            (*d).thread = Some(std::thread::spawn(move || {
                let p = p;
                let b = &mut *p.0;
                let cb: unsafe extern "C" fn(i32, i32) = std::mem::transmute(b.cb);
                let period = std::time::Duration::from_secs_f64(b.size as f64 / SR);
                let mut idx = 0usize;
                let mut frames = 0u64;
                let (mut sum, mut n, mut sum_r) = (0f64, 0u64, 0f64);
                let log = std::env::var("FAKEASIO_LOG").ok();
                let t0 = std::time::Instant::now();
                let mut last_log = 0u64;
                while run.load(Ordering::Relaxed) {
                    for i in 0..b.size {
                        let t = (frames + i as u64) as f64 / SR;
                        b.data[0][idx][i] = (t * 440.0 * std::f64::consts::TAU).sin() as f32 * 0.5;
                        b.data[1][idx][i] = 0.25;
                    }
                    cb(idx as i32, 1);
                    for i in 0..b.size {
                        let l = b.data[2][idx][i] as f64;
                        let r = b.data[3][idx][i] as f64;
                        sum += l * l;
                        sum_r += r * r;
                        n += 1;
                    }
                    frames += b.size as u64;
                    idx ^= 1;
                    if let Some(path) = &log {
                        if frames / 48000 != last_log {
                            last_log = frames / 48000;
                            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                                let _ = writeln!(f, "frames={frames} rms_l={:.4} rms_r={:.4}", (sum / n.max(1) as f64).sqrt(), (sum_r / n.max(1) as f64).sqrt());
                            }
                            sum = 0.0;
                            sum_r = 0.0;
                            n = 0;
                        }
                    }
                    let target = period * ((frames / b.size as u64) as u32);
                    let el = t0.elapsed();
                    if target > el {
                        std::thread::sleep(target - el);
                    }
                }
            }));
        }
        0
    }
    unsafe extern "system" fn stop(d: *mut Drv) -> i32 {
        unsafe {
            (*d).run.store(false, Ordering::Relaxed);
            if let Some(t) = (*d).thread.take() {
                let _ = t.join();
            }
        }
        0
    }
    unsafe extern "system" fn channels(_d: *mut Drv, i: *mut i32, o: *mut i32) -> i32 {
        unsafe {
            *i = 2;
            *o = 2;
        }
        0
    }
    unsafe extern "system" fn latencies(_d: *mut Drv, i: *mut i32, o: *mut i32) -> i32 {
        unsafe {
            *i = 300;
            *o = 400;
        }
        0
    }
    unsafe extern "system" fn buffer_size(_d: *mut Drv, a: *mut i32, b: *mut i32, c: *mut i32, g: *mut i32) -> i32 {
        unsafe {
            *a = 64;
            *b = 2048;
            *c = 256;
            *g = -1;
        }
        0
    }
    unsafe extern "system" fn can_rate(_d: *mut Drv, r: f64) -> i32 {
        if r == SR { 0 } else { -995 }
    }
    unsafe extern "system" fn get_rate(_d: *mut Drv, r: *mut f64) -> i32 {
        unsafe { *r = SR };
        0
    }
    unsafe extern "system" fn set_rate(_d: *mut Drv, r: f64) -> i32 {
        if r == SR { 0 } else { -995 }
    }
    unsafe extern "system" fn clocks(_d: *mut Drv, _c: *mut c_void, n: *mut i32) -> i32 {
        unsafe { *n = 0 };
        0
    }
    unsafe extern "system" fn set_clock(_d: *mut Drv, _r: i32) -> i32 {
        0
    }
    unsafe extern "system" fn pos(_d: *mut Drv, _a: *mut c_void, _b: *mut c_void) -> i32 {
        -1000
    }
    unsafe extern "system" fn chinfo(_d: *mut Drv, ci: *mut ChannelInfo) -> i32 {
        unsafe {
            (*ci).sample_type = 19;
            (*ci).is_active = 1;
            let n = if (*ci).is_input != 0 { format!("In {}\0", (*ci).channel + 1) } else { format!("Out {}\0", (*ci).channel + 1) };
            std::ptr::copy_nonoverlapping(n.as_ptr(), (*ci).name.as_mut_ptr(), n.len());
        }
        0
    }
    unsafe extern "system" fn create(d: *mut Drv, infos: *mut BufferInfo, n: i32, size: i32, cbs: *mut Callbacks) -> i32 {
        unsafe {
            let size = size as usize;
            let mut b = Box::new(Bufs { size, data: (0..4).map(|_| [vec![0.0; size], vec![0.0; size]]).collect(), cb: (*cbs).buffer_switch as usize });
            for k in 0..n as usize {
                let info = &mut *infos.add(k);
                let ch = info.channel_num as usize + if info.is_input != 0 { 0 } else { 2 };
                info.buffers = [b.data[ch][0].as_mut_ptr() as *mut c_void, b.data[ch][1].as_mut_ptr() as *mut c_void];
            }
            (*d).bufs = Some(b);
        }
        0
    }
    unsafe extern "system" fn dispose(d: *mut Drv) -> i32 {
        unsafe {
            stop(d);
            (*d).bufs = None;
        }
        0
    }
    unsafe extern "system" fn panel(_d: *mut Drv) -> i32 {
        0
    }
    unsafe extern "system" fn future(_d: *mut Drv, _s: i32, _o: *mut c_void) -> i32 {
        -997
    }
    unsafe extern "system" fn ready(_d: *mut Drv) -> i32 {
        -998
    }

    static VTBL: Vtbl =
        Vtbl { qi, add_ref, release, init, name, version, err, start, stop, channels, latencies, buffer_size, can_rate, get_rate, set_rate, clocks, set_clock, pos, chinfo, create, dispose, panel, future, ready };

    // ------------------------------------------------------------ class factory

    #[repr(C)]
    struct FactoryVtbl {
        qi: unsafe extern "system" fn(*mut Factory, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut Factory) -> u32,
        release: unsafe extern "system" fn(*mut Factory) -> u32,
        create_instance: unsafe extern "system" fn(*mut Factory, *mut c_void, *const Guid, *mut *mut c_void) -> i32,
        lock_server: unsafe extern "system" fn(*mut Factory, i32) -> i32,
    }
    #[repr(C)]
    struct Factory {
        vtbl: *const FactoryVtbl,
    }
    unsafe impl Sync for Factory {}

    unsafe extern "system" fn f_qi(f: *mut Factory, riid: *const Guid, out: *mut *mut c_void) -> i32 {
        unsafe {
            if *riid == IID_IUNKNOWN || *riid == IID_ICLASSFACTORY {
                *out = f as *mut c_void;
                return 0;
            }
            *out = std::ptr::null_mut();
        }
        0x80004002u32 as i32
    }
    unsafe extern "system" fn f_add(_f: *mut Factory) -> u32 {
        2
    }
    unsafe extern "system" fn f_rel(_f: *mut Factory) -> u32 {
        1
    }
    unsafe extern "system" fn f_create(_f: *mut Factory, _outer: *mut c_void, _riid: *const Guid, out: *mut *mut c_void) -> i32 {
        let d = Box::new(Drv { vtbl: &VTBL, refs: AtomicU32::new(1), bufs: None, run: Arc::new(AtomicBool::new(false)), thread: None });
        unsafe { *out = Box::into_raw(d) as *mut c_void };
        0
    }
    unsafe extern "system" fn f_lock(_f: *mut Factory, _l: i32) -> i32 {
        0
    }
    static FVTBL: FactoryVtbl = FactoryVtbl { qi: f_qi, add_ref: f_add, release: f_rel, create_instance: f_create, lock_server: f_lock };
    static FACTORY: Factory = Factory { vtbl: &FVTBL };

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn DllGetClassObject(clsid: *const Guid, _riid: *const Guid, out: *mut *mut c_void) -> i32 {
        unsafe {
            if *clsid != CLSID {
                *out = std::ptr::null_mut();
                return 0x80040111u32 as i32; // CLASS_E_CLASSNOTAVAILABLE
            }
            *out = &FACTORY as *const Factory as *mut c_void;
        }
        0
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn DllCanUnloadNow() -> i32 {
        1
    }
}

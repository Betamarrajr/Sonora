//! Scaricamento su richiesta dei pesi dei modelli di separazione (Stem Splitter).
//!
//! Niente client HTTPS nel progetto: si usa il `curl` di sistema (incluso in Windows 10/11,
//! macOS e Linux) come processo figlio, così non si aggiungono dipendenze TLS. Il download
//! parte solo su richiesta, con la dimensione mostrata prima; si può annullare (si termina
//! il processo); al termine si verificano **dimensione e SHA-256** e l'archivio `.tar.gz` si
//! estrae (flate2, già nel progetto, + lettore tar minimo) in `%APPDATA%\Sonora\models\<id>`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Modello scaricabile: archivio pubblico con dimensione e impronta note.
#[derive(Clone, Copy, Debug)]
pub struct ModelInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub license: &'static str,
}

/// Modelli Spleeter (Deezer, codice e pesi MIT), release v1.4.0.
pub const MODELS: [ModelInfo; 3] = [
    ModelInfo {
        id: "spleeter-5stems",
        name: "Spleeter 5 stem (voce, piano, batteria, basso, altro)",
        url: "https://github.com/deezer/spleeter/releases/download/v1.4.0/5stems.tar.gz",
        size: 182_803_368,
        sha256: "25a1e87eb5f75cc72a4d2d5467a0a50ac75f05611f877c278793742513cc7218",
        license: "MIT (Deezer)",
    },
    ModelInfo {
        id: "spleeter-4stems",
        name: "Spleeter 4 stem (voce, batteria, basso, altro)",
        url: "https://github.com/deezer/spleeter/releases/download/v1.4.0/4stems.tar.gz",
        size: 146_308_147,
        sha256: "3adb4a50ad4eb18c7c4d65fcf4cf2367a07d48408a5eb7d03cd20067429dfaa8",
        license: "MIT (Deezer)",
    },
    ModelInfo {
        id: "spleeter-2stems",
        name: "Spleeter 2 stem (voce, accompagnamento)",
        url: "https://github.com/deezer/spleeter/releases/download/v1.4.0/2stems.tar.gz",
        size: 73_109_797,
        sha256: "f3a90b39dd2874269e8b05a48a86745df897b848c61f3958efc80a39152bd692",
        license: "MIT (Deezer)",
    },
];

/// Cartella dei modelli: `%APPDATA%\Sonora\models` (altrove `~/.config/Sonora/models`).
pub fn models_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config")))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Sonora").join("models")
}

/// Cartella di un modello già installato (se presente e completa).
pub fn installed(info: &ModelInfo) -> Option<PathBuf> {
    let d = models_dir().join(info.id);
    (d.join("model.index").is_file() && d.join("model.data-00000-of-00001").is_file()).then_some(d)
}

/// Stato di un download in corso, condiviso con l'interfaccia.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
    /// `Some(Ok(cartella))` al termine, `Some(Err(..))` in caso di errore o annullamento.
    pub result: Mutex<Option<Result<PathBuf, String>>>,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Ordering::Relaxed).max(1);
        (self.done.load(Ordering::Relaxed) as f64 / t as f64).clamp(0.0, 1.0) as f32
    }
}

/// Avvia lo scaricamento in un thread; l'interfaccia legge `Progress`.
pub fn start(info: ModelInfo) -> Arc<Progress> {
    let p = Arc::new(Progress::default());
    p.total.store(info.size, Ordering::Relaxed);
    let q = p.clone();
    std::thread::spawn(move || {
        let r = run(&info, &q);
        *q.result.lock().unwrap() = Some(r);
    });
    p
}

fn run(info: &ModelInfo, p: &Progress) -> Result<PathBuf, String> {
    let dir = models_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join(format!("{}.tar.gz.part", info.id));
    let _ = std::fs::remove_file(&part);
    let mut cmd = std::process::Command::new("curl");
    #[cfg(windows)]
    {
        // niente finestra di console per il processo figlio
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .args(["-L", "--fail", "-sS", "--retry", "2", "-o"])
        .arg(&part)
        .arg(info.url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl non disponibile: {e}"))?;
    loop {
        if p.cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&part);
            return Err("annullato".into());
        }
        let got = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        p.done.store(got, Ordering::Relaxed);
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            if !st.success() {
                let mut err = String::new();
                if let Some(mut e) = child.stderr.take() {
                    let _ = e.read_to_string(&mut err);
                }
                let _ = std::fs::remove_file(&part);
                return Err(format!("download non riuscito: {}", err.trim()));
            }
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&part);
    p.done.store(bytes.len() as u64, Ordering::Relaxed);
    verify(&bytes, info)?;
    let out = dir.join(info.id);
    extract_tar_gz(&bytes, &out)?;
    installed(info).ok_or_else(|| "archivio senza i file del modello".into())
}

/// Controllo d'integrità: dimensione esatta e SHA-256.
pub fn verify(bytes: &[u8], info: &ModelInfo) -> Result<(), String> {
    if bytes.len() as u64 != info.size {
        return Err(format!("dimensione errata: {} invece di {}", bytes.len(), info.size));
    }
    let h = sha256_hex(bytes);
    if h != info.sha256 {
        return Err(format!("SHA-256 errato: {h}"));
    }
    Ok(())
}

/// Estrae i file regolari di un `.tar.gz` in `out` (solo nomi semplici, niente percorsi).
pub fn extract_tar_gz(gz: &[u8], out: &Path) -> Result<(), String> {
    let mut tar = Vec::new();
    flate2::read::GzDecoder::new(gz).read_to_end(&mut tar).map_err(|e| format!("gzip: {e}"))?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut off = 0;
    while off + 512 <= tar.len() {
        let h = &tar[off..off + 512];
        if h.iter().all(|&b| b == 0) {
            break;
        }
        let name: String = String::from_utf8_lossy(&h[..100]).trim_end_matches('\0').to_string();
        let size_s = String::from_utf8_lossy(&h[124..136]).trim_matches(|c: char| c == '\0' || c == ' ').to_string();
        let size = u64::from_str_radix(&size_s, 8).map_err(|_| "tar: dimensione non valida")? as usize;
        let kind = h[156];
        let data = tar.get(off + 512..off + 512 + size).ok_or("tar troncato")?;
        // solo file regolari, con il nome finale (niente «..», niente cartelle, niente «._» di macOS)
        let base = name.rsplit('/').next().unwrap_or("").to_string();
        if (kind == b'0' || kind == 0) && !base.is_empty() && !base.starts_with("._") && base != ".." {
            std::fs::write(out.join(&base), data).map_err(|e| e.to_string())?;
        }
        off += 512 + size.div_ceil(512) * 512;
    }
    Ok(())
}

/// SHA-256 (FIPS 180-4) in esadecimale.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

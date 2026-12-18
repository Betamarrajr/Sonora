//! Motori di separazione e scaricamento dei modelli (Stem Splitter, Fase 26).

use ::engine::modeldl::{self, ModelInfo};
use ::engine::stems::{self, SeparationEngine, Stem, StemOptions};
use ::engine::*;
use std::io::Write;
use std::sync::atomic::Ordering;

#[test]
fn sha256_vettori_standard() {
    assert_eq!(modeldl::sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(modeldl::sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let long = vec![b'a'; 1_000_000];
    assert_eq!(modeldl::sha256_hex(&long), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
}

/// Archivio tar.gz minimo con i due file del modello (contenuto finto).
fn fake_archive() -> Vec<u8> {
    let mut tar = Vec::new();
    for (name, data) in [("./._checkpoint", &b"x"[..]), ("./model.index", &b"indice"[..]), ("./model.data-00000-of-00001", &b"dati del modello"[..])] {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        let size = format!("{:011o}\0", data.len());
        h[124..136].copy_from_slice(size.as_bytes());
        h[156] = b'0';
        tar.extend_from_slice(&h);
        tar.extend_from_slice(data);
        tar.resize(tar.len().div_ceil(512) * 512, 0);
    }
    tar.resize(tar.len() + 1024, 0);
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(&tar).unwrap();
    enc.finish().unwrap()
}

/// Download completo da un URL file:// (stesso percorso del download reale via curl):
/// avanzamento, verifica di dimensione e SHA-256, estrazione nella cartella dei modelli.
#[test]
fn download_verifica_ed_estrae() {
    let base = std::env::temp_dir().join(format!("sonora_models_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    // la cartella dei modelli segue %APPDATA%
    unsafe { std::env::set_var("APPDATA", &base) };
    let gz = fake_archive();
    let src = base.join("archivio.tar.gz");
    std::fs::write(&src, &gz).unwrap();
    let url: &'static str = Box::leak(format!("file://{}", src.display()).into_boxed_str());
    let sha: &'static str = Box::leak(modeldl::sha256_hex(&gz).into_boxed_str());
    let info = ModelInfo { id: "prova", name: "prova", url, size: gz.len() as u64, sha256: sha, license: "MIT" };
    if std::process::Command::new("curl").arg("--version").output().is_err() {
        return; // curl assente sulla macchina di prova
    }
    let p = modeldl::start(info);
    let r = loop {
        if let Some(r) = p.result.lock().unwrap().take() {
            break r;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let dir = r.expect("download");
    assert_eq!(dir, modeldl::models_dir().join("prova"));
    assert_eq!(std::fs::read(dir.join("model.index")).unwrap(), b"indice");
    assert!(!dir.join("._checkpoint").exists(), "i file «._» di macOS non vanno estratti");
    assert_eq!(p.done.load(Ordering::Relaxed), gz.len() as u64);
    assert!((p.fraction() - 1.0).abs() < 1e-6);
    // impronta sbagliata → errore, niente modello installato
    let bad = ModelInfo { id: "prova2", sha256: "00", ..info };
    let p2 = modeldl::start(bad);
    let r2 = loop {
        if let Some(r) = p2.result.lock().unwrap().take() {
            break r;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(r2.unwrap_err().contains("SHA-256"));
    assert!(modeldl::installed(&bad).is_none());
    // dimensione sbagliata
    assert!(modeldl::verify(&gz[1..], &info).unwrap_err().contains("dimensione"));
}

/// Il motore DSP è quello predefinito e rispetta l'interfaccia comune.
#[test]
fn motore_predefinito_dsp() {
    let e = stems::engine();
    assert_eq!(e.id(), "dsp");
    assert_eq!(e.native_stems().len(), 6);
    let sr = 22050;
    let x: Vec<f32> = (0..sr).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
    let data = AudioData { sample_rate: sr as u32, channels: vec![x.clone(), x] };
    let out = e.split(&data, &StemOptions::default());
    assert!(out[Stem::Other.index()].is_some());
}

/// Con l'archivio reale (`SONORA_MODEL_ARCHIVE` = 2stems/4stems/5stems.tar.gz) si verifica
/// l'impronta del catalogo, si estrae e il modello separa.
#[test]
#[ignore]
fn archivio_reale_verificato_e_caricato() {
    let Ok(path) = std::env::var("SONORA_MODEL_ARCHIVE") else { return };
    let gz = std::fs::read(&path).unwrap();
    let info = modeldl::MODELS.iter().find(|m| m.size == gz.len() as u64).expect("archivio del catalogo");
    modeldl::verify(&gz, info).unwrap();
    let out = std::env::temp_dir().join(format!("sonora_real_{}", info.id));
    modeldl::extract_tar_gz(&gz, &out).unwrap();
    let m = ::engine::spleeter::SpleeterModel::load(&out).unwrap();
    let sr = 44100u32;
    let x: Vec<f32> = (0..sr as usize * 2).map(|i| (i as f32 / sr as f32 * 55.0 * std::f32::consts::TAU).sin() * 0.3).collect();
    let parts = m.separate_with(&AudioData { sample_rate: sr, channels: vec![x.clone(), x] }, 64, 1024);
    let names = ::engine::spleeter::stem_names(m.stems());
    let rms = |v: &[f32]| (v.iter().map(|a| a * a).sum::<f32>() / v.len() as f32).sqrt();
    for (p, n) in parts.iter().zip(names) {
        eprintln!("{n}: {:.4}", rms(&p.channels[0]));
    }
    // un basso puro non è voce
    assert!(rms(&parts[0].channels[0]) < rms(&parts[parts.len() - 1].channels[0]) * 0.5 || names.len() > 2);
}

//! Crea un progetto di prova con una traccia audio (usato per i test dell'interfaccia).
use ::engine::*;
use std::sync::Arc;
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or(".".into()));
    std::fs::create_dir_all(&dir).unwrap();
    let sr = 44100u32;
    let n = sr as usize * 4;
    let l: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / sr as f32;
            (t * 220.0 * std::f32::consts::TAU).sin() * 0.6 * (1.0 - (t * 2.0).fract())
        })
        .collect();
    let r: Vec<f32> = l.iter().map(|v| v * 0.5).collect();
    let data = AudioData { sample_rate: sr, channels: vec![l, r] };
    let wav = dir.join("tono.wav");
    ::engine::audiofile::write_wav_f32(&wav, &data).unwrap();
    let mut p = Project::demo();
    let t = p.add_track(InstrumentKind::Audio);
    let fid = p.alloc_id();
    p.audio_files.push(AudioFileRef { id: fid, path: wav.to_string_lossy().into(), name: "tono".into(), sample_rate: sr, channels: 2, frames: n as u64 });
    let rid = p.alloc_id();
    let len = p.audio_len_ticks(PPQ * 4, n as u64, sr);
    let mut reg = Region::new(rid, "tono", PPQ * 4, len, vec![]);
    reg.audio = Some(AudioClip { file: fid, offset: 0, frames: n as u64, gain_db: 0.0, fade_in_ms: 200.0, fade_out_ms: 500.0, ..Default::default() });
    p.track_mut(t).unwrap().regions.push(reg);
    // Cartella take: due take dallo stesso file (seconda metà e prima metà).
    let t2 = p.add_track(InstrumentKind::Audio);
    let rid2 = p.alloc_id();
    let half = (n / 2) as u64;
    let len2 = p.audio_len_ticks(PPQ * 4, half, sr);
    let mut tf = Region::new(rid2, "Voce: Cartella take", PPQ * 4, len2, vec![]);
    let clip = |off: u64| AudioClip { file: fid, offset: off, frames: half, gain_db: 0.0, fade_in_ms: 0.0, fade_out_ms: 0.0, ..Default::default() };
    tf.takes = vec![
        Take::audio("Take 1", 0, len2, clip(0)),
        Take::audio("Take 2", 0, len2, clip(half)),
        Take::audio("Take 3", 0, len2, clip(half / 2)),
    ];
    tf.active_take = 2;
    tf.sync_folder();
    p.track_mut(t2).unwrap().regions.push(tf);
    std::fs::write(dir.join("audio_test.sonora"), p.to_json()).unwrap();
    // Verifica del rendering con l'audio.
    let out = ::engine::render::render_project_full(&p, 44100, 0.5, Vec::new(), vec![(fid, Arc::new(data))]);
    let peak = out.iter().fold(0f32, |a, v| a.max(v.abs()));
    println!("ok, picco {peak:.3}");
}

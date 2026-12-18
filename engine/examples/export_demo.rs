//! Esporta il progetto demo come WAV e .sonora: `cargo run -p engine --example export_demo -- <cartella>`
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let p = engine::Project::demo();
    std::fs::write(dir.join("Demo.sonora"), p.to_json()).unwrap();
    let frames = engine::render::export_wav(&p, &dir.join("Demo.wav"), 44100).unwrap();
    println!("{frames} frame");
}

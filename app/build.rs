// Icona dell'eseguibile su Windows: risorsa già compilata (app/assets/sonora_icon.o, da sonora.ico
// con windres), collegata solo per il target Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/sonora_icon.o");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins={dir}/assets/sonora_icon.o");
    }
}

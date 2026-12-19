#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod cycleruler;
mod aafexport;
mod llops;
mod logic13;
mod playsurface;
mod insp13;
mod browser13;
mod llbounce;
mod app;
mod faderlaw;
mod stmidi;
mod outtrack;
mod artedit;
mod envui;
mod ate;
mod audio;
mod audiopool;
mod audioprefs;
mod audiorec;
mod automation;
mod automenu;
mod bounce;
mod bounceops;
mod bounceproj;
mod browser;
mod dragmode;
mod icons;
mod inspector;
mod iolabels;
mod keys;
mod library;
mod liveloops;
mod llgrids;
mod llmenus;
mod midi;
mod midiio;
mod midixform;
mod msgbox;
mod mfenc;
mod movie;
mod moviedec;
mod movieaudio;
mod mixer;
mod mixmenus;
mod menubar;
mod menumodel;
mod editorparity;
mod scoremenus;
mod mixwin;
mod newtrack;
mod spgen;
mod spstyle;
mod spviews;
mod notation;
mod oswin;
mod piano;
mod pianoauto;
mod pianomenus;
mod plugins;
mod plugui;
mod pluginwin;
mod prefs;
mod prefswin;
mod prefsui;
mod pluginmgr;
mod csprefs;
mod ctlsurf;
mod chaneqwin;
mod sfxwin;
mod inputstrip;
mod projprefs;
mod kcatalog;
mod keywin;
mod projmgmt;
mod quickhelp;
mod recorder;
mod flashback;
mod flexview;
mod folderui;
mod filemenus;
mod freetempo;
mod recwin;
mod reginsp;
mod arrcmds;
mod arrmenus;
mod chordtrack;
mod controlbar;
mod copymidi;
mod modes;
mod keyboards;
mod looplib;
mod importers;
mod logicproj;
mod takes_ui;
mod tempoops;
mod loopbrowser;
mod sbp;
mod spatialui;
mod score;
mod scorecfg;
mod selectops;
mod shareexport;
mod settings;
mod sessionplayer;
mod stepeditor;
mod stepseq;
mod surpan;
mod syncio;
mod syncui;
mod slotmenu;
mod smart;
mod smarttempo;
mod snap;
mod splash;
mod stemwin;
mod theme;
mod timeline;
mod toolbar;
mod trackhdr;
mod trackmenu;
mod transport;
mod transportopts;
mod wave;
mod widgets;
mod windows;

fn main() -> eframe::Result {
    // Sottoprocesso di scansione dei plug-in: nessuna finestra.
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--scan-vst3" {
        plugins::run_scan_subprocess("VST3", &args[2]);
        return Ok(());
    }
    if args.len() >= 4 && args[1] == "--scan-plugin" {
        plugins::run_scan_subprocess(&args[2], &args[3]);
        return Ok(());
    }
    settings::init_language();
    // Registro dei crash: messaggio e backtrace in "crash.log" nella cartella delle impostazioni,
    // così un arresto improvviso si può diagnosticare.
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let dir = settings::dir();
        let _ = std::fs::create_dir_all(&dir);
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let text = format!("Sonora {} — crash (t={when})\n{info}\n\n{bt}\n\n", env!("CARGO_PKG_VERSION"));
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("crash.log")) {
            let _ = f.write_all(text.as_bytes());
        }
        prev(info);
    }));
    let open_path = args.get(1).filter(|a| !a.starts_with("--")).map(std::path::PathBuf::from);
    // Senza un progetto da aprire si parte con la sola finestra "Scegli un progetto".
    // Il titolo della finestra è il nome del programma; "Scegli un progetto" è al centro, in alto.
    let (title, size) = if open_path.is_none() { ("Sonora", [1042.0, 626.0]) } else { ("Sonora", [1400.0, 860.0]) };
    // Su Windows il disegno usa OpenGL: segue il ridimensionamento della finestra senza bande
    // nere. SONORA_RENDERER=wgpu torna al renderer wgpu.
    let renderer = match std::env::var("SONORA_RENDERER").as_deref() {
        Ok("wgpu") => eframe::Renderer::Wgpu,
        Ok("glow") => eframe::Renderer::Glow,
        _ if cfg!(windows) => eframe::Renderer::Glow,
        _ => eframe::Renderer::Wgpu,
    };
    // Finestra di avvio senza bordi (angoli arrotondati: fondo trasparente), poi la finestra
    // diventa quella di Sonora. SONORA_NO_SPLASH=1 la salta.
    let splash = std::env::var("SONORA_NO_SPLASH").is_err();
    let viewport = if splash {
        eframe::egui::ViewportBuilder::default().with_title(title).with_icon(splash::window_icon()).with_inner_size(splash::SIZE).with_decorations(false).with_transparent(true).with_resizable(true).with_min_inner_size([splash::SIZE[0], splash::SIZE[1]])
    } else {
        eframe::egui::ViewportBuilder::default().with_title(title).with_icon(splash::window_icon()).with_inner_size(size).with_min_inner_size([900.0, 560.0])
    };
    let options = eframe::NativeOptions { viewport, renderer, ..Default::default() };
    eframe::run_native(
        "Sonora",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            if splash {
                Ok(Box::new(splash::Launcher::new(open_path, size)))
            } else {
                Ok(Box::new(app::SonoraApp::new(open_path)))
            }
        }),
    )
}

//! Sessione 24 — Logic Pro 13.0, finestra principale: test di parità e progetti per le prove a schermo.
//! Fonti: audit 13 (`audit13/ax/finestre/*_2560x1396_IT.json`, `screenshot/*_2560x1396.png`).

#[cfg(test)]
mod tests {
    /// Progetto con traccia audio + strumento con una regione MIDI di una battuta (condizione
    /// `regione_MIDI_selezionata_2560x1396.png`): `SP_OUT=… cargo test -p sonora scrivi_progetto_midi13 -- --ignored`.
    #[test]
    #[ignore]
    fn scrivi_progetto_midi13() {
        let mut app = crate::menumodel::parity::base_app();
        app.project.loop_enabled = true;
        app.project.count_in_on = true;
        app.new_track_below(engine::InstrumentKind::Synth);
        let t = app.selected_track.unwrap();
        let tpb = app.project.ticks_per_bar();
        app.create_region(t, 0, tpb);
        let out = std::env::var("SP_OUT").unwrap();
        crate::projmgmt::write_project(std::path::Path::new(&out), &app.project).unwrap();
    }

    /// Progetto della sessione 27 (condizione `pianoroll_regione_vuota_focus_editor_2560x1396.png`):
    /// Audio 1, «Deluxe Classic» con una regione motivo di 4 battute, «Deluxe Classic» con una
    /// regione MIDI vuota di 1 battuta a 1 1 1 1, ciclo 1…5 acceso:
    /// `SP_OUT=… cargo test -p sonora scrivi_progetto_pianoroll13 -- --ignored`.
    #[test]
    #[ignore]
    fn scrivi_progetto_pianoroll13() {
        let mut app = crate::menumodel::parity::base_app();
        app.project.loop_enabled = true;
        let tpb = app.project.ticks_per_bar();
        app.project.loop_start = 0;
        app.project.loop_end = tpb * 4;
        app.new_track_below(engine::InstrumentKind::Synth);
        crate::stepeditor::create_pattern_region(&mut app);
        let t2 = app.selected_track.unwrap();
        if let Some(tr) = app.project.tracks.iter_mut().find(|t| t.id == t2) {
            tr.name = "Deluxe Classic".into();
            if let Some(r) = tr.regions.first_mut() {
                r.name = "Deluxe Classic".into();
                r.length = tpb * 4;
            }
        }
        app.new_track_below(engine::InstrumentKind::Synth);
        let t3 = app.selected_track.unwrap();
        if let Some(tr) = app.project.tracks.iter_mut().find(|t| t.id == t3) {
            tr.name = "Deluxe Classic".into();
        }
        app.create_region(t3, 0, tpb);
        if let Some(r) = app.project.tracks.iter_mut().find(|t| t.id == t3).and_then(|t| t.regions.first_mut()) {
            r.name = "Deluxe Classic".into();
        }
        let out = std::env::var("SP_OUT").unwrap();
        crate::projmgmt::write_project(std::path::Path::new(&out), &app.project).unwrap();
    }

    /// Progetto base delle prove a schermo (1 traccia Audio 1, come `base_finestra_principale_2560x1396.png`):
    /// `SP_OUT=percorso cargo test -p sonora scrivi_progetto_base13 -- --ignored`.
    #[test]
    #[ignore]
    fn scrivi_progetto_base13() {
        let mut app = crate::menumodel::parity::base_app();
        // Condizioni del progetto dell'audit 13: ciclo acceso sulle battute 1…5 e Precount acceso.
        app.project.loop_enabled = true;
        app.project.count_in_on = true;
        let out = std::env::var("SP_OUT").unwrap();
        crate::projmgmt::write_project(std::path::Path::new(&out), &app.project).unwrap();
    }
}

#[cfg(test)]
mod tests13 {
    use crate::menumodel::parity::base_app;

    /// Modifica ▸ Copia ciclo in scena Live Loops (manuale 13 p. 695): senza selezione e con il
    /// ciclo acceso copia la sezione fra i localizzatori in una scena nuova, tagliando le note.
    #[test]
    fn copia_ciclo_in_scena_live_loops() {
        let mut app = base_app();
        app.new_track_below(engine::InstrumentKind::Synth);
        let t = app.selected_track.unwrap();
        let tpb = app.project.ticks_per_bar();
        app.create_region(t, 0, tpb * 8);
        let rid = app.project.track(t).unwrap().regions[0].id;
        if let Some(r) = app.region_mut(rid) {
            r.notes.push(engine::Note::new(60, 0, 10, 100));
            r.notes.push(engine::Note::new(62, tpb * 2, 10, 100));
        }
        app.project.loop_enabled = true;
        app.project.loop_start = tpb * 2;
        app.project.loop_end = tpb * 4;
        app.clear_region_selection();
        let scenes = app.project.live_grid.scenes.len();
        crate::llops::copy_to_scene(&mut app);
        assert_eq!(app.project.live_grid.scenes.len(), scenes + 1);
        let cell = app.project.live_grid.scenes.last().unwrap().cells.get(&t).and_then(|c| c.content.clone()).unwrap();
        assert_eq!(cell.notes.len(), 1);
        assert_eq!(cell.notes[0].pitch, 62);
        assert_eq!(cell.notes[0].start, 0);
    }
}

#[cfg(test)]
mod tests_mixer13 {
    /// Fascia del nome nel mixer della 13: dal colore dell'icona (PNG base_mixer_2560x1396).
    #[test]
    fn fascia_del_nome_come_logic_13() {
        use eframe::egui::Color32;
        let near = |a: Color32, b: Color32| (a.r() as i32 - b.r() as i32).abs() <= 40 && (a.g() as i32 - b.g() as i32).abs() <= 40 && (a.b() as i32 - b.b() as i32).abs() <= 40;
        assert!(near(crate::mixer::name_bar_color(Color32::from_rgb(0x59, 0xa8, 0xff)), Color32::from_rgb(0x1b, 0x70, 0xb0)));
        assert!(near(crate::mixer::name_bar_color(Color32::from_rgb(0xff, 0x52, 0xda)), Color32::from_rgb(0xb2, 0x00, 0x8c)));
    }
}

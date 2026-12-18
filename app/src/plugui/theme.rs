//! Token di colore dei pannelli dei plug-in interni (disegnati da zero).
use eframe::egui::Color32;

/// Fondo beige-grigio del telaio.
pub const FRAME: Color32 = Color32::from_rgb(0xb7, 0xb4, 0xab);
/// Pannello chiaro delle sezioni.
pub const PANEL: Color32 = Color32::from_rgb(0xaa, 0xa7, 0x9e);
pub const PANEL_HI: Color32 = Color32::from_rgb(0xc4, 0xc1, 0xb8);
/// Fasce grigio-azzurre (intestazioni, schede).
pub const SLATE: Color32 = Color32::from_rgb(0x70, 0x85, 0x95);
pub const SLATE_DARK: Color32 = Color32::from_rgb(0x5a, 0x6e, 0x7e);
pub const SLATE_LINE: Color32 = Color32::from_rgb(0x8f, 0xa3, 0xb1);
pub const SLATE_TEXT: Color32 = Color32::from_rgb(0xb5, 0xc9, 0xd6);
/// Arancio di evidenza (stati accesi, testi delle sezioni).
pub const AMBER: Color32 = Color32::from_rgb(0xf6, 0xa5, 0x2a);
pub const AMBER_HI: Color32 = Color32::from_rgb(0xff, 0xc4, 0x5c);
pub const AMBER_DIM: Color32 = Color32::from_rgb(0x8a, 0x5c, 0x1e);
pub const AMBER_DARK: Color32 = Color32::from_rgb(0x4a, 0x33, 0x16);
/// Display scuro.
pub const DISPLAY: Color32 = Color32::from_rgb(0x1d, 0x1b, 0x1a);
pub const DISPLAY_EDGE: Color32 = Color32::from_rgb(0x0c, 0x0c, 0x0c);
pub const DISPLAY_FIELD: Color32 = Color32::from_rgb(0x33, 0x29, 0x1f);
/// Pulsanti chiari e cornici.
pub const KEY_WHITE: Color32 = Color32::from_rgb(0xf1, 0xf1, 0xee);
pub const KEY_SHADE: Color32 = Color32::from_rgb(0xc9, 0xc9, 0xc5);
pub const BEZEL: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);
pub const BTN_GRAY: Color32 = Color32::from_rgb(0xd6, 0xd6, 0xd2);
pub const ICON: Color32 = Color32::from_rgb(0x6a, 0x6a, 0x6a);
pub const ICON_ON: Color32 = Color32::from_rgb(0x4a, 0x2e, 0x08);
/// Testi su fondo chiaro e campi valore.
pub const INK: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x38);
pub const INK_DIM: Color32 = Color32::from_rgb(0x5c, 0x5b, 0x56);
pub const FIELD: Color32 = Color32::from_rgb(0x9c, 0x99, 0x90);
pub const FIELD_EDGE: Color32 = Color32::from_rgb(0x86, 0x83, 0x7b);
/// Manopole e cursori.
/// Arco acceso delle manopole (oro, più scuro dell'ambra dei pulsanti).
pub const KNOB_ARC: Color32 = Color32::from_rgb(0xd0, 0x98, 0x36);
pub const KNOB_RING: Color32 = Color32::from_rgb(0x8e, 0x8b, 0x83);
pub const KNOB_DARK: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);
pub const KNOB_CAP: Color32 = Color32::from_rgb(0xd8, 0xd8, 0xd6);
pub const KNOB_CAP_HI: Color32 = Color32::from_rgb(0xf6, 0xf6, 0xf4);
pub const SLOT: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
/// Barra del nome in basso.
pub const NAMEBAR: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1d);
pub const NAME_TEXT: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
/// Zone della tastiera.
pub const ZONE_REMOTE: Color32 = Color32::from_rgb(0x78, 0xa9, 0xc6);
pub const ZONE_THROUGH: Color32 = Color32::from_rgb(0x7a, 0x52, 0x1a);
/// Misuratori.
pub const METER_BG: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
pub const METER_GREEN: Color32 = Color32::from_rgb(0x4c, 0xd0, 0x5a);
pub const METER_YELLOW: Color32 = Color32::from_rgb(0xe8, 0xd0, 0x3a);
pub const METER_RED: Color32 = Color32::from_rgb(0xe8, 0x4a, 0x3a);

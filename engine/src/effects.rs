//! DSP degli effetti di Sonora che hanno un proprio modulo dedicato.
//!
//! Le varianti pubbliche (`AudioFx`) e il runtime degli slot restano in `audiofx`.

pub mod delay_designer;
pub mod delays;
pub mod amps;
pub mod distortion;
pub mod filters;
pub mod imaging;
pub mod legacy;
pub mod multifx;
pub mod pedals;
pub mod modulation;
pub mod pitch;
pub mod reverb;
pub mod tape;
pub mod vocoder;

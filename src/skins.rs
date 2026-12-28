//! Zehn Skins: Farben, Schriften und Hintergrund. Der Hintergrund wird einmal je Fenstergröße berechnet und danach nur
//! noch kopiert, deshalb kostet auch das aufwendigste Material beim Bedienen keine Zeit.

use crate::{effekte::Farbe, konfig::Konfig};
use std::sync::atomic::{AtomicPtr, Ordering::{Acquire, Release}};
pub use tempo::flaeche::{milchglas, Ton, NAV};
use tempo::{cyber, flaeche, leinwand::Maler, material::{self, Flaeche, Szene}};

const fn t(hex: u32, deckung: f32) -> Ton {
    Ton((hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, deckung)
}

impl Skin {
    /// Eckige Tafeln, durch die man den Hintergrund klar sieht
    pub fn eckig(&self) -> bool {
        self.maler.is_some()
    }
}

pub struct Skin {
    pub name: &'static str,
    pub text: Ton,
    pub leise: Ton,
    /// Tönung der Karten über dem weichgezeichneten Hintergrund
    pub karte: Ton,
    /// Lichtkante der Karten oben; nach unten läuft sie aus
    pub rand: Ton,
    /// Gewähltes und Bedienbares
    pub aktiv: Ton,
    pub akzent: Ton,
    /// Schrift auf der Farbe `aktiv`
    pub auf_aktiv: Ton,
    pub titelschrift: &'static str,
    /// Strichstärke von Überschriften und großen Zahlen
    pub gewicht: (i32, i32),
    pub radius: f32,
    pub hell: bool,
    /// Fensterrahmen
    pub rahmen: u32,
    szene: fn(&Flaeche) -> Szene,
    /// Malt Lichter über die Szene; diese Skins haben auch die eckigen Tafeln
    maler: Option<fn(&Flaeche) -> Maler>,
}

const WEISS: Ton = t(0xFFFFFF, 1.0);
const SEGOE: &str = "Segoe UI Variable Display";
const SITKA: &str = "Sitka Display";
const BAHN: &str = "Bahnschrift";

pub static SKINS: [Skin; 10] = [
    Skin { name: "Hologramm", text: t(0xF5F2FF, 1.0), leise: t(0xB6B2DA, 1.0), karte: t(0x060A1C, 0.74), rand: t(0x6FB4FF, 0.42), aktiv: t(0x2B4FE8, 1.0), akzent: t(0x7FE9FF, 1.0), auf_aktiv: WEISS, titelschrift: BAHN, gewicht: (400, 300), radius: 10.0, hell: false, rahmen: 0x050714, szene: cyber::hologramm, maler: Some(cyber::hologramm_maler) },
    Skin { name: "Neo-City", text: t(0xEFF8FF, 1.0), leise: t(0xA2BAD0, 1.0), karte: t(0x060818, 0.76), rand: t(0xFF62B4, 0.42), aktiv: t(0xC02A7E, 1.0), akzent: t(0x4FE0FF, 1.0), auf_aktiv: WEISS, titelschrift: BAHN, gewicht: (400, 300), radius: 10.0, hell: false, rahmen: 0x080B1A, szene: cyber::neocity, maler: Some(cyber::neocity_maler) },
    Skin { name: "Reaktor", text: t(0xEDF7FB, 1.0), leise: t(0x9DB2BD, 1.0), karte: t(0x050B12, 0.76), rand: t(0x4FD8F0, 0.42), aktiv: t(0x0B7C8C, 1.0), akzent: t(0xFFA04D, 1.0), auf_aktiv: WEISS, titelschrift: BAHN, gewicht: (600, 300), radius: 8.0, hell: false, rahmen: 0x070B10, szene: cyber::reaktor, maler: Some(cyber::reaktor_maler) },
    Skin { name: "Original", text: t(0xF1F1F6, 1.0), leise: t(0xA6A6B8, 1.0), karte: t(0x1A1A24, 0.72), rand: t(0xFFFFFF, 0.13), aktiv: t(0x8412EE, 1.0), akzent: t(0xFF2E9F, 1.0), auf_aktiv: WEISS, titelschrift: SEGOE, gewicht: (600, 350), radius: 14.0, hell: false, rahmen: 0x101017, szene: material::original, maler: None },
    Skin { name: "Samt & Seide", text: t(0xFFF3F4, 1.0), leise: t(0xDDB0BA, 1.0), karte: t(0x1E040F, 0.66), rand: t(0xFFB9C8, 0.30), aktiv: t(0xB01F50, 1.0), akzent: t(0xFF9DB2, 1.0), auf_aktiv: WEISS, titelschrift: SITKA, gewicht: (400, 400), radius: 18.0, hell: false, rahmen: 0x2A0614, szene: material::seide, maler: None },
    Skin { name: "Futura", text: t(0xEAF7FF, 1.0), leise: t(0x8FB0C4, 1.0), karte: t(0x08121E, 0.66), rand: t(0x7FDCFF, 0.32), aktiv: t(0x0B76B8, 1.0), akzent: t(0x5FD8FF, 1.0), auf_aktiv: WEISS, titelschrift: BAHN, gewicht: (400, 300), radius: 12.0, hell: false, rahmen: 0x060C15, szene: material::futura, maler: None },
    Skin { name: "Gamer", text: t(0xF4F6F5, 1.0), leise: t(0xA3ABA7, 1.0), karte: t(0x0B0D0C, 0.76), rand: t(0xFFFFFF, 0.17), aktiv: t(0x14803C, 1.0), akzent: t(0x5BF08C, 1.0), auf_aktiv: WEISS, titelschrift: BAHN, gewicht: (600, 400), radius: 8.0, hell: false, rahmen: 0x0C0E0D, szene: material::gamer, maler: None },
    Skin { name: "Synthwave", text: t(0xFFF3FF, 1.0), leise: t(0xC9ACE0, 1.0), karte: t(0x150728, 0.64), rand: t(0xFF9BE4, 0.36), aktiv: t(0xAE1F8E, 1.0), akzent: t(0x5CE1FF, 1.0), auf_aktiv: WEISS, titelschrift: BAHN, gewicht: (400, 300), radius: 12.0, hell: false, rahmen: 0x10051F, szene: material::synthwave, maler: None },
    Skin { name: "Nordlicht", text: t(0xF0FBF8, 1.0), leise: t(0xA3C2C4, 1.0), karte: t(0x07141E, 0.60), rand: t(0xB9FFE4, 0.26), aktiv: t(0x0F7F66, 1.0), akzent: t(0x7DF5C8, 1.0), auf_aktiv: WEISS, titelschrift: SEGOE, gewicht: (600, 300), radius: 16.0, hell: false, rahmen: 0x050B13, szene: material::nordlicht, maler: None },
    Skin { name: "Arktis", text: t(0x15222E, 1.0), leise: t(0x4D6173, 1.0), karte: t(0xFFFFFF, 0.66), rand: t(0xFFFFFF, 1.0), aktiv: t(0x1B6CAE, 1.0), akzent: t(0x0F79BA, 1.0), auf_aktiv: WEISS, titelschrift: SEGOE, gewicht: (600, 300), radius: 16.0, hell: true, rahmen: 0xEAF2F7, szene: material::arktis, maler: None },
];

/// Nummern der Skins in den Einstellungen. Sie bleiben fest, auch wenn Skins wegfallen.
pub const NUMMERN: [usize; SKINS.len()] = [11, 12, 13, 0, 1, 5, 6, 7, 8, 9];
static ORIGINAL: &Skin = &SKINS[3];
/// Nummer des Skins mit eigenem Bild
pub const EIGENER: usize = 10;
/// Weggefallene Skins werden zum Original.
pub fn gueltig(n: usize) -> usize {
    if n == EIGENER || NUMMERN.contains(&n) { n } else { 0 }
}
/// Nordlicht kleidet auch den Installer
pub const SETUP: usize = 8;
static EIGENER_SKIN: AtomicPtr<Skin> = AtomicPtr::new(std::ptr::null_mut());

pub fn skin(n: usize) -> &'static Skin {
    if n == EIGENER {
        // Einmal angelegte Skins werden nie freigegeben, deshalb bleiben alle Verweise gültig
        return unsafe { EIGENER_SKIN.load(Acquire).as_ref() }.unwrap_or(ORIGINAL);
    }
    NUMMERN.iter().position(|x| *x == n).map_or(ORIGINAL, |i| &SKINS[i])
}

/// Baut den Skin aus den Farben, die beim Einlesen im eigenen Bild gefunden wurden.
pub fn eigenen_bauen(k: &Konfig) {
    let [aktiv, akzent] = [0, 1].map(|i| Farbe::aus_hex(&k.bild_farben[i]));
    let (h, s, _) = aktiv.hsv();
    let farbe = |c: Farbe, a: f32| Ton(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0, a);
    let hsv = |s: f64, v: f64, a: f32| farbe(Farbe::aus_hsv(h, s, v), a);
    let deckung = k.bild_deckkraft as f32 / 100.0;
    let rahmen = Farbe::aus_hsv(h, s * 0.5, if k.bild_hell { 0.93 } else { 0.10 });
    let neu = Skin {
        name: "Eigenes Bild",
        text: if k.bild_hell { hsv(0.4, 0.12, 1.0) } else { hsv(0.04, 1.0, 1.0) },
        leise: if k.bild_hell { hsv(0.4, 0.30, 1.0) } else { hsv(0.10, 0.84, 1.0) },
        karte: if k.bild_hell { hsv(0.04, 1.0, deckung) } else { hsv(s * 0.6, 0.085, deckung) },
        rand: farbe(akzent, 0.45),
        aktiv: farbe(aktiv, 1.0),
        akzent: farbe(akzent, 1.0),
        auf_aktiv: WEISS,
        titelschrift: SEGOE,
        gewicht: (600, 350),
        radius: 14.0,
        hell: k.bild_hell,
        rahmen: (rahmen.r as u32) << 16 | (rahmen.g as u32) << 8 | rahmen.b as u32,
        szene: material::original,
        maler: None,
    };
    EIGENER_SKIN.store(Box::leak(Box::new(neu)), Release);
}

/// Berechnet den Hintergrund als BGRA-Punkte. `massstab` = Bildpunkte je Einheit.
pub fn hintergrund(s: &Skin, breite: usize, hoehe: usize, massstab: f32) -> Vec<u32> {
    flaeche::hintergrund(s.szene, s.maler, breite, hoehe, massstab)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nummern_bleiben_gueltig() {
        // In vorhandenen Einstellungen steht 10 für das eigene Bild; 2, 3 und 4 gab es früher
        assert_eq!((EIGENER, NUMMERN.contains(&EIGENER)), (10, false));
        assert_eq!([0, 1, 5, 9, SETUP, 11, 13, 99].map(|n| skin(n).name), ["Original", "Samt & Seide", "Futura", "Arktis", "Nordlicht", "Hologramm", "Reaktor", "Original"]);
        assert_eq!([2, 3, 4, 10, 99].map(gueltig), [0, 0, 0, 10, 0]);
    }
}
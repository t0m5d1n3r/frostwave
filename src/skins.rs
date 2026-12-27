//! Zehn Skins: Farben, Schriften und Hintergrund. Der Hintergrund wird einmal je Fenstergröße berechnet und danach nur
//! noch kopiert, deshalb kostet auch das aufwendigste Material beim Bedienen keine Zeit.

use crate::{cyber, effekte::Farbe, konfig::Konfig, leinwand::{bemalt, Maler}, material::{self, hash, Flaeche, Szene}};
use std::sync::{atomic::{AtomicPtr, Ordering::{Acquire, Release}}, Mutex};

#[derive(Clone, Copy, PartialEq)]
pub struct Ton(pub f32, pub f32, pub f32, pub f32);

const fn t(hex: u32, deckung: f32) -> Ton {
    Ton((hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, deckung)
}

impl Skin {
    /// Eckige Tafeln, durch die man den Hintergrund klar sieht
    pub fn eckig(&self) -> bool {
        self.maler.is_some()
    }
}

impl Ton {
    pub fn mit(self, deckung: f32) -> Ton {
        Ton(self.0, self.1, self.2, deckung)
    }
    /// Heller (> 1) oder dunkler (< 1)
    pub fn mal(self, x: f32) -> Ton {
        Ton((self.0 * x).min(1.0), (self.1 * x).min(1.0), (self.2 * x).min(1.0), self.3)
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

/// Breite der Navigationsspalte
pub const NAV: f32 = 208.0;

/// Berechnet den Hintergrund als BGRA-Punkte. `massstab` = Bildpunkte je Einheit.
pub fn hintergrund(s: &Skin, breite: usize, hoehe: usize, massstab: f32) -> Vec<u32> {
    /// Zu diesem Zeitpunkt stehen die Lichter am schönsten
    const MOMENT: f32 = 2.6;
    let fl = Flaeche { w: breite as f32 / massstab, h: hoehe as f32 / massstab, px: 1.0 / massstab };
    let szene = (s.szene)(&fl);
    let grund = rechnen(breite, hoehe, massstab, |x, y, rauschen| farbpunkt(szene(x, y), rauschen));
    match s.maler {
        Some(m) => bemalt(grund, breite, hoehe, massstab, &m(&fl), MOMENT),
        None => grund,
    }
}
/// Lineares Licht zu einem Bildpunkt; Glanzlichter laufen weich in Weiß aus.
fn farbpunkt(c: [f32; 3], rauschen: f32) -> u32 {
    let b = |v: f32| {
        let v = if v > 0.7 { 0.7 + 0.3 * (1.0 - (-(v - 0.7) / 0.3).exp()) } else { v.max(0.0) };
        ((v.powf(1.0 / 2.2) + rauschen).clamp(0.0, 1.0) * 255.0 + 0.5) as u32
    };
    0xFF00_0000 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2])
}

fn rechnen<T: Clone + Default + Send>(breite: usize, hoehe: usize, massstab: f32, punkt: impl Fn(f32, f32, f32) -> T + Sync) -> Vec<T> {
    let mut punkte = vec![T::default(); breite * hoehe];
    // Schmale Streifen, weil nicht jeder Teil des Bildes gleich viel Arbeit macht
    const ZEILEN: usize = 6;
    let streifen = Mutex::new(punkte.chunks_mut(ZEILEN * breite).enumerate());
    std::thread::scope(|sc| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            sc.spawn(|| loop {
                let punkt = &punkt;
                let Some((i, teil)) = streifen.lock().unwrap().next() else { break };
                for (n, p) in teil.iter_mut().enumerate() {
                    let (px, py) = (n % breite, n / breite + i * ZEILEN);
                    // Leichtes Rauschen verhindert sichtbare Stufen in dunklen Verläufen
                    let d = (hash(px as i32, py as i32) + hash(py as i32 + 5000, px as i32) - 1.0) / 255.0;
                    *p = punkt((px as f32 + 0.5) / massstab, (py as f32 + 0.5) / massstab, d);
                }
            });
        }
    });
    punkte
}

/// Weichgezeichneter und mit der Kartenfarbe getönter Hintergrund in voller Größe.
pub fn milchglas(p: &[u32], breite: usize, hoehe: usize, massstab: f32, ton: Ton) -> Vec<u32> {
    let f = (3.0 * massstab).round().max(1.0) as usize;
    let (b, h) = (breite.div_ceil(f), hoehe.div_ceil(f));
    let kanal = |c: u32, k: usize| (c >> (k * 8) & 255) as f32;
    let mut klein: Vec<[f32; 3]> = vec![[0.0; 3]; b * h];
    for k in 0..3 {
        let mut v = vec![0f32; b * h];
        for y in 0..h {
            for x in 0..b {
                let (mut s, mut n) = (0.0, 0.0);
                for qy in y * f..((y + 1) * f).min(hoehe) {
                    for qx in x * f..((x + 1) * f).min(breite) {
                        s += kanal(p[qy * breite + qx], k);
                        n += 1.0;
                    }
                }
                v[y * b + x] = s / n;
            }
        }
        // Dreimal gleitender Mittelwert, waagerecht und senkrecht, ergibt fast eine Glockenkurve
        for _ in 0..3 {
            for (laenge, zahl, schritt, sprung) in [(b, h, 1, b), (h, b, b, 1)] {
                for z in 0..zahl {
                    glaetten(&mut v, z * sprung, schritt, laenge, 7);
                }
            }
        }
        let farbe = [ton.2, ton.1, ton.0][k] * 255.0;
        for (a, v) in klein.iter_mut().zip(&v) {
            a[k] = v + (farbe - v) * ton.3;
        }
    }
    // Vergrößern mit geradliniger Zwischenrechnung; leichtes Rauschen verhindert Stufen
    let mut aus = vec![0u32; breite * hoehe];
    let zeilen = hoehe.div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get())).max(1);
    std::thread::scope(|sc| {
        for (t, teil) in aus.chunks_mut(zeilen * breite).enumerate() {
            let klein = &klein;
            sc.spawn(move || {
                let lage = |i: usize, n: usize| {
                    let v = ((i as f32 + 0.5) / f as f32 - 0.5).clamp(0.0, (n - 1) as f32);
                    (v as usize, (v as usize + 1).min(n - 1), v.fract())
                };
                for (n, a) in teil.iter_mut().enumerate() {
                    let (x, y) = (n % breite, n / breite + t * zeilen);
                    let ((x0, x1, u), (y0, y1, v)) = (lage(x, b), lage(y, h));
                    let (e, g, i, j) = (&klein[y0 * b + x0], &klein[y0 * b + x1], &klein[y1 * b + x0], &klein[y1 * b + x1]);
                    let d = hash(x as i32, y as i32);
                    let k = |k: usize| ((e[k] * (1.0 - u) + g[k] * u) * (1.0 - v) + (i[k] * (1.0 - u) + j[k] * u) * v + d) as u32;
                    *a = 0xFF00_0000 | k(2).min(255) << 16 | k(1).min(255) << 8 | k(0).min(255);
                }
            });
        }
    });
    aus
}
fn glaetten(v: &mut [f32], ab: usize, schritt: usize, laenge: usize, radius: usize) {
    let alt: Vec<f32> = (0..laenge).map(|i| v[ab + i * schritt]).collect();
    let an = |i: isize| alt[i.clamp(0, laenge as isize - 1) as usize];
    let radius = radius as isize;
    let mut s: f32 = (-radius..=radius).map(an).sum();
    for i in 0..laenge as isize {
        v[ab + i as usize * schritt] = s / (2 * radius + 1) as f32;
        s += an(i + radius + 1) - an(i - radius);
    }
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
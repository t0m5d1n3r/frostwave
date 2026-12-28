//! Materialien und Szenen der Skins. Gerechnet wird mit linearem Licht: jede Fläche hat eine Neigung und spiegelt ein
//! Fotostudio mit einer großen Lichtwanne oben links und einem schmalen Streifen rechts.

use crate::flaeche::NAV;
use std::f32::consts::PI;

pub type C = [f32; 3];
type V = [f32; 3];
pub type Szene = Box<dyn Fn(f32, f32) -> C + Sync>;

/// Größe des Fensters und eines Bildpunkts in Einheiten.
#[derive(Clone, Copy)]
pub struct Flaeche {
    pub w: f32,
    pub h: f32,
    pub px: f32,
}

/// Darunter ist in der Navigationsspalte Platz für ein Schmuckstück.
const FREI: f32 = 330.0;
const LICHT: V = [-0.46, -0.66, 0.594];

// ---- Rechnen ----

pub fn c(hex: u32) -> C {
    [16, 8, 0].map(|s| ((hex >> s & 255) as f32 / 255.0).powf(2.2))
}
pub fn mix(a: C, b: C, x: f32) -> C {
    let x = x.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * x, a[1] + (b[1] - a[1]) * x, a[2] + (b[2] - a[2]) * x]
}
pub fn mal(a: C, x: f32) -> C {
    [a[0] * x, a[1] * x, a[2] * x]
}
pub fn plus(a: C, b: C, x: f32) -> C {
    [a[0] + b[0] * x, a[1] + b[1] * x, a[2] + b[2] * x]
}
pub fn stufe(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn norm(a: V) -> V {
    mal(a, 1.0 / dot(a, a).sqrt().max(1e-6))
}
fn lang(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}
pub fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}
/// Weiches Rauschen ohne sichtbares Raster, etwa -1 bis 1.
pub fn rauschen(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let g = |a: i32, b: i32| {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        const R: [(f32, f32); 8] = [(1.0, 0.0), (D, D), (0.0, 1.0), (-D, D), (-1.0, 0.0), (-D, -D), (0.0, -1.0), (D, -D)];
        let r = R[(hash(ix as i32 + a, iy as i32 + b) * 7.999) as usize];
        r.0 * (fx - a as f32) + r.1 * (fy - b as f32)
    };
    let s = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (s(fx), s(fy));
    let (o, n) = (g(0, 0) + (g(1, 0) - g(0, 0)) * u, g(0, 1) + (g(1, 1) - g(0, 1)) * u);
    (o + (n - o) * v) * 1.5
}
fn schichten(x: f32, y: f32, n: usize) -> f32 {
    let (mut s, mut a, mut f) = (0.0, 0.55, 1.0);
    for _ in 0..n {
        s += a * rauschen(x * f, y * f + 17.0 * a);
        a *= 0.5;
        f *= 2.03;
    }
    s
}

// ---- Licht ----

/// Normale einer Höhenfläche.
fn normale(h: &impl Fn(f32, f32) -> f32, x: f32, y: f32, e: f32) -> V {
    let m = h(x, y);
    norm([(m - h(x + e, y)) / e, (m - h(x, y + e)) / e, 1.0])
}

fn vignette(f: C, x: f32, y: f32, fl: &Flaeche, mitte: (f32, f32), staerke: f32) -> C {
    let (u, v) = (x / fl.w - mitte.0, (y / fl.h - mitte.1) * 0.8);
    mal(f, (-(u * u + v * v) * staerke).exp())
}

// ---- Szenen ----

pub fn original(fl: &Flaeche) -> Szene {
    let fl = *fl;
    Box::new(move |x, y| {
        let glut = |mx: f32, my: f32, weite: f32| {
            let (dx, dy) = ((x - mx) / weite, (y - my) / weite);
            (-(dx * dx + dy * dy) * 2.2).exp()
        };
        let mut f = mix(c(0x101018), c(0x0B0B11), y / fl.h);
        f = plus(f, c(0x7A1BFF), 0.085 * glut(fl.w * 0.98, -fl.h * 0.10, fl.w * 0.62));
        f = plus(f, c(0xFF0A8C), 0.060 * glut(fl.w * 0.30, fl.h * 1.16, fl.w * 0.55));
        if x > NAV - fl.px && x < NAV { plus(f, [1.0; 3], 0.012) } else { f }
    })
}

/// Stoff unter Zug: Falten laufen strahlenförmig auf einen Punkt außerhalb des Bildes zu.
fn falten(x: f32, y: f32, von: (f32, f32), dicht: f32) -> f32 {
    let (dx, dy) = (x - von.0, y - von.1);
    let (r, w) = (lang(dx, dy), dy.atan2(dx));
    let zug = rauschen(r / 520.0, w * 1.4 + 3.0);
    let gross = rauschen(w * dicht + zug * 1.5, r / 900.0 + 5.0);
    let klein = rauschen(w * dicht * 2.3 + zug * 3.0 + gross * 0.8, r / 520.0);
    (gross + 0.32 * klein) * r / dicht
}

pub fn seide(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let von = (fl.w * 1.75, -fl.h * 1.30);
    Box::new(move |x, y| {
        let n = normale(&|x, y| falten(x, y, von, 15.0) * 0.85, x, y, 1.5);
        // Satin glänzt breit quer zum Faden und zeigt im Gegenlicht einen hellen Saum
        let h = norm([LICHT[0], LICHT[1], LICHT[2] + 1.0]);
        let glanz = dot(n, h).max(0.0);
        let mut f = mal(c(0x8E1440), 0.05 + 0.60 * dot(n, LICHT).max(0.0).powf(1.6));
        f = plus(f, c(0xFF7F9E), 0.42 * glanz.powi(26));
        f = plus(f, c(0xFFD9DF), 0.30 * glanz.powi(120));
        f = plus(f, c(0xD03A68), 0.30 * (1.0 - n[2]).powi(2));
        vignette(f, x, y, &fl, (0.62, 0.30), 1.9)
    })
}

pub fn futura(fl: &Flaeche) -> Szene {
    let fl = *fl;
    Box::new(move |x, y| {
        let mut f = mix(c(0x050B14), c(0x03060C), y / fl.h);
        let glut = |mx: f32, my: f32, w: f32| (-(((x - mx) / w).powi(2) + ((y - my) / w).powi(2)) * 2.0).exp();
        f = plus(f, c(0x0FA8FF), 0.10 * glut(fl.w * 0.95, fl.h * 1.05, fl.w * 0.55));
        f = plus(f, c(0x3A4BFF), 0.05 * glut(fl.w * 0.15, -fl.h * 0.05, fl.w * 0.45));
        // Höhenlinien eines gedachten Geländes, immer gleich fein
        let hoehe = |x: f32, y: f32| 11.0 * schichten(x / 430.0 + 2.0, y / 330.0, 3);
        let (m, e) = (hoehe(x, y), 1.0);
        let steil = lang(hoehe(x + e, y) - m, hoehe(x, y + e) - m).max(0.004);
        let d = (m - m.round()).abs() / steil;
        let haupt = (m.round() as i32).rem_euclid(5) == 0;
        let linie = ((if haupt { 0.75 } else { 0.55 }) / fl.px - d / fl.px + 0.5).clamp(0.0, 1.0);
        let maske = 0.10 + 0.90 * stufe(0.15, 1.1, x / fl.w * 0.55 + y / fl.h * 0.65);
        f = plus(f, c(0x27C9FF), linie * maske * if haupt { 0.42 } else { 0.14 });
        if haupt {
            f = plus(f, c(0x27C9FF), maske * 0.05 * stufe(9.0, 0.0, d));
        }
        let naht = (1.0 - (x - NAV).abs() / fl.px).max(0.0);
        plus(f, c(0x27C9FF), naht * 0.20 * (1.0 - (y / fl.h - 0.4).abs() * 1.4).max(0.0))
    })
}

/// Farbkreis mit gleichmäßiger Helligkeit.
fn bunt(x: f32) -> C {
    let k = |v: f32| (0.5 + 0.5 * ((x + v) * 2.0 * PI).cos()).powf(1.6);
    [k(0.0) + 0.03, k(0.67) * 0.8 + 0.02, k(0.36) * 1.15 + 0.04]
}

pub fn gamer(fl: &Flaeche) -> Szene {
    let fl = *fl;
    Box::new(move |x, y| {
        // Kohlefaser unter Klarlack: Köperbindung, jede Faserrichtung spiegelt anders
        const S: f32 = 5.2;
        let (u, v) = (x / S, y / S);
        let (ix, iy) = (u.floor() as i32, v.floor() as i32);
        let kette = (ix + iy).rem_euclid(4) < 2;
        let (qx, qy) = (u - u.floor() - 0.5, v - v.floor() - 0.5);
        let quer = if kette { qx } else { qy };
        let rund = (1.0 - (quer * 1.9).powi(2)).max(0.0);
        let schein = (-(((x - fl.w * 0.42) / (fl.w * 0.55)).powi(2) + ((y + fl.h * 0.10) / (fl.h * 0.75)).powi(2))).exp();
        let faser = if kette { 0.020 + 0.070 * schein } else { 0.010 + 0.022 * schein };
        let mut f = mal([0.95, 1.0, 1.02], faser * (0.25 + 0.75 * rund));
        // LED-Leisten am unteren Rand und neben der Navigation strahlen über den Lack
        let tief = 0.55 + 0.45 * rund;
        let ab = fl.h - y;
        let farbe = bunt(x / fl.w * 0.85 + 0.30);
        f = plus(f, farbe, tief * (0.20 * (-ab / 26.0).exp() + 0.045 * (-ab / 120.0).exp()));
        f = plus(f, mix(farbe, [1.0; 3], 0.35), 0.95 * stufe(2.4, 1.4, ab));
        let rechts = x - NAV;
        let farbe = bunt(0.30 + 0.17 + 0.85 * (1.0 - y / fl.h) * 0.5);
        let laenge = stufe(FREI - 60.0, fl.h, y);
        f = plus(f, farbe, laenge * tief * 0.16 * (-rechts.abs() / 15.0).exp());
        plus(f, mix(farbe, [1.0; 3], 0.35), laenge * 0.8 * (1.0 - (rechts.abs() - 0.4).max(0.0) / fl.px).clamp(0.0, 1.0))
    })
}

fn sterne(x: f32, y: f32, dichte: f32) -> f32 {
    let (ix, iy) = ((x / 23.0).floor() as i32, (y / 23.0).floor() as i32);
    let h = hash(ix, iy);
    if h > dichte {
        return 0.0;
    }
    let (sx, sy) = ((ix as f32 + 0.15 + 0.7 * hash(ix + 91, iy)) * 23.0, (iy as f32 + 0.15 + 0.7 * hash(ix, iy + 91)) * 23.0);
    let d2 = (x - sx).powi(2) + (y - sy).powi(2);
    (-d2 / (0.35 + 0.5 * hash(ix + 7, iy + 7))).exp() * (0.15 + 0.85 * hash(iy, ix).powi(3))
}

pub fn synthwave(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let horizont = fl.h * 0.70;
    let (sx, r) = (NAV + (fl.w - NAV) * 0.5, fl.h * 0.30);
    let sy = horizont - r * 0.42;
    Box::new(move |x, y| {
        if y < horizont {
            let t = y / horizont;
            let mut f = mix(mix(c(0x0B0420), c(0x2A0A4A), t * 1.2), c(0xA82470), stufe(0.55, 1.05, t).powi(2) * 0.75);
            f = plus(f, [0.9, 0.85, 1.0], sterne(x, y, 0.20) * (1.0 - t).powf(0.7));
            let d = lang(x - sx, y - sy);
            f = plus(f, c(0xFF3F8E), 0.30 * (-((d / r - 0.8).max(0.0) * 2.6)).exp());
            let v = (y - sy + r) / (2.0 * r);
            let lage = (v - 0.42) * 11.0;
            let schlitz = if v > 0.42 { let q = lage - lage.floor(); stufe(0.0, 0.10, q - 0.10 - v * 0.42) + stufe(0.05, 0.0, q) } else { 1.0 };
            let sonne = mix(c(0xFFD36A), c(0xFF2A7A), stufe(0.05, 0.85, v));
            f = mix(f, sonne, ((r - d) / fl.px + 0.5).clamp(0.0, 1.0) * schlitz.min(1.0));
            for (i, farbe) in [(0.0f32, 0x3A1058), (1.0, 0x120424)] {
                let fern = stufe(20.0, fl.w * 0.42, (x - sx).abs());
                let berg = horizont - (16.0 + (74.0 - 26.0 * i) * (0.5 + schichten(x / (190.0 - 60.0 * i) + 31.0 * i, 4.0, 4))) * fern;
                let a = ((y - berg) / fl.px + 0.5).clamp(0.0, 1.0);
                f = mix(f, mix(c(farbe), c(0xC03088), (1.0 - i) * 0.25 * stufe(horizont - 60.0, horizont, y)), a);
                f = plus(f, c(0xFF6AC8), i * a * 0.30 * stufe(2.2, 0.0, y - berg));
            }
            return f;
        }
        let t = (y - horizont) / (fl.h - horizont);
        let tiefe = 1.0 / (t + 0.035);
        let mut f = mix(c(0x3C0A52), c(0x08021A), t.sqrt() * 1.1);
        // Gitter mit richtiger Kantenglättung: Breite der Linie je Entfernung
        let quer = tiefe * 1.15;
        let aq = 1.15 * tiefe * tiefe * fl.px / (fl.h - horizont);
        let laengs = (x - sx) * tiefe / 330.0;
        let al = tiefe * fl.px / 330.0;
        let linie = |v: f32, breite: f32, ab: f32| ((breite - (v - v.round()).abs()) / ab + 0.5).clamp(0.0, 1.0) * (1.0 - stufe(0.25, 0.7, ab));
        let g = linie(quer, 0.010 + aq * 0.6, aq).max(linie(laengs, 0.007 + al * 0.6, al));
        f = plus(f, c(0xFF3FD0), g * (0.16 + 0.55 * t));
        // Spiegelung der Sonne auf dem Boden
        f = plus(f, c(0xFF4A8C), 0.16 * (-((x - sx) / (r * 0.8)).powi(2)).exp() * (1.0 - t).powi(2));
        plus(f, c(0xFF7AC8), 0.65 * (-(y - horizont) / 3.5).exp())
    })
}

pub fn nordlicht(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let ufer = fl.h * 0.81;
    let himmel = move |x: f32, y: f32| -> C {
        let t = y / ufer;
        let mut f = mix(c(0x03070F), c(0x0B2A3A), t.powf(1.5));
        f = plus(f, [0.85, 0.95, 1.0], sterne(x, y, 0.42) * 0.9 * (1.0 - t).max(0.0));
        for i in 0..3 {
            let i = i as f32;
            let u = x / fl.w * (1.7 + 0.5 * i) + i * 3.7;
            // Vorhang: gewellter Saum, darüber senkrechte Strahlen
            let saum = fl.h * (0.50 - 0.13 * i) + fl.h * 0.20 * rauschen(u, i * 9.0 + 0.5) + fl.h * 0.035 * rauschen(u * 4.0, i + 3.5);
            let hoch = (saum - y) / fl.h;
            let zug = u + 0.25 * rauschen(u * 2.0, y / fl.h * 0.6 + i);
            let strahl = (0.55 + 0.50 * rauschen(zug * 26.0, 0.5 + i) + 0.35 * rauschen(zug * 9.0, 7.5 + i)).clamp(0.05, 1.4);
            let hell = if hoch > 0.0 { (-hoch * 5.2).exp() * stufe(-0.004, 0.03, hoch) } else { 0.0 } + 0.35 * (-(hoch * 13.0).powi(2)).exp();
            let farbe = mix(mix(c(0x4DFFB0), c(0x1FC8B0), hoch * 5.0), c(0x7A3FFF), stufe(0.10, 0.42, hoch));
            f = plus(f, farbe, hell * strahl * (0.42 - 0.10 * i));
        }
        for (i, farbe) in [(0, 0x14313F), (1, 0x0A1C27), (2, 0x050E16)] {
            let i = i as f32;
            let berg = ufer - fl.h * (0.19 - 0.055 * i) * (0.62 + schichten(x / (330.0 - 70.0 * i) + 13.0 * i + 2.0, 2.0 + i, 5));
            let a = ((y - berg) / fl.px + 0.5).clamp(0.0, 1.0);
            // Dunst am Fuß der Berge
            f = mix(f, mix(c(farbe), c(0x1D5257), 0.45 * stufe(ufer - fl.h * 0.13, ufer, y) * (1.0 - 0.3 * i)), a);
        }
        f
    };
    Box::new(move |x, y| {
        if y < ufer {
            return himmel(x, y);
        }
        // Stiller See
        let t = (y - ufer) / (fl.h - ufer);
        let welle = rauschen(x / 60.0, y / (1.6 + 5.0 * t)) * (0.6 + 9.0 * t);
        let f = himmel(x + welle, (ufer - (y - ufer) * 1.7 - welle * 0.8).clamp(0.0, ufer - 1.0));
        plus(mal(f, 0.62 - 0.30 * t), c(0x62D9C0), 0.10 * (-(y - ufer) / 2.0).exp())
    })
}

pub fn arktis(fl: &Flaeche) -> Szene {
    let fl = *fl;
    Box::new(move |x, y| {
        // Vom Wind geformter Schnee: lange, weiche Rücken mit einer klaren Kante
        let hoehe = |x: f32, y: f32| {
            let warp = 1.3 * rauschen(x / 620.0, y / 420.0) + 0.35 * rauschen(x / 240.0 + 9.0, y / 200.0);
            let p = (y * 0.92 + x * 0.30) / 205.0 + warp;
            let q = p - p.floor();
            let ruecken = if q < 0.72 { stufe(0.0, 0.72, q) } else { 1.0 - stufe(0.72, 1.0, q) };
            ruecken * 46.0 + 1.2 * rauschen(x / 46.0, y / 15.0)
        };
        let n = normale(&hoehe, x, y, 2.0);
        let hell = dot(n, norm([-0.55, -0.55, 0.75])).max(0.0);
        let mut f = mix(c(0x9FBFD8), c(0xFBFDFF), stufe(0.18, 0.98, hell));
        f = mix(f, c(0xE9F2F8), 0.45);
        if x < NAV {
            f = mix(f, c(0xF3F8FB), 0.55);
        }
        let kante = (1.0 - (x - NAV).abs() / fl.px).max(0.0);
        mix(f, c(0xA9C3D5), kante * 0.8)
    })
}

const VIERTEL: [(f32, f32); 4] = [(-0.125, -0.375), (0.375, -0.125), (0.125, 0.375), (-0.375, 0.125)];
/// Mittelt vier Stellen je Bildpunkt, damit feine Kanten nicht treppig werden.
pub fn geglaettet(px: f32, s: impl Fn(f32, f32) -> C + Sync + 'static) -> Szene {
    Box::new(move |x, y| VIERTEL.iter().fold([0.0; 3], |f, (dx, dy)| plus(f, s(x + dx * px, y + dy * px), 0.25)))
}

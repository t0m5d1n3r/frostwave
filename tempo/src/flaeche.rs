//! Hintergründe des Fensters: Punkte berechnen, weichzeichnen und fortsetzen.

use crate::{leinwand::{bemalt, Maler}, material::{hash, Flaeche, Szene}};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq)]
pub struct Ton(pub f32, pub f32, pub f32, pub f32);

impl Ton {
    pub fn mit(self, deckung: f32) -> Ton {
        Ton(self.0, self.1, self.2, deckung)
    }
    /// Heller (> 1) oder dunkler (< 1)
    pub fn mal(self, x: f32) -> Ton {
        Ton((self.0 * x).min(1.0), (self.1 * x).min(1.0), (self.2 * x).min(1.0), self.3)
    }
}

/// Breite der Navigationsspalte
pub const NAV: f32 = 208.0;

/// Berechnet den Hintergrund als BGRA-Punkte. `massstab` = Bildpunkte je Einheit.
pub fn hintergrund(szene: fn(&Flaeche) -> Szene, maler: Option<fn(&Flaeche) -> Maler>, breite: usize, hoehe: usize, massstab: f32) -> Vec<u32> {
    /// Zu diesem Zeitpunkt stehen die Lichter am schönsten
    const MOMENT: f32 = 2.6;
    let fl = Flaeche { w: breite as f32 / massstab, h: hoehe as f32 / massstab, px: 1.0 / massstab };
    let szene = szene(&fl);
    let grund = rechnen(breite, hoehe, massstab, |x, y, rauschen| farbpunkt(szene(x, y), rauschen));
    match maler {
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
                    mitteln(&mut v, z * sprung, schritt, laenge, 7);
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
fn mitteln(v: &mut [f32], ab: usize, schritt: usize, laenge: usize, radius: usize) {
    let alt: Vec<f32> = (0..laenge).map(|i| v[ab + i * schritt]).collect();
    let an = |i: isize| alt[i.clamp(0, laenge as isize - 1) as usize];
    let radius = radius as isize;
    let mut s: f32 = (-radius..=radius).map(an).sum();
    for i in 0..laenge as isize {
        v[ab + i as usize * schritt] = s / (2 * radius + 1) as f32;
        s += an(i + radius + 1) - an(i - radius);
    }
}

// ---- Eigenes Bild ----

/// Punkte in BGRX, dazu Breite und Höhe.
struct Punkte(Vec<u32>, usize, usize);

/// Macht aus den Bytes B, G, R, X deckende Punkte.
pub fn aus_bytes(p: &[u8]) -> Vec<u32> {
    p.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], 255])).collect()
}

/// Vergrößert ein sehr kleines Bild weich auf das ganze Fenster.
pub fn fortsetzen(klein: Vec<u32>, (kb, kh): (usize, usize), (b, h): (usize, usize), hell: f64) -> Vec<u32> {
    let weich = glaetten(&Punkte(klein, kb, kh));
    let mut aus = Vec::with_capacity(b * h);
    for y in 0..h {
        for x in 0..b {
            aus.push(abtasten(&weich, x as f64 / b as f64, y as f64 / h as f64, hell));
        }
    }
    aus
}

pub fn kanaele(c: u32) -> [f64; 3] {
    [(c >> 16 & 255) as f64, (c >> 8 & 255) as f64, (c & 255) as f64]
}
pub fn punkt(k: [f64; 3]) -> u32 {
    0xFF00_0000 | (k[0] as u32) << 16 | (k[1] as u32) << 8 | k[2] as u32
}

fn glaetten(p: &Punkte) -> Punkte {
    let (b, h) = (p.1 as i32, p.2 as i32);
    let an = |x: i32, y: i32| kanaele(p.0[(y.clamp(0, h - 1) * b + x.clamp(0, b - 1)) as usize]);
    let mut aus = Vec::with_capacity(p.0.len());
    for y in 0..h {
        for x in 0..b {
            let mut s = [0.0; 3];
            for (dx, dy) in (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))) {
                let k = an(x + dx, y + dy);
                (0..3).for_each(|i| s[i] += k[i] / 25.0);
            }
            aus.push(punkt(s));
        }
    }
    Punkte(aus, p.1, p.2)
}

fn abtasten(p: &Punkte, x: f64, y: f64, hell: f64) -> u32 {
    let (x, y) = ((x * p.1 as f64 - 0.5).clamp(0.0, p.1 as f64 - 1.001), (y * p.2 as f64 - 0.5).clamp(0.0, p.2 as f64 - 1.001));
    let (ix, iy, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
    let (a, b, c, d) = (kanaele(p.0[iy * p.1 + ix]), kanaele(p.0[iy * p.1 + ix + 1]), kanaele(p.0[(iy + 1) * p.1 + ix]), kanaele(p.0[(iy + 1) * p.1 + ix + 1]));
    let mut k = [0.0; 3];
    for i in 0..3 {
        k[i] = ((a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy) * hell;
    }
    punkt(k)
}

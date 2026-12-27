//! Animationen für das Display der ROG Azoth: 208 × 64 Punkte in 16 Graustufen. Sechs bringt Frostwave mit, dazu
//! kommen eigene GIFs und Bilder. Aufbau der Daten nach rog-azoth-control (MIT) und azoth-nn.

use crate::{material::{hash, norm}, sprache::tx};
use std::f32::consts::{PI, TAU};

pub const B: usize = 208;
pub const H: usize = 64;
const BILD: usize = B * H / 2;
/// So viele Bilder sind über den Funkempfänger erprobt
pub const HOECHSTENS: usize = 36;

#[derive(Clone, PartialEq, Debug)]
pub struct Film {
    bilder: Vec<Vec<u8>>,
    /// Anzeigedauer je Bild in Millisekunden
    dauer: Vec<u16>,
}

impl Film {
    /// Aus Graubildern (0 bis 255) in Displaygröße.
    pub fn neu(bilder: &[(Vec<u8>, u16)]) -> Film {
        const MUSTER: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
        let packen = |grau: &[u8]| {
            // Leichtes Punktmuster statt sichtbarer Stufen in Verläufen
            let stufe = |i: usize| ((grau[i] as i32 * 15 * 16 / 255 + MUSTER[i / B % 4 * 4 + i % B % 4]) / 16).min(15) as u8;
            (0..BILD).map(|i| stufe(2 * i) | stufe(2 * i + 1) << 4).collect()
        };
        Film { bilder: bilder.iter().map(|b| packen(&b.0)).collect(), dauer: bilder.iter().map(|b| b.1.max(20)).collect() }
    }

    /// Alles hintereinander, wie es die Tastatur erwartet: Anzahl, Dauer je Bild, Bilder.
    pub fn daten(&self) -> Vec<u8> {
        let mut d = (self.bilder.len() as u16).to_le_bytes().to_vec();
        d.extend(self.dauer.iter().flat_map(|t| t.to_le_bytes()));
        self.bilder.iter().for_each(|b| d.extend(b));
        d
    }

    pub fn aus_daten(d: &[u8]) -> Option<Film> {
        let n = u16::from_le_bytes([*d.first()?, *d.get(1)?]) as usize;
        if n == 0 || n > HOECHSTENS || d.len() != 2 + n * (2 + BILD) {
            return None;
        }
        let dauer = d[2..2 + 2 * n].chunks(2).map(|t| u16::from_le_bytes([t[0], t[1]])).collect();
        Some(Film { bilder: d[2 + 2 * n..].chunks(BILD).map(|b| b.to_vec()).collect(), dauer })
    }

    #[cfg(test)]
    pub fn laenge(&self) -> usize {
        self.bilder.len()
    }

    /// Das Bild zu einem Zeitpunkt in Sekunden als BGRA-Punkte.
    pub fn vorschau(&self, zeit: f32) -> Vec<u32> {
        let ganz: u32 = self.dauer.iter().map(|d| *d as u32).sum();
        let mut rest = (zeit * 1000.0) as u32 % ganz.max(1);
        let mut n = 0;
        while n + 1 < self.dauer.len() && rest >= self.dauer[n] as u32 {
            rest -= self.dauer[n] as u32;
            n += 1;
        }
        self.bilder[n].iter().flat_map(|b| [b & 15, b >> 4]).map(|v| 0xFF00_0000 | v as u32 * 0x11_1111).collect()
    }
}

/// Wählt aus zu vielen Bildern gleichmäßig aus; die Gesamtdauer bleibt gleich.
pub fn auswaehlen(dauer: &[u16]) -> Vec<(usize, u16)> {
    let n = dauer.len().min(HOECHSTENS);
    (0..n).map(|i| {
        let (von, bis) = (i * dauer.len() / n, (i + 1) * dauer.len() / n);
        (von, dauer[von..bis].iter().map(|d| *d as u32).sum::<u32>().clamp(20, 60_000) as u16)
    }).collect()
}

/// Bringt ein Bild in BGRX auf Displaygröße: ganz mit schwarzem Rand oder füllend mit Beschnitt.
pub fn einpassen(p: &[u32], b: usize, h: usize, fuellen: bool) -> Vec<u8> {
    let (fx, fy) = (B as f32 / b as f32, H as f32 / h as f32);
    let f = if fuellen { fx.max(fy) } else { fx.min(fy) };
    let (links, oben) = ((b as f32 - B as f32 / f) / 2.0, (h as f32 - H as f32 / f) / 2.0);
    (0..B * H).map(|i| {
        // Mittelwert über alle Punkte, die auf diesen einen fallen
        let von = |i: usize, rand: f32| rand + i as f32 / f;
        let (x0, x1, y0, y1) = (von(i % B, links), von(i % B + 1, links), von(i / B, oben), von(i / B + 1, oben));
        if (x0 + x1) < 0.0 || (y0 + y1) < 0.0 || (x0 + x1) / 2.0 >= b as f32 || (y0 + y1) / 2.0 >= h as f32 {
            return 0;
        }
        let grenze = |a: f32, z: f32, n: usize| { let a = (a.max(0.0) as usize).min(n - 1); (a, (z.ceil().max(0.0) as usize).clamp(a + 1, n)) };
        let ((x0, x1), (y0, y1)) = (grenze(x0, x1, b), grenze(y0, y1, h));
        let summe: u64 = (y0..y1).flat_map(|y| &p[y * b + x0..y * b + x1]).map(|c| ((c >> 16 & 255) * 54 + (c >> 8 & 255) * 183 + (c & 255) * 19) as u64).sum();
        (summe / 256 / ((x1 - x0) * (y1 - y0)) as u64).min(255) as u8
    }).collect()
}

pub fn namen() -> [&'static str; 6] {
    [tx("Warp", "Warp"), tx("Puls", "Pulse"), tx("Datenregen", "Data rain"), tx("Equalizer", "Equaliser"), tx("Wellenfeld", "Wave field"), tx("Eiskristall", "Ice crystal")]
}

/// Mitgelieferte Animationen; jede läuft ohne sichtbaren Sprung im Kreis.
pub fn eigene() -> Vec<Film> {
    const N: usize = 30;
    (0..6).map(|art| {
        let bilder: Vec<(Vec<u8>, u16)> = (0..N).map(|n| {
            let t = n as f32 / N as f32;
            let mut p = Papier(vec![0.0; B * H]);
            match art {
                0 => warp(&mut p, t),
                1 => puls(&mut p, t),
                2 => regen(&mut p, t),
                3 => equalizer(&mut p, t),
                4 => wellen(&mut p, t),
                _ => kristall(&mut p, t),
            }
            (p.0.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8).collect(), 60)
        }).collect();
        Film::neu(&bilder)
    }).collect()
}

struct Papier(Vec<f32>);
impl Papier {
    fn linie(&mut self, a: (f32, f32), b: (f32, f32), dick: f32, va: f32, vb: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = (dx * dx + dy * dy).max(1e-6);
        let grenze = |a: f32, b: f32, n: usize| ((a.min(b) - dick - 1.0).max(0.0) as usize, ((a.max(b) + dick + 2.0).max(0.0) as usize).min(n));
        let ((x0, x1), (y0, y1)) = (grenze(a.0, b.0, B), grenze(a.1, b.1, H));
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let u = ((px * dx + py * dy) / l2).clamp(0.0, 1.0);
                let d = ((px - u * dx).powi(2) + (py - u * dy).powi(2)).sqrt();
                let v = (dick / 2.0 + 0.5 - d).clamp(0.0, 1.0) * (va + (vb - va) * u);
                let z = &mut self.0[y * B + x];
                *z = z.max(v);
            }
        }
    }
    fn feld(&mut self, x: i32, y: i32, b: i32, h: i32, v: f32) {
        for j in y.max(0)..(y + h).min(H as i32) {
            for i in x.max(0)..(x + b).min(B as i32) {
                let z = &mut self.0[j as usize * B + i as usize];
                *z = z.max(v);
            }
        }
    }
}

fn warp(p: &mut Papier, t: f32) {
    for i in 0..120 {
        let w = hash(i, 3) * TAU;
        let u = (hash(i, 5) + t * (1 + i % 2) as f32).fract();
        let ort = |u: f32| { let d = 3.0 + 125.0 * u.max(0.0).powf(2.2); (104.0 + d * w.cos(), 32.0 + d * w.sin()) };
        p.linie(ort(u - 0.05 - 0.05 * u), ort(u), 0.8 + 1.3 * u, 0.0, (u * 3.0).min(1.0));
    }
}

fn puls(p: &mut Papier, t: f32) {
    for x in (0..B as i32).step_by(16) {
        p.feld(x, 0, 1, H as i32, 0.07);
    }
    for y in (0..H as i32).step_by(16) {
        p.feld(0, y, B as i32, 1, 0.07);
    }
    let kurve = |x: f32| {
        let u = (x / 104.0).fract();
        let zacke = |m: f32, b: f32| (-((u - m) / b).powi(2)).exp();
        36.0 - 4.0 * zacke(0.22, 0.035) + 5.0 * zacke(0.365, 0.010) - 27.0 * zacke(0.40, 0.014) + 12.0 * zacke(0.44, 0.012) - 7.0 * zacke(0.64, 0.05)
    };
    let hell = |x: f32| (1.0 - (t - x / B as f32).rem_euclid(1.0) * 1.15).max(0.0);
    for x in 0..B {
        let x = x as f32;
        // Vor dem Schreibstrahl bleibt eine Lücke
        if hell(x + 1.0) <= hell(x) || (t - x / B as f32).rem_euclid(1.0) < 0.01 {
            p.linie((x, kurve(x)), (x + 1.0, kurve(x + 1.0)), 1.8, hell(x), hell(x + 1.0));
        } else {
            p.linie((x, kurve(x)), (x + 1.0, kurve(x + 1.0)), 1.8, hell(x), hell(x));
        }
    }
    let x = t * B as f32;
    p.linie((x, kurve(x)), (x, kurve(x)), 5.0, 1.0, 1.0);
}

fn regen(p: &mut Papier, t: f32) {
    for s in 0..26 {
        let (zeilen, lang) = (22i32, 6 + (hash(s, 1) * 9.0) as i32);
        let kopf = ((hash(s, 2) + t * (1 + s % 2) as f32).fract() * zeilen as f32) as i32;
        for i in 0..lang {
            let z = (kopf - i).rem_euclid(zeilen);
            let v = if i == 0 { 1.0 } else { 0.62 * (1.0 - i as f32 / lang as f32) };
            for bit in 0..15 {
                if hash(s * 97 + z * 13, bit + if i < 3 { kopf } else { 0 }) > 0.52 {
                    p.feld(s * 8 + 1 + bit % 3 * 2, z * 6 + bit / 3 - 2, 2, 1, v);
                }
            }
        }
    }
}

fn equalizer(p: &mut Papier, t: f32) {
    for i in 0..26 {
        let h = |k: i32| hash(i, k + 20);
        let hoehe = |t: f32| {
            let s: f32 = (1..5).map(|n| (0.5 / n as f32) * ((t * n as f32 + h(n)) * TAU).sin()).sum();
            let form = 0.45 + 0.40 * ((i as f32 - 6.0) / 9.0).cos().abs();
            ((form + 0.55 * s) * 12.0).clamp(1.0, 13.0) as i32
        };
        let jetzt = hoehe(t);
        for k in 0..jetzt {
            p.feld(i * 8 + 1, 58 - k * 4, 6, 3, 0.35 + 0.045 * k as f32);
        }
        let spitze = (0..7).map(|n| hoehe(t - n as f32 / 30.0) - n / 3).max().unwrap_or(1);
        p.feld(i * 8 + 1, 58 - spitze * 4, 6, 1, 1.0);
        p.feld(i * 8 + 1, 62, 6, 1, 0.25);
    }
}

fn wellen(p: &mut Papier, t: f32) {
    for z in (0..20).rev() {
        let tief = 1.0 + z as f32 * 0.32;
        for x in -34..=34 {
            let (wx, wz) = (x as f32 * 0.30, z as f32);
            let hoch = 0.55 * (wx * 0.9 + t * TAU).sin() + 0.45 * (wz * 0.62 - t * TAU + wx * 0.35).cos();
            let (sx, sy) = (104.0 + wx * 34.0 / tief, 14.0 + (42.0 - 13.0 * hoch) / tief);
            let v = (0.30 + 0.70 * (hoch * 0.5 + 0.5)) * (1.25 / tief).min(1.0);
            p.linie((sx, sy), (sx, sy), (2.6 / tief).max(0.7), v, v);
        }
    }
}

fn kristall(p: &mut Papier, t: f32) {
    let atem = 0.5 - 0.5 * (t * TAU).cos();
    let auf = |w: f32, r: f32| (104.0 + r * w.cos(), 32.0 + r * w.sin());
    for i in 0..6 {
        let w = (i as f32 + t) * PI / 3.0;
        p.linie(auf(w, 3.0), auf(w, 29.0), 1.6, 1.0, 0.9);
        for (r, l) in [(11.0, 7.0), (18.0, 8.0), (24.0, 4.5)] {
            for s in [-1.0, 1.0] {
                let a = auf(w, r);
                let l = l * (0.75 + 0.25 * atem);
                p.linie(a, (a.0 + l * (w + s * PI / 3.0).cos(), a.1 + l * (w + s * PI / 3.0).sin()), 1.3, 0.85, 0.45);
            }
        }
        p.linie(auf(w, 8.0), auf(w + PI / 3.0, 8.0), 1.1, 0.7, 0.7);
    }
    // Schneeflocken treiben vorbei, nahe schneller als ferne
    for i in 0..46 {
        let n = norm([0.3 + hash(i, 61), 1.0, 0.0]);
        let x = (hash(i, 62) * B as f32 + 14.0 * (t * TAU + i as f32).sin() * n[0]).rem_euclid(B as f32);
        if (x - 104.0).abs() < 36.0 {
            continue;
        }
        let y = ((hash(i, 63) + t * (1 + i % 2) as f32).fract()) * 72.0 - 4.0;
        let v = 0.30 + 0.60 * hash(i, 64);
        p.linie((x, y), (x, y), 1.0 + 1.6 * hash(i, 65), v, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daten_hin_und_zurueck() {
        let weiss_links: Vec<u8> = (0..B * H).map(|i| if i % B < B / 2 { 255 } else { 0 }).collect();
        let f = Film::neu(&[(weiss_links, 100), (vec![0; B * H], 0)]);
        let d = f.daten();
        // Anzahl, Dauer (mindestens 20 ms), dann je Byte zwei Punkte, der linke im unteren Teil
        assert_eq!(d[..6], [2, 0, 100, 0, 20, 0]);
        assert_eq!(d.len(), 6 + 2 * 6656);
        assert_eq!((d[6], d[6 + 51], d[6 + 52], d[6 + 103]), (0xFF, 0xFF, 0, 0));
        assert_eq!(Film::aus_daten(&d), Some(f.clone()));
        assert_eq!(Film::aus_daten(&d[..d.len() - 1]), None);
        assert_eq!(Film::aus_daten(&[]), None);
        assert_eq!((f.vorschau(0.05)[0], f.vorschau(0.11)[0], f.vorschau(0.13)[0]), (0xFFFF_FFFF, 0xFF00_0000, 0xFFFF_FFFF));
    }

    #[test]
    fn lange_gifs_werden_gekuerzt() {
        assert_eq!(auswaehlen(&[50, 70]), [(0, 50), (1, 70)]);
        let w = auswaehlen(&[40; 200]);
        assert_eq!((w.len(), w[0].0, w.iter().map(|x| x.1 as u32).sum::<u32>()), (HOECHSTENS, 0, 8000));
        assert!(w.windows(2).all(|p| p[0].0 < p[1].0));
    }

    #[test]
    fn einpassen_ganz_und_fuellend() {
        let p = vec![0xFFFF_FFFF; 100 * 100];
        let ganz = einpassen(&p, 100, 100, false);
        assert_eq!((ganz[32 * B], ganz[32 * B + 104], ganz[104]), (0, 255, 255));
        assert!(einpassen(&p, 100, 100, true).iter().all(|v| *v == 255));
        for (b, h) in [(1, 1), (1, 900), (900, 1), (3000, 7)] {
            einpassen(&vec![0; b * h], b, h, false);
            einpassen(&vec![0; b * h], b, h, true);
        }
    }

    #[test]
    fn mitgelieferte_sind_brauchbar() {
        let alle = eigene();
        assert_eq!(alle.len(), namen().len());
        for f in alle {
            assert!(f.laenge() <= HOECHSTENS && f.daten().len() < 250_000);
            assert!(f.vorschau(0.0) != f.vorschau(0.5));
            assert!(f.vorschau(0.3).iter().filter(|p| *p & 255 > 100).count() > 100);
        }
    }
}

//! Drei aufwendige Skins: ein Globus aus Licht, eine Straßenschlucht bei Nacht und der Blick in einen Reaktor.
//! Jeder besteht aus einem gerechneten Grund und einem Maler für die Lichter.

use crate::{leinwand::{hell, misch, Leinwand, Licht, Maler}, material::{c, geglaettet, hash, mal, mix, norm, plus, rauschen, stufe, Flaeche, Szene, C}};
use std::f32::consts::{PI, TAU};

const fn l(hex: u32) -> Licht {
    [(hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0]
}
fn zufall(i: usize, n: usize) -> f32 {
    hash(i as i32 * 7 + 13, n as i32 * 31 + 5)
}
/// Heller Kopf mit Schweif: `x` = Abstand hinter dem Kopf (0 bis 1)
fn komet(x: f32) -> f32 {
    (x / 0.015).min(1.0) * (1.0 - x).max(0.0).powi(5)
}

/// Rundinstrument unten in der Navigationsspalte.
fn instrument(l: &mut Leinwand, fl: &Flaeche, t: f32, a: Licht, b: Licht, art: usize) {
    if fl.h < 610.0 {
        return;
    }
    let (m, r) = ((104.0, fl.h - 122.0), 74.0);
    let auf = |w: f32, r: f32| (m.0 + r * w.cos(), m.1 + r * w.sin());
    for i in 0..60 {
        let w = i as f32 / 60.0 * TAU;
        let lauf = komet((t * 0.22 - i as f32 / 60.0).rem_euclid(1.0));
        let lang = if i % 5 == 0 { 7.0 } else { 3.5 };
        let f = hell(a, 0.22 + 0.78 * lauf);
        l.linie(auf(w, r), auf(w, r + lang), 1.1, false, f, f);
    }
    for (radius, von, weit, tempo, breite, kraft) in [(66.0, 0.0, 1.9, 0.55, 2.4, 0.85), (66.0, 2.6, 0.9, 0.55, 2.4, 0.35), (58.0, 1.0, 2.6, -0.85, 1.2, 0.60), (58.0, 4.4, 0.8, -0.85, 1.2, 0.9), (49.0, 0.4, 1.2, 1.3, 3.2, 0.55), (49.0, 3.5, 1.2, 1.3, 3.2, 0.55)] {
        l.bogen(m, radius, von + t * tempo, von + weit + t * tempo, breite, hell(if tempo < 0.0 { b } else { a }, kraft));
    }
    match art {
        0 => {
            // Zwei gegenläufige Dreiecke
            for (s, f) in [(1.0, a), (-1.0, b)] {
                for i in 0..3 {
                    let w = |i: i32| s * t * 0.5 + i as f32 / 3.0 * TAU;
                    l.strahl(auf(w(i), 33.0), auf(w(i + 1), 33.0), 1.1, hell(f, 0.8), hell(f, 0.8));
                }
            }
        }
        1 => {
            // Radar
            for i in 0..26 {
                let w = t * 1.5 - i as f32 * 0.045;
                l.linie(m, auf(w, 42.0), 2.2, true, hell(a, 0.28 * (1.0 - i as f32 / 26.0)), hell(a, 0.34 * (1.0 - i as f32 / 26.0)));
            }
            l.bogen(m, 21.0, 0.0, TAU, 0.8, hell(a, 0.3));
            for i in 0..5 {
                let (w, r) = (zufall(i, 1) * TAU, 10.0 + 28.0 * zufall(i, 2));
                let seit = (t * 1.5 - w).rem_euclid(TAU) / TAU;
                let (x, y) = auf(w, r);
                l.punkt(x, y, 4.5, hell(b, 1.2 * (1.0 - seit).powi(3)));
            }
        }
        _ => {
            for i in 0..9 {
                let w = i as f32 / 9.0 * TAU + t * 0.4;
                let s = 0.4 + 0.6 * (0.5 + 0.5 * (t * 3.0 - i as f32 * 1.4).sin());
                l.strahl(auf(w, 21.0), auf(w + 0.12, 38.0), 2.6, hell(b, 0.8 * s), hell(b, 0.25 * s));
            }
        }
    }
    let puls = 0.75 + 0.25 * (t * 2.4).sin();
    l.punkt(m.0, m.1, 26.0, hell(a, 0.45 * puls));
    l.punkt(m.0, m.1, 7.0, hell([1.0; 3], 0.8 * puls));
}

// ---- Hologramm ----

fn globus(fl: &Flaeche) -> ((f32, f32), f32) {
    ((fl.w * 0.60, fl.h * 0.53), fl.h * 0.41)
}

pub fn hologramm(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let (m, r) = globus(&fl);
    geglaettet(fl.px, move |x, y| {
        let d = ((x - m.0).powi(2) + (y - m.1).powi(2)).sqrt() / r;
        let mut f = mix(c(0x070A1C), c(0x020308), (y / fl.h).powf(0.8));
        f = plus(f, c(0x2A3CFF), 0.10 * (-(d / 1.25).powi(2)).exp());
        f = plus(f, c(0xB02CFF), 0.09 * (-((x - fl.w * 0.98).powi(2) + (y - fl.h * 0.05).powi(2)).sqrt() / (fl.h * 0.45)).exp());
        f = plus(f, c(0x0BD0FF), 0.05 * (-((x - fl.w * 0.12).powi(2) + (y - fl.h).powi(2)).sqrt() / (fl.h * 0.40)).exp());
        // Lichtkegel des Projektors unter dem Globus
        let tief = (y - m.1) / (fl.h * 1.02 - m.1);
        if tief > 0.0 {
            let weit = r * 1.05 * (1.0 - tief) + 26.0;
            let q = ((x - m.0) / weit).abs();
            f = plus(f, c(0x2FB8FF), 0.16 * stufe(1.0, 0.55, q) * stufe(0.0, 0.25, tief) * (0.4 + 0.6 * tief));
        }
        // Atmosphäre: innen zum Rand hin heller, außen auslaufend
        f = if d < 1.0 { plus(mal(f, 0.45), c(0x2E8BFF), 0.012 + 0.10 * d.powi(4) + 0.42 * d.powi(16)) } else { plus(f, c(0x3AA0FF), 0.48 * (-(d - 1.0) * 19.0).exp()) };
        // Feines Messraster
        let punkt = |g: f32| ((x.rem_euclid(g) - g / 2.0).powi(2) + (y.rem_euclid(g) - g / 2.0).powi(2)).sqrt();
        f = plus(f, c(0x6C8CFF), 0.22 * stufe(1.1, 0.4, punkt(26.0)) * stufe(0.8, 1.5, d));
        f
    })
}

pub fn hologramm_maler(fl: &Flaeche) -> Maler {
    let fl = *fl;
    let (m, r) = globus(&fl);
    const N: usize = 5200;
    // Gleichmäßig verteilte Punkte; Land leuchtet, Wasser ist nur zu ahnen
    let punkte: Vec<([f32; 3], bool)> = (0..N).map(|i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / N as f32;
        let (s, k) = (i as f32 * 2.399_963).sin_cos();
        let q = (1.0 - y * y).sqrt();
        let p = [q * k, y, q * s];
        let n = |f: f32| rauschen(p[0] * f + 5.0, p[1] * f + 1.0) + rauschen(p[1] * f + 9.0, p[2] * f) + rauschen(p[2] * f + 2.0, p[0] * f + 3.0);
        (p, n(2.0) + 0.55 * n(4.3) > 0.10)
    }).collect();
    let staedte: Vec<[f32; 3]> = punkte.iter().filter(|p| p.1 && p.0[1].abs() < 0.75).map(|p| p.0).enumerate().filter(|(i, _)| i % 97 == 7).map(|(_, p)| p).collect();
    const BLAU: Licht = l(0x3BC8FF);
    const LILA: Licht = l(0xA25CFF);
    const PINK: Licht = l(0xFF4FD0);
    Box::new(move |l, t| {
        let (s, k) = (t * 0.22).sin_cos();
        let (ns, nk) = 0.38f32.sin_cos();
        // Drehen, neigen, auf das Fenster legen; das dritte ist die Tiefe
        let lage = |p: [f32; 3]| {
            let (x, z) = (p[0] * k + p[2] * s, p[2] * k - p[0] * s);
            (m.0 + r * x, m.1 - r * (p[1] * nk - z * ns), p[1] * ns + z * nk)
        };
        let ton = |y: f32| if y > 0.0 { misch(BLAU, LILA, y * 1.3) } else { misch(BLAU, l_blaugruen(), -y * 1.3) };
        // Gradnetz
        for i in 0..12 {
            let (ls, lk) = (i as f32 / 12.0 * TAU).sin_cos();
            l.zug(36, 0.8, |u| {
                let (bs, bk) = (PI * (u - 0.5)).sin_cos();
                let (x, y, z) = lage([bk * lk, bs, bk * ls]);
                ((x, y), hell(ton(bs), if z > 0.0 { 0.05 + 0.16 * z } else { 0.035 }))
            });
        }
        for i in 1..8 {
            let (bs, bk) = (PI * (i as f32 / 8.0 - 0.5)).sin_cos();
            l.zug(64, 0.8, |u| {
                let (ls, lk) = (u * TAU).sin_cos();
                let (x, y, z) = lage([bk * lk, bs, bk * ls]);
                ((x, y), hell(ton(bs), if z > 0.0 { 0.05 + 0.16 * z } else { 0.035 }))
            });
        }
        // Ein Abtaststreifen läuft auf und ab und lässt das Land aufleuchten
        let strich = (t * 0.55).sin() * 1.05;
        for (p, land) in &punkte {
            let (x, y, z) = lage(*p);
            let nah = 1.0 - ((p[1] - strich).abs() / 0.10).min(1.0);
            let a = match (land, z > 0.0) {
                (true, true) => 0.55 + 0.60 * z,
                (true, false) => 0.10,
                (false, true) => 0.05,
                _ => 0.0,
            };
            if a > 0.0 {
                let f = misch(ton(p[1]), [1.0; 3], 0.25 * z.max(0.0) + 0.5 * nah);
                l.punkt(x, y, if *land { 2.2 } else { 1.2 }, hell(f, a * (1.0 + 1.6 * nah * (z > 0.0) as i32 as f32)));
            }
        }
        let (bs, bk) = strich.clamp(-1.0, 1.0).asin().sin_cos();
        l.zug(80, 1.4, |u| {
            let (ls, lk) = (u * TAU).sin_cos();
            let (x, y, z) = lage([bk * 1.01 * lk, bs, bk * 1.01 * ls]);
            ((x, y), hell(BLAU, if z > 0.0 { 0.85 } else { 0.12 }))
        });
        // Verbindungen zwischen Städten
        for i in 0..staedte.len().min(26) / 2 {
            let (a, b) = (staedte[i * 2], staedte[(i * 2 + 5) % staedte.len()]);
            let kopf = (t * (0.24 + 0.16 * zufall(i, 3)) + zufall(i, 4)).rem_euclid(1.0) * 1.5;
            let farbe = if i % 3 == 0 { PINK } else { misch(BLAU, [1.0; 3], 0.4) };
            let nah = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            if nah < -0.6 {
                continue;
            }
            let ort = |u: f32| {
                let p = norm([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]);
                let hoch = 1.0 + 0.36 * (1.0 - nah).sqrt() * u * (1.0 - u) * 2.0;
                lage(p.map(|v| v * hoch))
            };
            l.zug(30, 1.3, |u| {
                let (x, y, z) = ort(u);
                let d = kopf - u;
                let a = 0.12 + if (0.0..0.5).contains(&d) { (1.0 - d * 2.0).powi(2) } else { 0.0 };
                ((x, y), hell(farbe, if z > 0.05 { a } else { 0.0 }))
            });
            for (p, seit) in [(a, kopf), (b, kopf - 1.0)] {
                let (x, y, z) = lage(p);
                if z > 0.05 && (0.0..0.5).contains(&seit) {
                    l.bogen((x, y), 3.0 + 34.0 * seit, 0.0, TAU, 1.0, hell(farbe, 0.8 * (1.0 - 2.0 * seit)));
                }
            }
        }
        // Umlaufbahnen mit Satelliten
        for (i, (weit, neigung, dreh, tempo, f)) in [(1.24, 1.18, 0.35, 0.16, BLAU), (1.42, 1.32, -0.42, -0.11, LILA), (1.66, 1.40, 0.12, 0.08, PINK)].into_iter().enumerate() {
            let ort = |w: f32| {
                let (s, k) = (w * TAU).sin_cos();
                let (y, z) = (s * f32::cos(neigung), s * f32::sin(neigung));
                let (ds, dk) = f32::sin_cos(dreh);
                (m.0 + r * weit * (k * dk - y * ds), m.1 + r * weit * (k * ds + y * dk), z)
            };
            l.zug(150, 1.2, |u| {
                let (x, y, z) = ort(u);
                let verdeckt = z < 0.0 && (x - m.0).powi(2) + (y - m.1).powi(2) < r * r;
                let hinter = if tempo > 0.0 { t * tempo - u } else { u - t * tempo }.rem_euclid(1.0);
                ((x, y), hell(f, if verdeckt { 0.03 } else { (0.16 + 0.95 * (1.0 - hinter).powi(9)) * (0.75 + 0.25 * z) }))
            });
            for n in 0..2 {
                let (x, y, z) = ort(t * tempo + n as f32 * 0.5 * (i % 2) as f32);
                if z > 0.0 || (x - m.0).powi(2) + (y - m.1).powi(2) > r * r {
                    l.punkt(x, y, 13.0, hell(f, 0.55));
                    l.punkt(x, y, 3.6, [1.0; 3]);
                }
            }
        }
        // Aufsteigende Datenpunkte
        for i in 0..110 {
            let tempo = 0.02 + 0.05 * zufall(i, 5);
            let y = (zufall(i, 6) - t * tempo).rem_euclid(1.0);
            let x = zufall(i, 7) * fl.w + 14.0 * (t * 0.4 + i as f32).sin();
            let a = 0.55 * (y * PI).sin() * (0.6 + 0.4 * (t * 2.0 + i as f32 * 2.1).sin());
            l.punkt(x, y * fl.h, 1.0 + 1.6 * zufall(i, 8), hell(if i % 4 == 0 { PINK } else { BLAU }, a));
        }
        instrument(l, &fl, t, BLAU, PINK, 0);
    })
}
fn l_blaugruen() -> Licht {
    l(0x2BFFC8)
}

// ---- Neo-City ----

/// Halbe Breite der Straße und Höhe des Auges
const STRASSE: f32 = 15.0;
const AUGE: f32 = 13.0;
fn flucht(fl: &Flaeche) -> ((f32, f32), f32) {
    ((fl.w * 0.60, fl.h * 0.56), fl.h * 0.78)
}

struct Haus {
    seite: f32,
    z: (f32, f32),
    x: f32,
    hoch: f32,
    n: i32,
}
struct Stadt {
    haeuser: Vec<Haus>,
    /// Größe eines Bildpunkts in einer Entfernung von 1
    fein: f32,
}
const NEON: [u32; 5] = [0x19E3FF, 0xFF2D9B, 0x8A4DFF, 0xFFB02E, 0x2BFFB0];

impl Stadt {
    fn neu(fein: f32) -> Stadt {
        let haeuser = (0..60).map(|i| {
            let (n, seite) = (i / 2, if i % 2 == 0 { -1.0 } else { 1.0 });
            let h = |k: i32| hash(i * 13 + 3, k * 7 + 1);
            let z0 = n as f32 * 13.0 + 7.0 + if i % 2 == 0 { 4.0 } else { 0.0 };
            Haus { seite, z: (z0, z0 + 10.5 + 1.5 * h(1)), x: STRASSE + 5.5 * h(2), hoch: 16.0 + 62.0 * h(3).powf(1.4) + if h(4) > 0.8 { 34.0 } else { 0.0 }, n: i }
        }).collect();
        Stadt { haeuser, fein }
    }

    fn dunst(&self, dx: f32, dy: f32) -> C {
        let hoch = stufe(-0.05, 0.75, dy);
        let f = mix(c(0x5A2C86), c(0x060818), hoch.powf(0.50));
        let f = plus(f, c(0x18B8FF), 0.22 * (-(dx * dx * 5.0 + dy * dy * 9.0)).exp());
        plus(f, c(0xFF9FE0), 0.42 * (-(dx * dx + dy * dy) * 90.0).exp())
    }

    /// Farbe in Blickrichtung (dx, dy, 1) von der Höhe `auge` aus.
    fn blick(&self, dx: f32, dy: f32, auge: f32) -> C {
        let (t, f) = self.treffer(dx, dy, auge);
        mix(self.dunst(dx, dy), f, (-t / 120.0).exp())
    }

    /// Entfernung und Farbe der nächsten Wand; unendlich weit ist der Himmel.
    fn treffer(&self, dx: f32, dy: f32, auge: f32) -> (f32, C) {
        let mut nah = (f32::MAX, [0.0; 3]);
        // Brücken quer über die Straße
        for (z, y, dick, ton) in [(74.0, 33.0, 2.6, 0x19E3FF), (128.0, 25.0, 2.2, 0xFF2D9B), (190.0, 41.0, 3.4, 0xFFB02E)] {
            let h = auge + dy * z - y;
            if (0.0..dick).contains(&h) && (dx * z).abs() < 24.0 {
                let fenster = stufe(0.30, 0.42, h / dick) * stufe(0.80, 0.68, h / dick) * if (dx * z * 1.4).rem_euclid(1.0) > 0.22 { 1.0 } else { 0.0 };
                nah = (z, plus(plus(c(0x0A0D1C), c(0xFFDCA8), 0.45 * fenster), c(ton), 1.3 * stufe(0.16, 0.05, h / dick)));
                break;
            }
        }
        for h in &self.haeuser {
            if h.z.0 > nah.0 {
                continue;
            }
            let mut treffer = |t: f32, u: f32, y: f32, vorn: bool, rand: f32| {
                if t < nah.0 && y > 0.0 && y < h.hoch {
                    nah = (t, self.wand(h, t, u, y, vorn, rand));
                }
            };
            if dx * h.seite > 1e-4 {
                let t = h.x / (dx * h.seite);
                if t > h.z.0 && t < h.z.1 {
                    treffer(t, t - h.z.0, auge + dy * t, false, (t - h.z.0).min(h.z.1 - t));
                }
            }
            let quer = dx * h.z.0 * h.seite;
            if quer > h.x && quer < h.x + 60.0 {
                treffer(h.z.0, quer - h.x, auge + dy * h.z.0, true, quer - h.x);
            }
        }
        nah
    }

    fn wand(&self, h: &Haus, t: f32, u: f32, y: f32, vorn: bool, rand: f32) -> C {
        let z = |k: i32| hash(h.n * 17 + 5, k * 11 + 2);
        let px = self.fein * t;
        let neon = c(NEON[(z(1) * 4.99) as usize]);
        // Von unten beleuchtet die Straße die Wände
        let unten = (-y / 11.0).exp();
        let mut f = plus(mal(c(0x1A2140), if vorn { 0.55 } else { 0.9 }), mix(c(0xFF3FA8), c(0x20C8FF), z(2)), 0.16 * unten);
        // Fenster: ganze Stockwerke haben eine gemeinsame Stimmung
        let (bx, by) = (0.55 + 0.75 * z(3), 0.95 + 0.55 * z(4));
        let (ix, iy) = ((u / bx).floor(), (y / by).floor());
        let (rx, ry) = (u / bx - ix, y / by - iy);
        let kante = |v: f32, w: f32, a: f32, b: f32| stufe(a - w, a + w, v) * stufe(b + w, b - w, v);
        let da = kante(rx, (px / bx).max(0.02), 0.16, 0.86) * kante(ry, (px / by).max(0.02), 0.30, 0.82);
        let an = hash(ix as i32 + h.n * 53 + vorn as i32 * 900, iy as i32 + 7);
        let stock = hash(iy as i32 * 3 + h.n, 77);
        let licht = if an > 0.95 - 0.60 * stock.powi(3) { 0.10 + 0.90 * hash(iy as i32, ix as i32 + h.n).powi(2) } else { 0.012 };
        // Paneele und senkrechte Rippen geben den Wänden Tiefe
        let rippe = (u / 3.1).fract();
        f = mal(f, 0.70 + 0.30 * hash((u / 3.1).floor() as i32 + h.n, (y / 6.0).floor() as i32) + 0.35 * kante(rippe, (px / 3.1).max(0.02), 0.0, 0.07));
        let klein = stufe(0.45, 1.1, px / bx);
        let ton = mix(mix(c(0xFFC078), c(0xBDEBFF), stufe(0.35, 0.5, z(5))), neon, 0.55 * stufe(0.72, 0.75, z(6)));
        if y > 4.5 && y < h.hoch - 1.5 {
            f = plus(f, ton, 0.95 * (da * licht * (1.0 - klein) + 0.07 * klein));
        } else if y <= 4.5 {
            // Schaufenster
            let laden = hash((u / 3.4).floor() as i32 + h.n * 7, 31);
            let s = kante((u / 3.4).fract(), (px / 3.4).max(0.02), 0.06, 0.94) * kante(y, px.max(0.05), 0.5, 3.6);
            f = plus(f, mix(c(NEON[(laden * 4.99) as usize]), c(0xFFF0E0), 0.35), 0.55 * s * laden * laden * (0.25 + 0.75 * stufe(0.4, 3.4, y)));
            f = plus(f, neon, 1.6 * kante(y, px.max(0.05), 4.0, 4.3));
        }
        // Leuchtende Gesimse und Kanten
        if z(7) > 0.45 {
            let band = 9.0 + 14.0 * z(8);
            let d = ((y + 3.0) / band).fract() * band;
            f = plus(f, neon, 1.4 * kante(d, px.max(0.04), 0.0, 0.26) + 0.10 * (-d / 1.6).exp());
        }
        if z(9) > 0.35 {
            f = plus(f, neon, 1.5 * stufe(0.20 + px, 0.16 - px * 0.5, rand) + 0.14 * (-rand / 1.2).exp());
        }
        f = plus(f, neon, 1.0 * kante(h.hoch - y, px.max(0.05), 0.0, 0.35));
        // Leuchtreklame mit Zeichen einer erfundenen Schrift
        if !vorn && z(10) > 0.30 {
            let (breit, hoch) = (2.4 + 1.6 * z(11), 9.0 + 9.0 * z(12));
            let (su, sv) = (u - 2.2, y - 7.0 - 8.0 * z(13));
            if (-0.3..breit + 0.3).contains(&su) && (-0.3..hoch + 0.3).contains(&sv) {
                let farbe = c(NEON[(z(14) * 4.99) as usize]);
                let rahmen = (su + 0.3).min(breit + 0.3 - su).min(sv + 0.3).min(hoch + 0.3 - sv);
                let zeichen = (sv / breit).floor();
                let (gx, gy) = ((su / breit * 6.0).floor() as i32, ((sv / breit - zeichen) * 6.0).floor() as i32);
                let strich = (1..5).contains(&gx) && (1..5).contains(&gy) && (hash(gx * 5 + h.n, gy / 2 * 3 + zeichen as i32 * 19) > 0.45 || hash(gx / 2 + h.n * 3, gy + zeichen as i32 * 23) > 0.62);
                f = plus(mal(farbe, 0.10), farbe, if rahmen < 0.22 { 1.6 } else if strich { 1.5 } else { 0.10 });
                if strich {
                    f = plus(f, [1.0; 3], 0.45);
                }
            } else {
                let d = ((-su).max(su - breit).max(0.0).powi(2) + (-sv).max(sv - hoch).max(0.0).powi(2)).sqrt();
                f = plus(f, c(NEON[(z(14) * 4.99) as usize]), 0.22 * (-d / 1.3).exp());
            }
        }
        f
    }
}

pub fn neocity(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let (v, weite) = flucht(&fl);
    let stadt = Stadt::neu(fl.px / weite);
    geglaettet(fl.px, move |x, y| {
        let (dx, dy) = ((x - v.0) / weite, (v.1 - y) / weite);
        let (tw, wand) = stadt.treffer(dx, dy, AUGE);
        let t = AUGE / (-dy).max(1e-4);
        let f = if t > tw.min(900.0) {
            mix(stadt.dunst(dx, dy), wand, (-tw / 120.0).exp())
        } else {
            // Nasse Straße: spiegelt die Stadt, senkrecht verwischt
            let (px, pz) = (dx * t, t);
            let rau = rauschen(px * 0.9, pz * 0.35);
            let mut s = [0.0; 3];
            for i in 0..5 {
                let w = (i as f32 - 2.0) * 0.030 + 0.005 * rau;
                s = plus(s, stadt.blick(dx + 0.0016 * rauschen(px * 0.5 + i as f32, pz * 1.2), -dy * (1.0 + w * 6.0), -AUGE), 0.2);
            }
            let nass = 0.26 + 0.42 * stufe(-0.25, 0.45, rauschen(px * 0.22 + 4.0, pz * 0.10));
            let mut f = plus(c(0x05070F), s, nass);
            let klar = (-pz / 90.0).exp();
            for (m, ton, strich) in [(-STRASSE + 1.6, 0x19E3FF, false), (STRASSE - 1.6, 0xFF2D9B, false), (0.0, 0xDDEBFF, true)] {
                if !strich || (pz * 0.16).fract() < 0.45 {
                    let d = (px - m).abs();
                    f = plus(f, c(ton), klar * (1.3 * stufe(0.16, 0.08, d) + 0.16 * (-d / 0.7).exp()));
                }
            }
            mix(stadt.dunst(dx, 0.0), f, (-pz / 120.0).exp())
        };
        // Die Mitte liegt hinter den Karten, deshalb nach oben und zur Navigation hin ruhiger
        mal(f, (0.62 + 0.38 * stufe(0.0, 0.30, y / fl.h)) * (0.36 + 0.64 * stufe(120.0, 260.0, x)))
    })
}

pub fn neocity_maler(fl: &Flaeche) -> Maler {
    let fl = *fl;
    let (v, weite) = flucht(&fl);
    const CYAN: Licht = l(0x4FE0FF);
    const PINK: Licht = l(0xFF3FA4);
    let auf = move |x: f32, y: f32, z: f32| (v.0 + weite * x / z, v.1 - weite * (y - AUGE) / z);
    Box::new(move |l, t| {
        // Schwebeverkehr in mehreren Ebenen: links kommen Scheinwerfer entgegen, rechts ziehen Rücklichter davon
        for i in 0..150 {
            let h = |k: usize| zufall(i, k);
            let entgegen = i % 2 == 0;
            let ebene = [0.9, 0.9, 9.0, 17.0, 22.0, 29.0][(h(1) * 5.99) as usize];
            let x = (2.5 + 8.5 * h(2)) * if entgegen { -1.0 } else { 1.0 };
            let y = ebene + if ebene > 2.0 { 2.4 * h(3) } else { 0.0 };
            const WEIT: f32 = 230.0;
            let weg = (h(4) * WEIT + t * (26.0 + 30.0 * h(5))).rem_euclid(WEIT);
            let z = 5.0 + if entgegen { WEIT - weg } else { weg };
            let schweif = if entgegen { 2.0 + z * 0.05 } else { 3.0 + z * 0.07 };
            let kraft = 0.85 * (-z / 70.0).exp() * stufe(5.0, 12.0, z) * stufe(235.0, 200.0, z);
            let f = if entgegen { misch(crate::cyber::l(0xFFE2B8), CYAN, (h(6) > 0.6) as i32 as f32) } else { misch(crate::cyber::l(0xFF3A3A), PINK, (h(6) > 0.5) as i32 as f32) };
            let dick = (0.13 * weite / z).clamp(0.6, 3.6);
            // Kopf ist die uns zugewandte Seite in Fahrtrichtung, der Schweif zieht hinterher
            let ende = if entgegen { z + schweif } else { (z - schweif).max(4.0) };
            for s in [-0.55, 0.55] {
                l.strahl(auf(x + s, y, z), auf(x + s, y, ende), dick, hell(f, kraft), hell(f, 0.0));
                let (px, py) = auf(x + s, y, z);
                l.punkt(px, py, dick * 1.5, hell(misch(f, [1.0; 3], 0.5), kraft));
                if ebene < 2.0 {
                    l.linie(auf(x + s, -y * 1.5, z), auf(x + s, -y * 1.5 - 2.2, z), dick * 3.0, true, hell(f, kraft * 0.45), hell(f, 0.0));
                }
            }
        }
        // Schwebendes Hologramm über der Straße
        let (phi, z, hoch) = (1.618_034f32, 44.0, 27.0 + 0.7 * (t * 0.9).sin());
        let ecken: Vec<[f32; 3]> = [(0.0, 1.0, phi), (1.0, phi, 0.0), (phi, 0.0, 1.0)].iter().flat_map(|&(a, b, c)| [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(s, u)| {
            if a == 0.0 { [0.0, s * b, u * c] } else if b == 0.0 { [s * a, 0.0, u * c] } else { [s * a, u * b, 0.0] }
        })).collect();
        let (s, k) = (t * 0.7).sin_cos();
        let (s2, k2) = (t * 0.31).sin_cos();
        let raum = |p: &[f32; 3]| {
            let (x, zz) = (p[0] * k + p[2] * s, p[2] * k - p[0] * s);
            let (y, zz) = (p[1] * k2 + zz * s2, zz * k2 - p[1] * s2);
            (auf(3.1 * x, hoch + 3.1 * y, z + 3.1 * zz), zz)
        };
        let flackern = 0.80 + 0.20 * (hash((t * 14.0) as i32, 5) > 0.12) as i32 as f32;
        for i in 0..ecken.len() {
            for j in 0..i {
                let d: f32 = (0..3).map(|n| (ecken[i][n] - ecken[j][n]).powi(2)).sum();
                if (d - 4.0).abs() < 0.1 {
                    let ((a, za), (b, zb)) = (raum(&ecken[i]), raum(&ecken[j]));
                    let f = |z: f32| hell(misch(CYAN, PINK, 0.5 + 0.35 * z), flackern * (0.55 - 0.22 * z));
                    l.strahl(a, b, 1.4, f(za), f(zb));
                }
            }
        }
        let (mx, my) = auf(0.0, hoch, z);
        l.punkt(mx, my, 95.0, hell(crate::cyber::l(0x7A5CFF), 0.30 * flackern));
        // Suchscheinwerfer
        for (i, x) in [-46.0, 52.0].into_iter().enumerate() {
            let w = 0.35 * (t * 0.28 + i as f32 * 2.0).sin() + if i == 0 { 0.25 } else { -0.25 };
            let a = auf(x, 30.0, 170.0);
            l.linie(a, (a.0 + fl.h * 0.9 * w, a.1 - fl.h * 0.75), 34.0, true, hell(CYAN, 0.20), hell(CYAN, 0.02));
        }
        // Regen
        for i in 0..150 {
            let nah = 0.4 + 0.6 * zufall(i, 21);
            let y = (zufall(i, 22) + t * (0.9 + 0.8 * nah)).rem_euclid(1.15) * fl.h - 40.0;
            let x = zufall(i, 23) * (fl.w + 60.0) - y * 0.06;
            let f = hell(crate::cyber::l(0xA8CCFF), 0.20 * nah);
            l.linie((x, y), (x - 2.4 * nah, y + 38.0 * nah), 1.0, false, hell(f, 0.0), f);
        }
        instrument(l, &fl, t, CYAN, PINK, 1);
    })
}

// ---- Reaktor ----

const ECKEN: f32 = 12.0;
fn kern(fl: &Flaeche) -> ((f32, f32), f32) {
    ((fl.w * 0.60, fl.h * 0.53), fl.h * 0.62)
}
/// Tiefe im zwölfeckigen Schacht, Lage quer auf der Wand (-0,5 bis 0,5) und Nummer der Wand
fn schacht(dx: f32, dy: f32, r: f32) -> (f32, f32, i32) {
    let w = dy.atan2(dx) / TAU * ECKEN;
    let n = w.floor();
    let q = (w - n - 0.5) * TAU / ECKEN;
    let d = (dx * dx + dy * dy).sqrt() * q.cos() / (PI / ECKEN).cos();
    (r / d.max(0.01), q.tan() / (2.0 * (PI / ECKEN).tan()), n.rem_euclid(ECKEN) as i32)
}

pub fn reaktor(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let (m, r) = kern(&fl);
    geglaettet(fl.px, move |x, y| {
        let (dx, dy) = (x - m.0, y - m.1);
        let fern = (dx * dx + dy * dy).sqrt() / r;
        let (z, q, n) = schacht(dx, dy, r);
        let reihe = z * 1.55;
        // Wie viele Reihen auf einen Bildpunkt kommen: weit hinten verschwimmt die Struktur
        let dicht = reihe / (fern * r) * fl.px;
        let klar = stufe(0.30, 0.05, dicht);
        let (i, v) = (reihe.floor() as i32, reihe.fract());
        let zufall = hash(n * 7 + 1, i * 13 + 4);
        let kraft = (-(fern / 0.62).powi(2)).exp();
        let glut = mix(c(0x0B5CFF), c(0x5CF6FF), stufe(0.10, 0.85, kraft));
        // Wände: jede Platte liegt etwas anders und fängt das Licht von innen
        let breit = 2.0 * (PI / ECKEN).tan() * fern * r;
        let kante = ((0.5 - q.abs()) * breit).max(0.0);
        let seite = 0.55 + 0.45 * ((n as f32 + 0.5) / ECKEN * TAU + 0.9).sin();
        // Feine Bleche in jeder Platte
        let (bi, bv) = ((q * 9.0 + 40.0).floor(), (v * 4.0).floor());
        let blech = hash(bi as i32 + n * 31, bv as i32 + i * 57);
        let naht = stufe(0.05, 0.02, (q * 9.0 + 40.0).fract()).max(stufe(0.08, 0.03, (v * 4.0).fract()));
        let mut f = mal([0.36, 0.58, 1.0], (0.006 + 0.016 * zufall * klar + 0.012 * blech * klar) * (0.30 + seite) * (0.7 + 0.5 * fern) * (1.0 - 0.6 * naht * klar));
        if blech > 0.965 {
            let (a, b) = ((q * 9.0 + 40.0).fract() - 0.5, (v * 4.0).fract() - 0.5);
            f = plus(f, if zufall > 0.5 { c(0xFF7A1F) } else { c(0x39D8FF) }, 0.8 * klar * stufe(0.16, 0.10, a.abs()) * stufe(0.12, 0.06, b.abs()));
        }
        f = plus(f, glut, (0.05 + 0.10 * zufall) * kraft);
        // Vertiefte Fugen, Licht auf der dem Kern zugewandten Kante
        let fuge = stufe(0.045, 0.02, v.min(1.0 - v)).max(stufe(2.4, 1.0, (q.abs() * breit - breit * 0.21).abs()) * (i % 2 == 0) as i32 as f32);
        f = mal(f, 1.0 - 0.85 * fuge * klar);
        f = plus(f, glut, klar * 0.55 * kraft.max(0.10) * stufe(0.09, 0.05, v) * stufe(0.03, 0.05, v));
        // Spanten: kräftige Ringe mit Lichtband
        if i % 3 == 0 {
            let s = stufe(0.30, 0.34, v) * stufe(0.72, 0.68, v);
            f = mix(f, plus(mal([0.55, 0.70, 0.95], 0.03 + 0.05 * seite), glut, 0.16 * kraft), s * klar);
            let band = stufe(0.47, 0.49, v) * stufe(0.55, 0.53, v) * stufe(0.40, 0.36, q.abs());
            f = plus(f, if i % 2 == 0 { c(0xFF7A1F) } else { c(0x39D8FF) }, 1.1 * band * klar);
        } else if zufall > 0.72 && q.abs() < 0.26 {
            // Lüftungsschlitze
            let s = stufe(0.22, 0.25, v) * stufe(0.80, 0.77, v);
            f = mal(f, 1.0 - 0.7 * s * klar * stufe(0.35, 0.5, ((q * 14.0).fract() - 0.5).abs() * 2.0));
        }
        // Energieleitungen in den Ecken
        let leitung = (0.35 + 1.1 * kraft) * (1.0 - 0.3 * stufe(0.8, 1.6, fern));
        f = plus(f, glut, leitung * (0.8 * stufe(2.2, 1.0, kante) + 0.13 * (-kante / 7.0).exp()));
        // Der Kern selbst
        f = plus(f, c(0x39B8FF), 0.60 * (-(fern / 0.20).powi(2)).exp() + 0.16 * (-(fern / 0.48).powi(2)).exp());
        f = plus(f, [0.7, 0.95, 1.0], 0.55 * (-(fern / 0.06).powi(2)).exp());
        mal(f, 0.70 + 0.30 * stufe(0.0, 230.0, x))
    })
}

pub fn reaktor_maler(fl: &Flaeche) -> Maler {
    let fl = *fl;
    let (m, r) = kern(&fl);
    const EIS: Licht = l(0x5CEBFF);
    const BLAU: Licht = l(0x2A7BFF);
    const GLUT: Licht = l(0xFF8A2B);
    // Punkt auf der Wand: Winkel in Ecken, Tiefe
    let auf = move |w: f32, z: f32| {
        let (s, k) = (w / ECKEN * TAU).sin_cos();
        let d = r / (z * (PI / ECKEN).cos());
        (m.0 + d * k, m.1 + d * s)
    };
    Box::new(move |l, t| {
        // Lichtringe schießen durch den Schacht auf uns zu
        for i in 0..7 {
            let u = (t * 0.34 + i as f32 / 7.0).rem_euclid(1.0);
            let z = 9.0 * (1.0 - u).powf(1.6) + 0.45;
            let a = stufe(0.0, 0.25, u) * stufe(1.0, 0.80, u);
            let f = hell(if i % 3 == 0 { GLUT } else { EIS }, 0.80 * a);
            for e in 0..ECKEN as i32 {
                l.linie(auf(e as f32, z), auf(e as f32 + 1.0, z), 11.0, true, hell(f, 0.30), hell(f, 0.30));
                l.linie(auf(e as f32, z), auf(e as f32 + 1.0, z), (0.8 + 1.4 / z).min(2.6), false, f, f);
            }
        }
        // Energiestöße in den Leitungen
        for e in 0..ECKEN as usize {
            for n in 0..2 {
                let u = (t * (0.42 + 0.22 * zufall(e, n)) + zufall(e, n + 7)).rem_euclid(1.0);
                let z = |u: f32| 8.0 * (1.0 - u.clamp(0.0, 1.0)).powf(1.5) + 0.42;
                l.strahl(auf(e as f32, z(u - 0.13)), auf(e as f32, z(u)), 2.6, hell(BLAU, 0.0), hell(EIS, 1.0 - 0.5 * u));
                let (x, y) = auf(e as f32, z(u));
                l.punkt(x, y, 5.0 + 12.0 * u, hell(EIS, 0.9));
            }
        }
        // Funken fliegen aus dem Kern
        for i in 0..150 {
            let u = (t * (0.20 + 0.35 * zufall(i, 3)) + zufall(i, 4)).rem_euclid(1.0);
            let w = zufall(i, 5) * TAU + 0.5 * t * 0.12;
            let ort = |u: f32| {
                let d = r * (0.05 + 1.5 * u * u);
                (m.0 + d * (w + u * 0.9).cos(), m.1 + d * (w + u * 0.9).sin())
            };
            let f = hell(if i % 4 == 0 { GLUT } else { EIS }, stufe(0.0, 0.1, u) * (1.0 - u) * 0.95);
            l.linie(ort((u - 0.035).max(0.0)), ort(u), 1.0 + 1.3 * u, false, hell(f, 0.0), f);
        }
        // Gegenläufige Ringe um den Kern
        for (radius, stuecke, laenge, tempo, breite, f) in [(0.150, 3, 0.70, 0.9, 3.4, EIS), (0.185, 24, 0.45, -0.35, 5.0, BLAU), (0.225, 2, 0.62, -1.3, 1.8, GLUT), (0.262, 5, 0.55, 0.55, 2.6, EIS), (0.300, 48, 0.30, 0.22, 6.0, BLAU), (0.338, 1, 0.80, -0.5, 1.4, EIS)] {
            let weit = TAU / stuecke as f32;
            for i in 0..stuecke {
                let von = t * tempo + i as f32 * weit;
                l.bogen(m, r * radius, von, von + weit * laenge, breite, hell(f, 0.62));
            }
        }
        // Blitze zwischen Kern und Wand, alle paar Augenblicke an anderer Stelle
        for n in 0..3 {
            let takt = (t * 9.0 + n as f32 * 3.7) as i32;
            if hash(takt / 5, n * 9 + 2) < 0.45 {
                continue;
            }
            let w = hash(takt / 5, n + 40) * TAU;
            let weit = 0.55 + 0.5 * hash(takt / 5, n + 60);
            let mut alt = (m.0 + r * 0.10 * w.cos(), m.1 + r * 0.10 * w.sin());
            let a = 0.55 + 0.45 * hash(takt, n);
            for i in 1..=14 {
                let u = i as f32 / 14.0;
                let versatz = 0.16 * (hash(takt * 31 + i, n * 5) - 0.5) * (u * PI).sin().sqrt().max(0.0) + 0.10 * (hash(takt / 5, i / 4 + 9 * n) - 0.5);
                let d = r * (0.10 + (weit - 0.10) * u);
                let neu = (m.0 + d * (w + versatz).cos(), m.1 + d * (w + versatz).sin());
                l.strahl(alt, neu, 1.7, hell([0.75, 0.95, 1.0], a), hell([0.75, 0.95, 1.0], a));
                if hash(takt * 7 + i, n) > 0.80 {
                    let zweig = w + versatz + 0.20 * (hash(takt + i, 3) - 0.5);
                    l.linie(neu, (m.0 + d * 1.18 * zweig.cos(), m.1 + d * 1.18 * zweig.sin()), 1.1, false, hell(EIS, a * 0.7), hell(EIS, 0.0));
                }
                alt = neu;
            }
            l.punkt(alt.0, alt.1, 30.0, hell(EIS, 0.6 * a));
        }
        let puls = 0.5 + 0.5 * (t * 2.2).sin();
        l.punkt(m.0, m.1, r * (0.26 + 0.05 * puls), hell(BLAU, 0.22 + 0.16 * puls));
        l.punkt(m.0, m.1, r * 0.085, hell([0.70, 0.95, 1.0], 0.35 + 0.35 * puls));
        instrument(l, &fl, t, EIS, GLUT, 2);
    })
}

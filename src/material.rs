//! Materialien und Szenen der Skins. Gerechnet wird mit linearem Licht: jede Fläche hat eine Neigung und spiegelt ein
//! Fotostudio mit einer großen Lichtwanne oben links und einem schmalen Streifen rechts. Beschläge wie Ringe, Ketten
//! und Ösen sind echte räumliche Körper, die Strahl für Strahl verfolgt werden.

use crate::skins::NAV;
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
fn mix(a: C, b: C, x: f32) -> C {
    let x = x.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * x, a[1] + (b[1] - a[1]) * x, a[2] + (b[2] - a[2]) * x]
}
fn mal(a: C, x: f32) -> C {
    [a[0] * x, a[1] * x, a[2] * x]
}
fn plus(a: C, b: C, x: f32) -> C {
    [a[0] + b[0] * x, a[1] + b[1] * x, a[2] + b[2] * x]
}
fn grau(v: f32) -> C {
    [v, v, v]
}
fn stufe(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: V) -> V {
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
fn rauschen(x: f32, y: f32) -> f32 {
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
/// Abstände zum nächsten und übernächsten Punkt eines unregelmäßigen Rasters.
fn zellen(x: f32, y: f32) -> (f32, f32) {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (mut a, mut b) = (9.0f32, 9.0f32);
    for (i, j) in (-1..=1).flat_map(|j| (-1..=1).map(move |i| (i, j))) {
        let (zx, zy) = (ix + i, iy + j);
        let (dx, dy) = (zx as f32 + hash(zx, zy) - x, zy as f32 + hash(zy + 71, zx - 37) - y);
        let d = dx * dx + dy * dy;
        if d < a {
            (b, a) = (a, d);
        } else if d < b {
            b = d;
        }
    }
    (a.sqrt(), b.sqrt())
}

// ---- Licht ----

/// Normale einer Höhenfläche.
fn normale(h: &impl Fn(f32, f32) -> f32, x: f32, y: f32, e: f32) -> V {
    let m = h(x, y);
    norm([(m - h(x + e, y)) / e, (m - h(x, y + e)) / e, 1.0])
}
fn spiegelung(n: V) -> V {
    [2.0 * n[2] * n[0], 2.0 * n[2] * n[1], 2.0 * n[2] * n[2] - 1.0]
}
fn fenster(v: f32, a: f32, b: f32, w: f32) -> f32 {
    stufe(a - w, a + w, v) * (1.0 - stufe(b - w, b + w, v))
}
/// Was eine spiegelnde Fläche in Richtung `r` sieht. `weich` = Rauheit.
fn studio(r: V, weich: f32) -> f32 {
    3.4 * fenster(r[0], -0.86, -0.12, weich) * fenster(r[1], -0.97, -0.42, weich) + 1.3 * fenster(r[0], 0.62, 0.78, weich * 0.7) * fenster(r[1], -0.75, 0.55, weich)
}
fn fresnel(n: V, f0: f32) -> f32 {
    f0 + (1.0 - f0) * (1.0 - n[2].clamp(0.0, 1.0)).powi(5)
}
/// Poliertes Metall: Lichtwannen, heller Himmel, dunkler Boden.
fn metall(n: V, farbe: C) -> C {
    let r = spiegelung(n);
    let himmel = 0.03 + 0.42 * stufe(-0.1, 0.95, -r[1]) + 0.10 * stufe(0.35, 1.0, r[1]);
    let g = himmel + 0.62 * studio(r, 0.09);
    let kante = fresnel(n, 0.0) * 0.35;
    [farbe[0] * g + kante * g, farbe[1] * g + kante * g, farbe[2] * g + kante * g]
}
const STAHL: C = [0.80, 0.83, 0.88];
const GOLD: C = [1.0, 0.68, 0.30];

/// Mattes Leder: weiches Streulicht und breiter Glanz.
fn matt(n: V, farbe: C, glanz: f32) -> C {
    let hell = 0.14 + 0.86 * dot(n, LICHT).max(0.0);
    let s = studio(spiegelung(n), 0.42) * (0.35 + fresnel(n, 0.0));
    plus(mal(farbe, hell), [1.0, 0.95, 0.92], s * glanz)
}
fn vignette(f: C, x: f32, y: f32, fl: &Flaeche, mitte: (f32, f32), staerke: f32) -> C {
    let (u, v) = (x / fl.w - mitte.0, (y / fl.h - mitte.1) * 0.8);
    mal(f, (-(u * u + v * v) * staerke).exp())
}
/// Glatter Metalldraht quer zur Entfernung `d`, mit Schatten auf dem Grund.
fn draht(grund: C, d: f32, radius: f32, laengs_x: bool, farbe: C, px: f32) -> C {
    let f = mal(grund, 1.0 - 0.65 * stufe(radius * 4.5, radius, (d - radius * 0.8).abs()));
    let a = ((radius - d.abs()) / px + 0.5).clamp(0.0, 1.0);
    if a <= 0.0 {
        return f;
    }
    let q = (d / radius).clamp(-0.97, 0.97);
    let z = (1.0 - q * q).sqrt();
    mix(f, metall(if laengs_x { [0.0, q, z] } else { [q, -0.25, z * 0.96] }, farbe), a)
}

// ---- Räumliche Körper ----

type Koerper = (f32, u8);

fn naeher(a: Koerper, b: Koerper) -> Koerper {
    if b.0 < a.0 { b } else { a }
}
fn kapsel(p: V, a: V, b: V, r: f32) -> f32 {
    let (pa, ba) = (plus(p, a, -1.0), plus(b, a, -1.0));
    let t = (dot(pa, ba) / dot(ba, ba)).clamp(0.0, 1.0);
    let d = plus(pa, ba, -t);
    dot(d, d).sqrt() - r
}
/// Liegender Ring um den Ursprung.
fn reif(p: V, radius: f32, dicke: f32) -> f32 {
    lang(lang(p[0], p[1]) - radius, p[2]) - dicke
}
fn quader(p: V, halb: V, rund: f32) -> f32 {
    let q = [p[0].abs() - halb[0] + rund, p[1].abs() - halb[1] + rund, p[2].abs() - halb[2] + rund];
    let a = [q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)];
    dot(a, a).sqrt() + q[0].max(q[1]).max(q[2]).min(0.0) - rund
}
/// Kettenglied entlang der y-Achse, um diese gedreht.
fn glied(p: V, winkel: (f32, f32), laenge: f32, radius: f32, dicke: f32) -> f32 {
    let q = [p[0] * winkel.0 + p[2] * winkel.1, (p[1].abs() - laenge).max(0.0), p[2] * winkel.0 - p[0] * winkel.1];
    reif(q, radius, dicke)
}

/// Legt Körper über den Grund: mit Schatten, Umgebungsverdunkelung und geglätteten Kanten.
fn auflegen(grund: C, x: f32, y: f32, px: f32, koerper: &impl Fn(V) -> Koerper, stoff: &impl Fn(u8, V, V) -> C) -> C {
    const OBEN: f32 = 30.0;
    let nah = koerper([x, y, 6.0]).0;
    if nah > 34.0 {
        return grund;
    }
    // Weicher Schatten in Richtung der Lichtwanne
    let (mut licht, mut t) = (1.0f32, 1.0);
    for _ in 0..22 {
        let d = koerper([x + LICHT[0] * t, y + LICHT[1] * t, LICHT[2] * t]).0;
        licht = licht.min(0.5 + 0.5 * d / (0.16 * t));
        if licht <= 0.0 || t > 60.0 {
            break;
        }
        t += d.max(0.8);
    }
    let licht = stufe(0.0, 1.0, licht);
    let offen = 0.5 * (koerper([x, y, 3.0]).0 / 3.0).clamp(0.0, 1.0) + 0.5 * (koerper([x, y, 12.0]).0 / 12.0).clamp(0.0, 1.0);
    let boden = mal(grund, (0.20 + 0.80 * licht) * (0.30 + 0.70 * offen));
    if nah > 20.0 {
        return boden;
    }
    let mut summe = [0.0; 3];
    for (dx, dy) in [(-0.125, -0.375), (0.375, -0.125), (0.125, 0.375), (-0.375, 0.125)] {
        let (sx, sy, mut z) = (x + dx * px, y + dy * px, OBEN);
        let mut farbe = boden;
        for _ in 0..48 {
            let (d, m) = koerper([sx, sy, z]);
            if d < 0.04 {
                let p = [sx, sy, z];
                const E: f32 = 0.06;
                let g = [koerper([sx + E, sy, z]).0 - koerper([sx - E, sy, z]).0, koerper([sx, sy + E, z]).0 - koerper([sx, sy - E, z]).0, koerper([sx, sy, z + E]).0 - koerper([sx, sy, z - E]).0];
                let n = norm([g[0], g[1], g[2].max(0.0)]);
                let ao = (koerper(plus(p, n, 3.0)).0 / 3.0).clamp(0.0, 1.0);
                farbe = mal(stoff(m, p, n), 0.25 + 0.75 * ao);
                break;
            }
            z -= d * 0.9;
            if z < 0.0 {
                break;
            }
        }
        summe = plus(summe, farbe, 0.25);
    }
    summe
}

/// Narbung von echtem Leder als Höhe.
fn narbung(x: f32, y: f32, groesse: f32) -> f32 {
    let (u, v) = (x + 3.0 * rauschen(x / 19.0, y / 19.0), y + 3.0 * rauschen(x / 19.0 + 40.0, y / 19.0));
    let (a, b) = zellen(u / groesse, v / groesse);
    stufe(0.0, 0.55, b - a) * 0.55 + 0.35 * rauschen(x / 7.0, y / 7.0)
}

/// Sattlernaht: schräge Stiche mit Garnrundung in einer eingedrückten Rille.
fn sattlernaht(grund: C, quer: f32, laengs: f32, garn: C, px: f32) -> C {
    if quer.abs() > 4.0 {
        return grund;
    }
    let f = mal(grund, 1.0 - 0.55 * stufe(3.2, 0.4, quer.abs()));
    const L: f32 = 8.5;
    let s = laengs.rem_euclid(L) - L / 2.0;
    let q = quer + s * 0.12;
    let d = lang((s.abs() - 2.4).max(0.0), q);
    let a = ((1.15 - d) / px + 0.5).clamp(0.0, 1.0);
    let rund = (1.0 - (q / 1.25).powi(2)).max(0.0).sqrt();
    let faser = 0.88 + 0.12 * ((s * 2.6 + q * 2.0).sin());
    mix(f, mal(garn, (0.25 + 0.95 * rund * (0.7 - 0.3 * q)) * faser), a)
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

pub fn leder(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let mitte = (NAV / 2.0, (FREI + (fl.h - FREI) * 0.40).max(FREI + 92.0));
    const RING: f32 = 27.0;
    // Drei Riemen an einem Ring, unten hängt eine Kette
    let riemen: [(f32, f32); 2] = [(-0.80, -0.60), (0.80, -0.60)];
    let glieder: Vec<(f32, (f32, f32))> = (0..40).map(|i| (mitte.1 + RING + 8.0 + i as f32 * 17.4, (if i % 2 == 0 { -0.96f32 } else { 0.62 }).sin_cos())).map(|(y, (s, c))| (y, (c, s))).collect();
    Box::new(move |x, y| {
        let haut = |x: f32, y: f32, groesse: f32| normale(&|x, y| narbung(x, y, groesse) * 0.8 + 5.0 * rauschen(x / 170.0, y / 140.0), x, y, 0.7);
        let nav = x < NAV;
        let mut f = matt(haut(x, y, if nav { 3.6 } else { 5.2 }), if nav { c(0x1B1614) } else { c(0x2A221F) }, 0.030);
        f = vignette(f, x, y, &fl, (0.42, 0.06), 1.5);
        // Kante des vorderen Lederstücks mit Naht
        f = mal(f, 1.0 - 0.75 * stufe(9.0, 0.0, x - NAV) * stufe(-0.5, 0.5, x - NAV));
        f = plus(f, [1.0, 0.92, 0.88], 0.05 * stufe(1.4, 0.0, (x - NAV + 1.2).abs()));
        f = sattlernaht(f, x - NAV + 8.0, y, c(0x9C1F2C), fl.px);
        if !nav || y < FREI - 30.0 {
            return f;
        }
        let koerper = |p: V| -> Koerper {
            let q = [p[0] - mitte.0, p[1] - mitte.1, p[2]];
            let mut k = (reif([q[0], q[1], q[2] - 7.0], RING, 4.0), 0);
            for (i, d) in riemen.iter().enumerate() {
                let (l, s) = (q[0] * d.0 + q[1] * d.1, q[1] * d.0 - q[0] * d.1);
                // Der Riemen steigt über den Ring und endet dahinter in einer Schlaufe
                let hoch = 2.2 + 9.5 * stufe(RING + 24.0, RING + 3.0, l);
                k = naeher(k, (quader([l - RING + 4.0 - 150.0, s, q[2] - hoch], [150.0, 12.5, 2.2], 1.6) * 0.8, 1 + i as u8));
                let (nx, ny) = (l - RING - 30.0, s);
                k = naeher(k, (((nx * nx + ny * ny) / 25.0 + (q[2] - 4.0).powi(2) / 9.0).sqrt() * 3.0 - 3.0, 0));
            }
            let i = ((p[1] - glieder[0].0) / 17.4).round().max(0.0) as usize;
            for g in &glieder[i.saturating_sub(1)..(i + 2).min(glieder.len())] {
                k = naeher(k, (glied([q[0], p[1] - g.0, q[2] - 8.0], g.1, 5.0, 5.8, 2.1), 0));
            }
            k
        };
        let stoff = |m: u8, p: V, n: V| -> C {
            if m == 0 {
                return metall(n, STAHL);
            }
            let d = riemen[m as usize - 1];
            let (l, s) = ((p[0] - mitte.0) * d.0 + (p[1] - mitte.1) * d.1, (p[1] - mitte.1) * d.0 - (p[0] - mitte.0) * d.1);
            let g = haut(p[0] + 300.0, p[1], 3.0);
            let f = matt(norm([n[0] + g[0], n[1] + g[1], n[2]]), c(0x2B2421), 0.055);
            sattlernaht(f, s.abs() - 9.0, l, c(0x9C1F2C), fl.px)
        };
        auflegen(f, x, y, fl.px, &koerper, &stoff)
    })
}

pub fn domina(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let oben = FREI + 18.0;
    // Die Schnürung öffnet sich nach unten
    let spalt = move |y: f32| 3.0 + 19.0 * stufe(oben, oben + 420.0, y).sqrt();
    const REIHE: f32 = 27.0;
    Box::new(move |x, y| {
        if x >= NAV {
            const S: f32 = 58.0;
            let polster = |x: f32, y: f32| {
                let (u, v) = (x / S + y / (S * 1.45), x / S - y / (S * 1.45));
                let (a, b) = (((u - u.round()) * PI).cos(), ((v - v.round()) * PI).cos());
                let (a, b) = (1.0 - (1.0 - a.abs()).powi(2), 1.0 - (1.0 - b.abs()).powi(2));
                13.0 * (a * b).max(0.0).powf(0.62) + 0.22 * narbung(x, y, 3.4)
            };
            let n = normale(&|x, y| polster(x + S / 2.0, y), x, y, 0.8);
            let mut f = matt(n, c(0x4A0B1C), 0.030);
            // Kleine Goldnieten auf den Kreuzungen
            let (u, v) = ((x - NAV) / S + y / (S * 1.45), (x - NAV) / S - y / (S * 1.45));
            let (u, v) = (u - NAV / S * 0.0, v);
            let (ku, kv) = ((u - 0.5).round() + 0.5, (v - 0.5).round() + 0.5);
            let _ = (ku, kv);
            let (gu, gv) = ((x + S / 2.0) / S + y / (S * 1.45), (x + S / 2.0) / S - y / (S * 1.45));
            let (du, dv) = (gu - gu.floor() - 0.5, gv - gv.floor() - 0.5);
            let (dx, dy) = ((du + dv) * S / 2.0, (du - dv) * S * 1.45 / 2.0);
            let d = lang(dx, dy);
            f = mal(f, 0.35 + 0.65 * stufe(1.0, 11.0, d));
            const N: f32 = 2.9;
            let a = ((N - d) / fl.px + 0.5).clamp(0.0, 1.0);
            if a > 0.0 {
                let q = 1.0 / N * 0.86;
                f = mix(f, metall(norm([dx * q, dy * q, (1.0 - (d * q).powi(2)).max(0.05).sqrt()]), GOLD), a);
            }
            f = vignette(f, x, y, &fl, (0.60, 0.05), 2.6);
            f = mal(f, 0.30 + 0.70 * stufe(0.0, 16.0, x - NAV));
            return draht(f, x - NAV, 1.5, false, GOLD, fl.px);
        }
        let mx = x - NAV / 2.0;
        let haut = |x: f32, y: f32| normale(&|x, y| 0.6 * narbung(x, y, 3.0) + 4.0 * rauschen(x / 120.0, y / 160.0) - 2.2 * stufe(2.6, 0.0, ((x - NAV / 2.0).abs() - 58.0).abs()) * stufe(oben - 60.0, oben, y), x, y, 0.7);
        let f = vignette(matt(haut(x, y), c(0x1C1214), 0.040), x, y, &fl, (0.05, 0.10), 0.9);
        let f = draht(f, x - NAV, 1.5, false, GOLD, fl.px);
        if y < FREI - 24.0 {
            return f;
        }
        let g = spalt(y);
        // Hinter der Öffnung liegt dunkelroter Samt
        let samt = mal(c(0x6E0A22), 0.10 + 0.30 * (mx / g).powi(2) + 0.12 * rauschen(x / 2.0, y / 2.0).abs());
        let offen = if y > oben { ((g - mx.abs()) / fl.px + 0.5).clamp(0.0, 1.0) } else { 0.0 };
        let tief = mal(samt, 0.25 + 0.75 * stufe(0.0, 12.0, g - mx.abs()));
        let f = mix(f, tief, offen);
        let koerper = |p: V| -> Koerper {
            let (mx, g) = (p[0] - NAV / 2.0, spalt(p[1]));
            let seite = mx.abs();
            // Goldpaspel an beiden Kanten
            let rand = if p[1] > oben { lang(seite - g, p[2] - 2.0) } else { lang(seite - g, lang(p[1] - oben, p[2] - 2.0)) };
            let mut k = (rand - 1.3, 0);
            let i = ((p[1] - oben - 16.0) / REIHE).floor();
            for n in [i, i + 1.0] {
                if n >= 0.0 {
                    let oy = oben + 16.0 + n * REIHE;
                    k = naeher(k, (reif([seite - spalt(oy) - 10.0, p[1] - oy, p[2] - 1.0], 4.3, 1.5), 0));
                }
            }
            for n in [i - 1.0, i, i + 1.0] {
                if n < 0.0 {
                    continue;
                }
                let (y0, y1) = (oben + 16.0 + n * REIHE, oben + 16.0 + (n + 1.0) * REIHE);
                let t = ((p[1] - y0) / (y1 - y0)).clamp(0.0, 1.0);
                let (a, b) = (spalt(y0) + 10.0, spalt(y1) + 10.0);
                // In der Mitte läuft ein Band über das andere
                let bogen = (t * PI).sin();
                k = naeher(k, (kapsel([mx, p[1], p[2] - 6.5 * bogen], [-a, y0, 0.5], [b, y1, 0.5], 2.1) * 0.8, 1));
                k = naeher(k, (kapsel([mx, p[1], p[2] - 2.6 * bogen], [a, y0, 0.5], [-b, y1, 0.5], 2.1) * 0.8, 2));
            }
            k
        };
        let stoff = |m: u8, p: V, n: V| -> C {
            if m == 0 {
                return metall(n, GOLD);
            }
            // Gedrehte Satinkordel
            let r = if m == 1 { 1.0 } else { -1.0 };
            let drall = ((p[0] * r + p[1] * 0.4) * 1.9).sin();
            let n = norm([n[0] + 0.22 * drall * r, n[1] + 0.10 * drall, n[2]]);
            matt(n, c(0xA3142F), 0.16)
        };
        auflegen(f, x, y, fl.px, &koerper, &stoff)
    })
}

pub fn latex(fl: &Flaeche) -> Szene {
    let fl = *fl;
    let von = (fl.w * 1.80, -fl.h * 1.45);
    let schieber = fl.h * 0.60;
    Box::new(move |x, y| {
        let n = normale(&|x, y| falten(x, y, von, 13.0) * 0.95, x, y, 1.5);
        let r = spiegelung(n);
        let k = fresnel(n, 0.035);
        // Tiefes Schwarz mit scharf begrenzten Spiegelungen und einem roten Gegenlicht
        // Breiter weicher Schein, darin ein schmaler scharfer Lichtstreifen
        let schein = fenster(r[0], -0.95, 0.05, 0.40) * fenster(r[1], -1.0, -0.30, 0.35);
        // eine Kante scharf, die andere läuft aus: so wirkt die Fläche gewölbt statt grau
        let s = (r[0] + 0.66) / 0.34;
        let streif = if s < 0.0 { stufe(-0.16, 0.0, s) } else { (-s * 3.4).exp() } * fenster(r[1], -0.92, -0.30, 0.10);
        let mut f = plus(c(0x08070A), [1.0, 0.98, 1.0], 0.030 * schein + streif * (0.62 + k));
        f = plus(f, grau(1.0), 0.018 * stufe(-0.2, 0.9, -r[1]));
        let gegen = fenster(r[0], 0.22, 0.62, 0.12) * fenster(r[1], 0.10, 0.62, 0.12);
        f = plus(f, c(0xFF0A2E), gegen * (0.16 + k));
        f = vignette(f, x, y, &fl, (0.66, 0.10), 1.5);
        let mx = x - NAV;
        if mx.abs() > 34.0 {
            return f;
        }
        // Feiner Metallreißverschluss auf der Grenze zur Navigation
        let band = ((8.5 - mx.abs()) / fl.px + 0.5).clamp(0.0, 1.0);
        let gewebe = 0.8 + 0.2 * (y * 2.4 + mx.abs() * 1.6).sin();
        f = mal(f, 1.0 - 0.6 * stufe(20.0, 8.0, mx.abs()));
        f = mix(f, mal(c(0x141317), gewebe), band);
        f = plus(f, grau(1.0), 0.10 * stufe(1.0, 0.0, (mx.abs() - 9.0).abs()));
        let koerper = |p: V| -> Koerper {
            let mx = p[0] - NAV;
            let seite = if mx < 0.0 { 0.0 } else { 2.4 };
            let zy = (p[1] + seite).rem_euclid(4.8) - 2.4;
            let mut k = (quader([mx.abs() - 1.9, zy, p[2] - 2.0], [2.6, 1.15, 1.7], 0.7), 0);
            let s = [mx, p[1] - schieber, p[2] - 5.0];
            k = naeher(k, (quader(s, [6.0, 8.5, 2.6], 2.2), 0));
            // Bügel und Zuglasche
            k = naeher(k, (quader([mx, p[1] - schieber - 3.0, p[2] - 8.5], [1.6, 6.0, 1.6], 1.4), 0));
            let q = [mx, p[1] - schieber - 27.0, p[2] - 7.5];
            let lasche = quader(q, [5.0, 17.0, 1.3], 1.2).max(-quader([q[0], q[1] - 7.0, q[2]], [2.5, 6.5, 5.0], 2.4));
            naeher(k, (lasche, 0))
        };
        auflegen(f, x, y, fl.px, &koerper, &|_, _, n| metall(n, [0.74, 0.75, 0.80]))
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

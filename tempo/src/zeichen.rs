//! Das Programmzeichen, gerechnet statt gemalt: die Linie einer Kaltfront aus der Wetterkarte, ihre Zacken
//! zum Kreis gebogen und damit ein Lüfterrad. Wird beim Bauen für das Programmsymbol und zur Laufzeit im Infobereich
//! benutzt und ist deshalb in jeder Größe scharf.

use std::f32::consts::PI;

type Farbe = [f32; 3];

const FLUEGEL: f32 = 6.0;

/// Liegt der Punkt (Mitte 0, Rand 1) auf dem Lüfterrad?
fn im_zeichen(x: f32, y: f32) -> bool {
    let r = (x * x + y * y).sqrt();
    if r < 0.135 || (0.29..0.435).contains(&r) {
        return true;
    }
    if !(0.43..1.0).contains(&r) {
        return false;
    }
    // Dreiecke auf der Linie, nach außen in Drehrichtung gezogen
    let t = (r - 0.43) / 0.57;
    let winkel = y.atan2(x) + 0.35 - 0.85 * t;
    let teil = 2.0 * PI / FLUEGEL;
    let ab = (winkel / teil - (winkel / teil).round()) * teil;
    ab.abs() < teil * 0.44 * (1.0 - t).powf(0.80)
}

fn im_quadrat(x: f32, y: f32) -> bool {
    const RUND: f32 = 0.46;
    let (qx, qy) = ((x.abs() - 1.0 + RUND).max(0.0), (y.abs() - 1.0 + RUND).max(0.0));
    x.abs() <= 1.0 && y.abs() <= 1.0 && qx * qx + qy * qy <= RUND * RUND
}

fn mix(a: Farbe, b: Farbe, x: f32) -> Farbe {
    let x = x.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * x)
}
fn hex(c: u32) -> Farbe {
    [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0)
}
/// Verlauf über drei Farben von links oben nach rechts unten
fn verlauf(f: [u32; 3], x: f32, y: f32) -> Farbe {
    let t = ((x + y) / 2.0 + 1.0) / 2.0;
    if t < 0.5 { mix(hex(f[0]), hex(f[1]), t * 2.0) } else { mix(hex(f[1]), hex(f[2]), t * 2.0 - 1.0) }
}

pub const EIS: [u32; 3] = [0xC9F6FF, 0x3CC6FF, 0x7B5CFF];
#[allow(dead_code)]
pub const GLUT: [u32; 3] = [0xFFD27A, 0xFF4F7B, 0xC02BFF];

/// Zeichen mit n × n Punkten als BGRA mit gewöhnlicher (nicht vormultiplizierter) Deckung.
/// `kachel` legt es auf ein dunkles, abgerundetes Quadrat.
pub fn punkte(n: usize, farben: [u32; 3], kachel: bool) -> Vec<u8> {
    let fein = if n >= 128 { 4 } else { 8 };
    let mut aus = Vec::with_capacity(n * n * 4);
    for i in 0..n * n {
        let (mut summe, mut deckung) = ([0.0f32; 3], 0.0);
        for k in 0..fein * fein {
            let an = |p: usize, q: usize| ((p as f32 + (q as f32 + 0.5) / fein as f32) / n as f32) * 2.0 - 1.0;
            let (x, y) = (an(i % n, k % fein), an(i / n, k / fein));
            // Auf kleinen Symbolen füllt das Rad mehr von der Kachel
            let gross = if !kachel { 0.98 } else if n <= 24 { 0.86 } else { 0.74 };
            let (u, v) = (x / gross, y / gross);
            let f = if im_zeichen(u, v) {
                verlauf(farben, u, v)
            } else if kachel && im_quadrat(x, y) {
                let r = (x * x + y * y).sqrt();
                let grund = mix(hex(0x1A2352), hex(0x070A1C), (y + 1.0) / 2.0 + 0.15 * x);
                let kante = !im_quadrat(x / 0.965, y / 0.965) && n >= 48;
                let grund = mix(grund, hex(farben[1]), 0.34 * (1.0 - r / 0.95).max(0.0));
                if kante { mix(grund, [1.0; 3], 0.20 * (0.6 - y * 0.6)) } else { grund }
            } else {
                continue;
            };
            deckung += 1.0;
            summe = [0, 1, 2].map(|j| summe[j] + f[j]);
        }
        let byte = |v: f32| (v * 255.0 + 0.5) as u8;
        let teil = if deckung > 0.0 { 1.0 / deckung } else { 0.0 };
        aus.extend([byte(summe[2] * teil), byte(summe[1] * teil), byte(summe[0] * teil), byte(deckung / (fein * fein) as f32)]);
    }
    aus
}

//! Lichteffekte: rechnet aus einer Einstellung eine fertige Animation.

use crate::konfig::{Bereich, Licht};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Farbe {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

const SCHWARZ: Farbe = rgb(0, 0, 0);

pub const fn rgb(r: u8, g: u8, b: u8) -> Farbe {
    Farbe { r, g, b }
}

impl Farbe {
    pub fn aus_hex(s: &str) -> Farbe {
        let s = s.trim().trim_start_matches('#');
        match u32::from_str_radix(s, 16) {
            Ok(v) if s.len() == 6 => rgb((v >> 16) as u8, (v >> 8) as u8, v as u8),
            _ => rgb(255, 255, 255),
        }
    }

    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Farbton in Grad, Sättigung und Helligkeit (HSL).
    fn hsl(self) -> (f64, f64, f64) {
        let (r, g, b) = (self.r as f64, self.g as f64, self.b as f64);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let l = (max + min) / 510.0;
        if max == min {
            return (0.0, 0.0, l);
        }
        let d = max - min;
        let h = if r == max { (g - b) / d } else if g == max { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        let teiler = if max + min > 255.0 { 510.0 - max - min } else { max + min };
        ((h * 60.0 + 360.0) % 360.0, d / teiler, l)
    }

    pub fn aus_hsv(h: f64, s: f64, v: f64) -> Farbe {
        let h = h.rem_euclid(360.0) / 60.0;
        let c = v * s;
        ausschnitt(h, c, c * (1.0 - (h % 2.0 - 1.0).abs()), v - c)
    }

    pub fn hsv(self) -> (f64, f64, f64) {
        let max = self.r.max(self.g).max(self.b) as f64;
        let min = self.r.min(self.g).min(self.b) as f64;
        (self.hsl().0, if max == 0.0 { 0.0 } else { (max - min) / max }, max / 255.0)
    }

    /// L-Connect begrenzt R+G+B je LED auf 600, damit die Lüfter nicht zu viel Strom ziehen; das bleibt so.
    fn begrenzt(mut self) -> Farbe {
        while self.r as u32 + self.g as u32 + self.b as u32 > 600 {
            let m = |v: u8| (v as f64 * 0.95) as u8;
            self = rgb(m(self.r), m(self.g), m(self.b));
        }
        self
    }
}

fn ausschnitt(h: f64, c: f64, z: f64, m: f64) -> Farbe {
    let (r, g, b) = match h as i32 {
        0 => (c, z, 0.0),
        1 => (z, c, 0.0),
        2 => (0.0, c, z),
        3 => (0.0, z, c),
        4 => (z, 0.0, c),
        _ => (c, 0.0, z),
    };
    let byte = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    rgb(byte(r + m), byte(g + m), byte(b + m))
}

pub fn mischen(a: Farbe, b: Farbe, x: f64) -> Farbe {
    let x = x.clamp(0.0, 1.0);
    let m = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * x) as u8;
    rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b))
}

pub fn dimmen(c: Farbe, x: f64) -> Farbe {
    mischen(SCHWARZ, c, x)
}

/// Mischt im HSL-Farbraum auf dem kürzeren Weg über den Farbkreis, wie Armoury Crate.
fn mischen_hsl(a: Farbe, b: Farbe, x: f64) -> Farbe {
    let ((ha, sa, la), (hb, sb, lb)) = (a.hsl(), b.hsl());
    let mut h = hb - ha;
    if h > 180.0 {
        h -= 360.0
    } else if h < -180.0 {
        h += 360.0
    }
    let h = (ha + h * x + 360.0) % 360.0 / 60.0;
    let (s, l) = (sa + (sb - sa) * x, la + (lb - la) * x);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    ausschnitt(h, c, c * (1.0 - (h % 2.0 - 1.0).abs()), l - c / 2.0)
}

fn farbton(h: f64) -> Farbe {
    let h = h.rem_euclid(1.0) * 3.0;
    let f = (h % 1.0 * 255.0) as u8;
    match h as i32 {
        0 => rgb(255 - f, f, 0),
        1 => rgb(0, 255 - f, f),
        _ => rgb(f, 0, 255 - f),
    }
}

/// Fertige Animation: `bilder` Bilder zu je `leds` RGB-Werten.
#[derive(Clone, PartialEq)]
pub struct Animation {
    pub rgb: Vec<u8>,
    pub bilder: usize,
    pub leds: usize,
    pub ms: f64,
}

impl Animation {
    pub fn bild(&self, n: usize) -> &[u8] {
        &self.rgb[n * self.leds * 3..(n + 1) * self.leds * 3]
    }

    /// Dieselbe Animation mit anderer Bildrate; bei fließenden Verläufen wird dazwischen gemischt.
    pub fn abgetastet(&self, ziel_ms: f64, weich: bool) -> Animation {
        let dauer = self.ms * self.bilder as f64;
        let bilder = ((dauer / ziel_ms).round() as usize).max(1);
        if self.bilder == 1 || ziel_ms <= self.ms {
            return self.clone();
        }
        let mut rgb = Vec::with_capacity(bilder * self.leds * 3);
        for b in 0..bilder {
            let x = b as f64 * self.bilder as f64 / bilder as f64;
            let anteil = if weich { x.fract() } else { 0.0 };
            let (von, nach) = (self.bild(x as usize), self.bild((x as usize + 1) % self.bilder));
            rgb.extend(von.iter().zip(nach).map(|(&a, &b)| (a as f64 + (b as f64 - a as f64) * anteil).round() as u8));
        }
        Animation { rgb, bilder, leds: self.leds, ms: dauer / bilder as f64 }
    }

    /// Kennung, an der man auf dem Lüfter erkennt, ob diese Animation schon geladen ist.
    pub fn kennung(&self) -> [u8; 4] {
        let mut h: u64 = 0xcbf29ce484222325;
        let zusatz = [self.ms.to_le_bytes(), (self.bilder as u64).to_le_bytes()].concat();
        for &b in self.rgb.iter().chain(&zusatz) {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        let h = (h ^ (h >> 32)).to_le_bytes();
        [h[0] & 3, h[1], h[2], h[3] | 1]
    }
}

pub struct Effekt {
    pub name: &'static str,
    /// Höchstzahl wählbarer Farben, 0 = Effekt hat eigene Farben.
    pub farben: usize,
    pub richtung: bool,
    basis: f64,
    /// Fließender Verlauf: Zwischen Spalten und Bildern darf gemischt werden.
    pub weich: bool,
}

const fn e(name: &'static str, farben: usize, richtung: bool, basis: f64, weich: bool) -> Effekt {
    Effekt { name, farben, richtung, basis, weich }
}

pub static ALLE: [Effekt; 23] = [
    e("Aus", 0, false, 20.0, false),
    e("Statisch", 4, false, 20.0, false),
    e("Farbwelle", 3, true, 10.4, true),
    e("Regenbogen", 0, true, 35.0, false),
    e("Regenbogen-Wechsel", 0, false, 11.0, false),
    e("Atmen", 4, false, 11.0, false),
    e("Runway", 2, false, 20.0, false),
    e("Meteor", 4, true, 20.0, false),
    e("Regenbogen-Meteor", 0, true, 20.0, false),
    e("Doppelmeteor", 2, false, 20.0, false),
    e("Funkeln", 4, false, 20.0, false),
    e("Farbzyklus", 4, true, 20.0, false),
    e("Farbverlauf", 4, true, 20.0, false),
    e("Wischen", 4, true, 20.0, false),
    e("Gezeiten", 2, false, 20.0, false),
    e("Tür", 2, false, 20.0, false),
    e("Scanner", 2, false, 20.0, false),
    e("Mischen", 2, false, 25.0, false),
    e("Welle", 1, true, 20.0, false),
    e("Taichi", 2, true, 25.0, false),
    e("Herzschlag", 1, false, 20.0, false),
    e("Disco", 4, false, 20.0, false),
    e("Warnung", 2, false, 20.0, false),
];

pub fn finden(name: &str) -> &'static Effekt {
    ALLE.iter().find(|e| e.name == name).unwrap_or(&ALLE[0])
}

/// Stützfarben der Farbwelle: hin zur letzten Farbe und wieder zurück.
pub fn wellenfarben(f: &[Farbe]) -> [Farbe; 7] {
    let an = |i: usize| f[i.min(f.len() - 1)];
    [an(0), an(1), an(2), an(2), an(1), an(0), an(0)]
}

/// Zeichenfläche: ein Streifen aus n Spalten, 8 je Lüfter. Jede Spalte hat eine Farbe für die Mitte und eine für außen.
struct Leinwand {
    n: usize,
    luefter: usize,
    farben: Vec<Farbe>,
    bilder: Vec<(Vec<Farbe>, Vec<Farbe>)>,
}

impl Leinwand {
    fn f(&self, i: usize) -> Farbe {
        self.farben[i % self.farben.len()]
    }
    fn bild(&mut self, spalte: impl Fn(&Leinwand, usize) -> Farbe) {
        let z: Vec<_> = (0..self.n).map(|s| spalte(self, s)).collect();
        self.bilder.push((z.clone(), z));
    }
}

fn schweif(abstand: i64) -> f64 {
    if (0..=9).contains(&abstand) { (1.0 - abstand as f64 / 10.0).powf(1.6) } else { 0.0 }
}

fn zufall(z: &mut u64, bis: usize) -> usize {
    *z ^= *z << 13;
    *z ^= *z >> 7;
    *z ^= *z << 17;
    (*z >> 33) as usize % bis
}

fn zeichnen(name: &str, spalten: usize, farben: Vec<Farbe>) -> Leinwand {
    let mut l = Leinwand { n: spalten, luefter: (spalten / 8).max(1), farben, bilder: vec![] };
    if l.farben.is_empty() {
        l.farben.push(rgb(255, 255, 255));
    }
    let (n, fz) = (l.n, l.farben.len());
    let nf = n as f64;
    match name {
        "Statisch" => l.bild(|l, s| l.f(s / 8)),
        // Nachbau des Regenbogen-Modus mit eigenen Farben aus Armoury Crate: eine Welle je Gerät, bei Tempo 3 in 5 Sekunden
        "Farbwelle" => {
            const LAENGE: usize = 96;
            let knoten = wellenfarben(&l.farben);
            for t in 0..LAENGE {
                l.bild(|_, s| {
                    let x = (1.0 - (s + 1) as f64 / nf + (LAENGE - t) as f64 / LAENGE as f64) % 1.0 * 6.0;
                    mischen_hsl(knoten[x as usize], knoten[x as usize + 1], x % 1.0)
                });
            }
        }
        "Regenbogen" => (0..n).for_each(|t| l.bild(|_, s| farbton((s + t) as f64 / nf))),
        "Regenbogen-Wechsel" => (0..96).for_each(|t| l.bild(|_, _| farbton(t as f64 / 96.0))),
        "Atmen" => {
            for f in 0..fz {
                for t in 0..60 {
                    l.bild(|l, _| dimmen(l.f(f), (PI * t as f64 / 60.0).sin()));
                }
            }
        }
        "Runway" => {
            let breite = l.luefter * 2;
            for hin in 0..2 {
                for t in 0..n + breite - 1 {
                    l.bild(|l, s| {
                        let k = if hin == 0 { s } else { n - 1 - s };
                        l.f(if k <= t && k + breite > t { 0 } else { 1 })
                    });
                }
            }
        }
        "Meteor" | "Regenbogen-Meteor" => {
            let bunt = name != "Meteor";
            for f in 0..if bunt { 1 } else { fz } {
                for t in 0..n + 10 {
                    l.bild(|l, s| dimmen(if bunt { farbton(s as f64 / nf) } else { l.f(f) }, schweif(t as i64 - s as i64)));
                }
            }
        }
        "Doppelmeteor" => {
            for t in 0..n as i64 + 10 {
                l.bild(|l, s| {
                    let a = dimmen(l.f(0), schweif(t - s as i64));
                    let b = dimmen(l.f(1), schweif(t - (n - 1 - s) as i64));
                    rgb(a.r.max(b.r), a.g.max(b.g), a.b.max(b.b))
                });
            }
        }
        "Funkeln" => {
            const LAENGE: usize = 60;
            let mut z = 0x9E3779B97F4A7C15;
            let start: Vec<_> = (0..n * 2).map(|_| (zufall(&mut z, LAENGE), zufall(&mut z, fz))).collect();
            for t in 0..LAENGE {
                let punkt = |i: usize| {
                    let alter = (t + LAENGE - start[i].0) % LAENGE;
                    if alter < 20 { dimmen(l.f(start[i].1), (PI * alter as f64 / 20.0).sin()) } else { SCHWARZ }
                };
                let bild = ((0..n).map(punkt).collect(), (n..2 * n).map(punkt).collect());
                l.bilder.push(bild);
            }
        }
        "Farbzyklus" => (0..n).for_each(|t| l.bild(|l, s| l.f((s + t) % n * fz / n))),
        "Farbverlauf" => {
            for t in 0..n * 2 {
                l.bild(|l, s| {
                    let x = (s as f64 + t as f64 / 2.0) % nf / nf * fz as f64;
                    mischen(l.f(x as usize), l.f(x as usize + 1), x % 1.0)
                });
            }
        }
        "Wischen" => {
            let m = fz.max(2);
            for f in 0..m {
                for t in 0..n {
                    l.bild(|l, s| {
                        let neu = if fz == 1 && f == 1 { SCHWARZ } else { l.f(f) };
                        let alt = if fz == 1 && f == 0 { SCHWARZ } else { l.f(f + m - 1) };
                        if s <= t { neu } else { alt }
                    });
                }
            }
        }
        "Gezeiten" | "Tür" => {
            let h = n / 2;
            for t in 0..h * 2 {
                let z = if t < h { t } else { h * 2 - 1 - t };
                if name == "Tür" {
                    l.bild(|l, s| if (2 * s + 1).abs_diff(n) / 2 < z { l.f(1) } else { l.f(0) });
                } else {
                    l.bild(|l, s| if s.min(n - 1 - s) <= z { l.f(0) } else { l.f(1) });
                }
            }
        }
        "Scanner" => {
            for t in 0..2 * (n - 1) {
                let z = if t < n { t } else { 2 * (n - 1) - t };
                l.bild(|l, s| mischen(if fz > 1 { l.f(1) } else { SCHWARZ }, l.f(0), 1.0 - s.abs_diff(z) as f64 / 4.0));
            }
        }
        "Mischen" => {
            for t in 0..48 {
                let z = (1.0 - (2.0 * PI * t as f64 / 48.0).cos()) / 2.0;
                l.bild(|l, s| {
                    let x = s as f64 / (nf - 1.0);
                    mischen(l.f(0), l.f(1), x * (1.0 - z) + z * (1.0 - x))
                });
            }
        }
        "Welle" => {
            for t in 0..n {
                l.bild(|l, s| dimmen(l.f(0), (1.0 + (2.0 * PI * ((s + t) * l.luefter) as f64 / nf).sin()) / 2.0));
            }
        }
        "Taichi" => (0..8).for_each(|t| l.bild(|l, s| l.f(if (s + t) % 8 < 4 { 0 } else { 1 }))),
        "Herzschlag" => {
            for t in 0..50i32 {
                let p = |m: i32| (1.0 - (t - m).abs() as f64 / 5.0).max(0.0);
                let x = p(6).max(p(17) * 0.7) * 0.95 + 0.05;
                l.bild(|l, _| dimmen(l.f(0), x));
            }
        }
        "Disco" => {
            let mut z = 0x2545F4914F6CDD1D;
            for _ in 0..12 {
                let muster: Vec<_> = (0..n / 4).map(|_| zufall(&mut z, fz + 1)).collect();
                for _ in 0..5 {
                    l.bild(|l, s| if muster[s / 4] == fz { SCHWARZ } else { l.f(muster[s / 4]) });
                }
            }
        }
        "Warnung" => {
            for t in 0..20 {
                l.bild(|l, s| if s / 4 % 2 == t / 10 { l.f(0) } else if fz > 1 { l.f(1) } else { SCHWARZ });
            }
        }
        _ => l.bild(|_, _| SCHWARZ),
    }
    l
}

pub const LEDS_JE_LUEFTER: usize = 24;
/// LEDs des Mittelrings von links nach rechts.
const RING_NACH_SPALTE: [usize; 8] = [1, 2, 0, 3, 7, 4, 6, 5];

fn farben_fuer(licht: &Licht, e: &Effekt) -> Vec<Farbe> {
    licht.farben.iter().take(e.farben.max(1)).map(|f| Farbe::aus_hex(f).begrenzt()).collect()
}

fn dauer(licht: &Licht, e: &Effekt) -> f64 {
    (8 - licht.tempo.clamp(1, 5)) as f64 * e.basis
}

/// Animation für eine Kette aus Lüftern.
pub fn erzeugen(licht: &Licht, luefter: usize) -> Animation {
    let e = finden(&licht.effekt);
    let l = zeichnen(e.name, luefter * 8, farben_fuer(licht, e));
    let leds = luefter * LEDS_JE_LUEFTER;
    let mut aus = vec![0u8; l.bilder.len() * leds * 3];
    let hell = licht.helligkeit.clamp(0, 100) as u32 * 255 / 100;
    for (b, (mitte, aussen)) in l.bilder.iter().enumerate() {
        for s in 0..l.n {
            let quelle = if e.richtung && !licht.rueckwaerts { l.n - 1 - s } else { s };
            let (basis, spalte) = (s / 8 * LEDS_JE_LUEFTER, s % 8);
            let mut setzen = |led: usize, c: Farbe| {
                let i = (b * leds + led) * 3;
                for (ziel, wert) in aus[i..i + 3].iter_mut().zip([c.r, c.g, c.b]) {
                    *ziel = (wert as u32 * hell >> 8) as u8;
                }
            };
            if licht.bereich != Bereich::Aussen {
                setzen(basis + if e.weich || e.name == "Regenbogen" { RING_NACH_SPALTE[spalte] } else { spalte }, mitte[quelle]);
            }
            if licht.bereich != Bereich::Mitte {
                setzen(basis + 15 - spalte, aussen[quelle]);
                setzen(basis + 23 - spalte, aussen[quelle]);
            }
        }
    }
    // Ganze Millisekunden, damit Lüfter und Programm mit exakt derselben Dauer rechnen
    Animation { rgb: aus, bilder: l.bilder.len(), leds, ms: dauer(licht, e).round() }
}

/// Dieselben Effekte für einen einfachen LED-Streifen. Synchron: dieselben Bilder wie auf einer Kette aus drei Lüftern.
pub fn streifen(licht: &Licht, leds: usize, synchron: bool) -> Animation {
    let e = finden(&licht.effekt);
    let l = zeichnen(e.name, if synchron { 24 } else { leds.div_ceil(8).max(1) * 8 }, farben_fuer(licht, e));
    let mut aus = Vec::with_capacity(l.bilder.len() * leds * 3);
    for (_, zeile) in &l.bilder {
        let spalte = |s: usize| zeile[if e.richtung && !licht.rueckwaerts { l.n - 1 - s } else { s }];
        let an = |i: usize| {
            let s = i * l.n / leds;
            if e.weich { mischen(spalte(s), spalte((s + 1) % l.n), (i * l.n) as f64 / leds as f64 - s as f64) } else { spalte(s) }
        };
        let summe: u32 = (0..leds).map(an).map(|c| c.r as u32 + c.g as u32 + c.b as u32).sum();
        // Rund 20 mA je Farbe; ein Anschluss liefert 3 A. Mit Reserve auf 2,5 A begrenzen.
        let hell = (licht.helligkeit.clamp(0, 100) as f64 / 100.0).min(2500.0 / (summe as f64 * 20.0 / 255.0).max(1.0));
        for c in (0..leds).map(an) {
            aus.extend([c.r, c.g, c.b].map(|v| (v as f64 * hell) as u8));
        }
    }
    // Lange Streifen haben mehr Bilder je Durchlauf; schneller abspielen, damit ein Durchlauf ähnlich lang bleibt
    let ms = dauer(licht, e) / (l.n as f64 / 24.0).max(1.0);
    Animation { rgb: aus, bilder: l.bilder.len(), leds, ms: if synchron { ms.round() } else { ms.max(25.0) } }
}

/// Effekt, den ein Gerät selbst erzeugt.
pub struct GeraeteEffekt {
    pub name: &'static str,
    pub id: u8,
    pub farben: usize,
    pub richtung: bool,
}

pub const fn ge(name: &'static str, id: u8, farben: usize, richtung: bool) -> GeraeteEffekt {
    GeraeteEffekt { name, id, farben, richtung }
}

/// Ähnlichster Effekt, den ein Gerät ohne das Programm zeigen kann.
pub fn aehnlich(name: &str, vorhanden: &'static [GeraeteEffekt]) -> &'static GeraeteEffekt {
    let ersatz = if finden(name).farben == 0 || name == "Farbwelle" || name == "Farbverlauf" { "Regenbogen" } else { "Atmen" };
    vorhanden.iter().find(|e| e.name == name).or_else(|| vorhanden.iter().find(|e| e.name == ersatz)).unwrap_or(&vorhanden[0])
}

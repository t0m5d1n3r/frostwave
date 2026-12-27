//! Malt Lichter über einen gerechneten Hintergrund: Punkte und Linien, die sich zum Grund addieren.

/// Zeichnet die Lichter so, wie sie zu einem Zeitpunkt in Sekunden stehen.
pub type Maler = Box<dyn Fn(&mut Leinwand, f32) + Send>;
pub type Licht = [f32; 3];

pub struct Leinwand {
    p: Vec<u32>,
    b: usize,
    h: usize,
    /// Bildpunkte je Einheit
    m: f32,
}

fn dazu(p: &mut u32, f: [u32; 3]) {
    let r = ((*p >> 16 & 255) + f[0]).min(255);
    let g = ((*p >> 8 & 255) + f[1]).min(255);
    let b = ((*p & 255) + f[2]).min(255);
    *p = 0xFF00_0000 | r << 16 | g << 8 | b;
}
fn stark(f: Licht, a: f32) -> [u32; 3] {
    f.map(|v| (v * a * 255.0 + 0.5) as u32)
}
pub fn hell(f: Licht, x: f32) -> Licht {
    f.map(|v| v * x)
}
pub fn misch(a: Licht, b: Licht, x: f32) -> Licht {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * x.clamp(0.0, 1.0))
}

impl Leinwand {
    /// Weicher Lichtpunkt.
    pub fn punkt(&mut self, x: f32, y: f32, radius: f32, f: Licht) {
        let (x, y) = (x * self.m, y * self.m);
        // Sehr kleine Punkte werden dunkler statt kleiner, sonst flimmern sie
        let soll = radius * self.m;
        let r = soll.max(1.3);
        let f = hell(f, (soll / r).powi(2));
        if !(x.is_finite() && y.is_finite()) || f.iter().all(|v| *v < 0.004) || x + r < 0.0 || y + r < 0.0 || x - r > self.b as f32 || y - r > self.h as f32 {
            return;
        }
        let (x0, x1) = ((x - r).max(0.0) as usize, ((x + r) as usize + 1).min(self.b));
        for zeile in (y - r).max(0.0) as usize..((y + r) as usize + 1).min(self.h) {
            let dy = zeile as f32 + 0.5 - y;
            for (i, p) in self.p[zeile * self.b + x0..zeile * self.b + x1].iter_mut().enumerate() {
                let dx = (x0 + i) as f32 + 0.5 - x;
                let a = 1.0 - (dx * dx + dy * dy) / (r * r);
                if a > 0.0 {
                    dazu(p, stark(f, a * a));
                }
            }
        }
    }

    /// Linie mit einer Farbe je Ende. `weich`: zum Rand auslaufender Schein statt klarer Kante.
    pub fn linie(&mut self, a: (f32, f32), b: (f32, f32), breite: f32, weich: bool, fa: Licht, fb: Licht) {
        let m = self.m;
        let (mut a, mut b, mut fa, mut fb) = ((a.0 * m, a.1 * m), (b.0 * m, b.1 * m), fa, fb);
        if ![a.0, a.1, b.0, b.1].iter().all(|v| v.is_finite() && v.abs() < 1e5) || fa.iter().chain(&fb).all(|v| *v < 0.004) {
            return;
        }
        let quer = (b.1 - a.1).abs() > (b.0 - a.0).abs();
        if quer {
            (a, b) = ((a.1, a.0), (b.1, b.0));
        }
        if a.0 > b.0 {
            (a, b, fa, fb) = (b, a, fb, fa);
        }
        let soll = breite * m / 2.0;
        let halb = if weich { soll.max(1.2) } else { soll.max(0.5) };
        let kraft = soll / halb;
        let lang = (b.0 - a.0).max(1e-4);
        let steigung = (b.1 - a.1) / lang;
        let schraeg = (1.0 + steigung * steigung).sqrt();
        let (laengs, breit) = if quer { (self.h, self.b) } else { (self.b, self.h) };
        // Halboffen in ganzen Bildpunkten: aneinandergesetzte Stücke überlappen sich nicht
        let (von, bis) = ((a.0 - 0.5).ceil().max(0.0) as usize, ((b.0 - 0.5).ceil().max(0.0) as usize).min(laengs));
        let reicht = (halb + if weich { 0.0 } else { 0.5 }) * schraeg;
        for i in von..bis {
            let t = (i as f32 + 0.5 - a.0) / lang;
            let mitte = a.1 + steigung * (i as f32 + 0.5 - a.0);
            if mitte + reicht < 0.0 || mitte - reicht > breit as f32 {
                continue;
            }
            let f = misch(fa, fb, t);
            for j in (mitte - reicht).max(0.0) as usize..((mitte + reicht) as usize + 1).min(breit) {
                let d = (j as f32 + 0.5 - mitte).abs() / schraeg;
                let v = if weich { (1.0 - (d / halb).powi(2)).max(0.0).powi(2) } else { (halb + 0.5 - d).clamp(0.0, 1.0) };
                if v > 0.0 {
                    let n = if quer { i * self.b + j } else { j * self.b + i };
                    dazu(&mut self.p[n], stark(f, v * kraft));
                }
            }
        }
    }

    /// Klare Linie mit Schein.
    pub fn strahl(&mut self, a: (f32, f32), b: (f32, f32), breite: f32, fa: Licht, fb: Licht) {
        self.linie(a, b, breite * 7.0, true, hell(fa, 0.20), hell(fb, 0.20));
        self.linie(a, b, breite, false, fa, fb);
    }

    /// Zug aus `n` Stücken; `f` liefert zu 0 bis 1 Ort und Farbe.
    pub fn zug(&mut self, n: usize, breite: f32, f: impl Fn(f32) -> ((f32, f32), Licht)) {
        let mut alt = f(0.0);
        for i in 1..=n {
            let neu = f(i as f32 / n as f32);
            self.linie(alt.0, neu.0, breite, false, alt.1, neu.1);
            alt = neu;
        }
    }

    pub fn bogen(&mut self, m: (f32, f32), radius: f32, von: f32, bis: f32, breite: f32, f: Licht) {
        let n = (((bis - von).abs() * radius / 5.0) as usize).clamp(3, 90);
        self.zug(n, breite, |t| {
            let (s, k) = (von + (bis - von) * t).sin_cos();
            ((m.0 + radius * k, m.1 + radius * s), f)
        });
    }
}

/// Der Hintergrund mit allen Lichtern.
pub fn bemalt(grund: Vec<u32>, breite: usize, hoehe: usize, massstab: f32, maler: &Maler, zeit: f32) -> Vec<u32> {
    let mut l = Leinwand { p: grund, b: breite, h: hoehe, m: massstab };
    maler(&mut l, zeit);
    l.p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malt_nur_licht_dazu() {
        let grund = vec![0xFF10_2030u32; 60 * 40];
        let maler: Maler = Box::new(|l, t| {
            // Auch weit außerhalb und mit unsinnigen Zahlen darf nichts geschehen
            for (x, y) in [(-50.0, 5.0), (900.0, 3.0), (f32::NAN, 1.0), (10.0, f32::INFINITY), (-3.0, -3.0), (39.9, 26.6)] {
                l.punkt(x, y, 4.0, [1.0; 3]);
                l.strahl((x, y), (20.0, 13.0), 1.0, [0.5; 3], [1.0; 3]);
            }
            l.bogen((20.0, 13.0), 30.0 * t, 0.0, 7.0, 1.0, [9.0, 0.0, 0.0]);
        });
        for t in 0..5 {
            let bild = bemalt(grund.clone(), 60, 40, 1.5, &maler, t as f32);
            assert!(bild.iter().all(|p| p >> 24 == 255 && p >> 16 & 255 >= 0x10 && p >> 8 & 255 >= 0x20 && p & 255 >= 0x30));
            assert!(bild.iter().any(|p| p & 255 > 200));
        }
        let leer: Maler = Box::new(|_, _| {});
        assert_eq!(bemalt(grund.clone(), 60, 40, 1.0, &leer, 3.0), grund);
    }

    #[test]
    fn stuecke_ueberlappen_nicht() {
        let maler: Maler = Box::new(|l, _| l.zug(13, 3.0, |t| ((5.0 + 88.0 * t, 10.0), [0.4; 3])));
        assert!(bemalt(vec![0xFF00_0000; 100 * 20], 100, 20, 1.0, &maler, 0.0)[10 * 100 + 8..10 * 100 + 90].iter().all(|p| p & 255 == 102));
    }
}

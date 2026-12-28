//! Display der ROG Azoth: welche Werte es zeigt und woher sie kommen. Alle Befehle wirken nur, bis die Tastatur neu
//! startet; dauerhaft gespeichert wird in ihr dabei nichts. Befehle nach den offenen Beschreibungen
//! rog-azoth-control (MIT) und azoth-nn.

use crate::{grafik::Karte, konfig::{Anzeige, Inhalt}, sprache::tx, system::{ortszeit, speicher_belegt, Prozessorwerte}};

pub struct Wert {
    /// Kennzahl in der Tastatur: vorn das Bauteil, hinten die Messgröße
    code: u8,
    pub einheit: &'static str,
}

pub const WERTE: [Wert; 7] = [
    Wert { code: 0x01, einheit: "°C" },
    Wert { code: 0x00, einheit: "%" },
    Wert { code: 0x02, einheit: "MHz" },
    Wert { code: 0x11, einheit: "°C" },
    Wert { code: 0x10, einheit: "%" },
    Wert { code: 0x12, einheit: "MHz" },
    Wert { code: 0x30, einheit: "%" },
];
/// Mitgelieferte Animationen der Tastatur
pub const ANIMATIONEN: i32 = 5;

pub fn name(n: usize) -> &'static str {
    match n {
        0 => tx("CPU-Temperatur", "CPU temperature"),
        1 => tx("CPU-Auslastung", "CPU load"),
        2 => tx("CPU-Takt", "CPU clock"),
        3 => tx("GPU-Temperatur", "GPU temperature"),
        4 => tx("GPU-Auslastung", "GPU load"),
        5 => tx("GPU-Takt", "GPU clock"),
        _ => tx("RAM-Belegung", "Memory used"),
    }
}

/// Misst nur, was gerade angezeigt wird.
#[derive(Default)]
pub struct Messgeraet {
    prozessor: Option<Option<Prozessorwerte>>,
    grafik: Option<Option<Karte>>,
}

impl Messgeraet {
    pub fn messen(&mut self, n: usize, cpu_temperatur: Option<i32>) -> Option<i32> {
        match n {
            0 => cpu_temperatur,
            1 | 2 => {
                let (last, takt) = self.prozessor.get_or_insert_with(Prozessorwerte::neu).as_mut()?.lesen()?;
                Some(if n == 1 { last } else { takt })
            }
            3..=5 => {
                // Die Temperatur kennt auch Windows; für Auslastung und Takt braucht es die ganze Karte
                if n > 3 && self.grafik.as_ref().is_some_and(|k| k.as_ref().is_some_and(|k| k.sparsam)) {
                    self.grafik = None;
                }
                let w = self.grafik.get_or_insert_with(if n == 3 { Karte::sparsam } else { Karte::neu }).as_ref()?.werte();
                [w.temperatur, w.auslastung, w.takt][n - 3]
            }
            _ => speicher_belegt(),
        }
    }
}

/// Der Befehl für den gewünschten Inhalt; None, solange es nichts zu zeigen gibt.
pub fn paket(a: &Anzeige, werte: &[(usize, Option<i32>)], akku: Option<i32>) -> Option<Vec<u8>> {
    match a.inhalt {
        Inhalt::Systemwerte => {
            let da: Vec<(u8, u16)> = werte.iter().filter_map(|&(n, w)| Some((WERTE[n].code, w?.clamp(0, 65535) as u16))).collect();
            let mut p = vec![0x02, 0x66, 0x00, da.len().checked_sub(1)? as u8, 0x00];
            for (code, w) in da {
                // Das zweite Byte wäre eine laufende Nummer („CPU0“); FF lässt sie weg
                p.extend([code, 0xFF, w as u8, (w >> 8) as u8]);
            }
            Some(p)
        }
        Inhalt::Uhr => Some(uhr(ortszeit(), a.zwoelf_stunden)),
        Inhalt::Akku => Some(vec![0x02, 0x64, 0x00, 0x00, 0x00, akku? as u8]),
        Inhalt::Animation => Some(animation(a.animation)),
        Inhalt::Eigene => Some(EIGENES_BILD.to_vec()),
    }
}
/// Zeigt, was im Bildspeicher der Tastatur liegt
pub const EIGENES_BILD: [u8; 5] = [0x02, 0x61, 0x03, 0x00, 0x00];

/// Alle Pakete, um Bilder in die Tastatur zu übertragen. Der Befehl zum dauerhaften Sichern (50 55) fehlt mit Absicht:
/// Eine gestörte Übertragung lässt sich so durch Aus- und Einschalten beheben.
pub fn film_pakete(daten: &[u8]) -> Vec<Vec<u8>> {
    const TEIL: usize = 59;
    let n = daten.len().div_ceil(TEIL);
    let mut p = vec![vec![0x02, 0x61, 0x01, 0x00, 0x00, n as u8, (n >> 8) as u8]];
    p.extend(daten.chunks(TEIL).enumerate().map(|(i, teil)| {
        let rest = n - 1 - i;
        [&[0x02, 0x61, 0x02, rest as u8, (rest >> 8) as u8], teil].concat()
    }));
    p.push(EIGENES_BILD.to_vec());
    p
}

pub fn animation(n: i32) -> Vec<u8> {
    vec![0x02, 0x61, 0x00, 0x00, 0x00, n.clamp(0, ANIMATIONEN - 1) as u8]
}

fn uhr(t: [u16; 6], zwoelf: bool) -> Vec<u8> {
    let (art, stunde) = match (zwoelf, t[3]) {
        (false, h) => (0, h),
        (true, h) => (1 + (h >= 12) as u8, if h % 12 == 0 { 12 } else { h % 12 }),
    };
    vec![0x02, 0x63, 0x00, 0x00, 0x00, art, t[0] as u8, (t[0] >> 8) as u8, t[1] as u8, t[2] as u8, stunde as u8, t[4] as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn befehle() {
        let a = Anzeige::default();
        assert_eq!(paket(&a, &[(0, Some(47))], None).unwrap(), [2, 0x66, 0, 0, 0, 1, 0xFF, 47, 0]);
        assert_eq!(paket(&a, &[(0, Some(47)), (5, Some(1800))], None).unwrap(), [2, 0x66, 0, 1, 0, 1, 0xFF, 47, 0, 0x12, 0xFF, 8, 7]);
        // Was sich nicht messen lässt, fällt weg
        assert_eq!(paket(&a, &[(0, None), (6, Some(41))], None).unwrap(), [2, 0x66, 0, 0, 0, 0x30, 0xFF, 41, 0]);
        assert_eq!(paket(&a, &[(0, None)], None), None);
        assert_eq!(paket(&Anzeige { inhalt: Inhalt::Akku, ..a.clone() }, &[], Some(32)).unwrap(), [2, 0x64, 0, 0, 0, 32]);
        assert_eq!(uhr([2026, 12, 27, 0, 5, 9], false), [2, 0x63, 0, 0, 0, 0, 0xEA, 7, 12, 27, 0, 5]);
        assert_eq!(uhr([2026, 12, 27, 0, 5, 9], true)[5..], [1, 0xEA, 7, 12, 27, 12, 5]);
        assert_eq!(uhr([2026, 12, 27, 15, 5, 9], true)[5..], [2, 0xEA, 7, 12, 27, 3, 5]);
        assert_eq!(animation(9)[5], 4);
    }

    #[test]
    fn film_in_paketen() {
        // 36 Bilder: 2 + 72 + 36 * 6656 Byte zu je 59
        let d: Vec<u8> = (0..239_690u32).map(|i| i as u8).collect();
        let p = film_pakete(&d);
        assert_eq!(p.len(), 4063 + 2);
        assert_eq!(p[0], [2, 0x61, 1, 0, 0, 0xDF, 0x0F]);
        assert_eq!((p[1][..5].to_vec(), p[4063][..5].to_vec(), p[4064].clone()), (vec![2, 0x61, 2, 0xDE, 0x0F], vec![2, 0x61, 2, 0, 0], EIGENES_BILD.to_vec()));
        assert!(p.iter().all(|p| p.len() <= 64 && p[1] == 0x61));
        assert_eq!(p[1..4064].iter().flat_map(|p| p[5..].to_vec()).collect::<Vec<u8>>(), d);
    }

    #[test]
    fn messen() {
        let mut m = Messgeraet::default();
        assert!(m.messen(6, None).is_some_and(|w| (1..=100).contains(&w)));
        m.messen(1, None);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert!(m.messen(1, None).is_some_and(|w| (0..=100).contains(&w)));
        assert!(m.messen(2, None).is_some_and(|w| (300..8000).contains(&w)));
        if let Some(t) = m.messen(3, None) {
            assert!((5..=120).contains(&t));
        }
    }
}
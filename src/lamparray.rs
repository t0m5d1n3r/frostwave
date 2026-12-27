//! Licht nach dem offenen Standard HID LampArray, den Tastaturen, Mäuse und andere Geräte vieler Hersteller sprechen.
//! Aufbau der Berichte nach Microsofts Vorlage ArduinoHidForWindows (MIT).

use crate::{sprache::tx, system::*};

/// So viele Farben hat ein Bild; jede Lampe nimmt die Farbe an ihrer Stelle von links nach rechts.
pub const SPALTEN: usize = 32;

/// Nummern der Berichte und Plätze je Sammelbericht, aus der Gerätebeschreibung gelesen
#[derive(Clone, Copy, Debug, PartialEq)]
struct Berichte {
    eigenschaften: u8,
    frage: u8,
    antwort: u8,
    mehrere: u8,
    bereich: u8,
    steuerung: u8,
    plaetze: usize,
}

struct Lampe {
    spalte: usize,
    /// Größte Werte für Rot, Grün, Blau und Helligkeit
    stufen: [u8; 4],
}

pub struct LampArray {
    usb: Hid,
    b: Berichte,
    lampen: Vec<Lampe>,
    /// Kürzester Abstand zweier Bilder
    pub ms: f64,
    zuletzt: Vec<[u8; 4]>,
}

fn berichte(felder: &[HidFeld]) -> Option<Berichte> {
    let feld = |gruppe: u16, nutzung: u16, bits: u16| felder.iter().find(|f| f.seite == 0x59 && f.gruppe == gruppe && f.nutzung == nutzung && f.bits == bits).map(|f| f.bericht);
    Some(Berichte {
        eigenschaften: feld(0x02, 0x03, 16)?,
        frage: feld(0x20, 0x21, 16)?,
        antwort: feld(0x22, 0x23, 32)?,
        mehrere: feld(0x50, 0x55, 8)?,
        bereich: feld(0x60, 0x61, 16)?,
        steuerung: feld(0x70, 0x71, 8)?,
        plaetze: felder.iter().filter(|f| f.gruppe == 0x50 && f.nutzung == 0x21 && f.bits == 16).map(|f| f.anzahl as usize).sum::<usize>().clamp(1, 16),
    })
}

fn u32_bei(p: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]])
}

impl LampArray {
    pub fn neu(a: &HidAngaben) -> Ergebnis<LampArray> {
        let unbekannt = || tx("Das RGB-Gerät beschreibt sich nicht wie erwartet", "The RGB device does not describe itself as expected").to_string();
        let b = berichte(&a.felder).ok_or_else(unbekannt)?;
        let usb = Hid::pfad(&a.pfad, tx("Das RGB-Gerät", "The RGB device"))?;
        let laenge = a.merkmal.max(64);
        let mut p = vec![0u8; laenge];
        p[0] = b.eigenschaften;
        usb.merkmal_holen(&mut p[..a.merkmal])?;
        let anzahl = u16::from_le_bytes([p[1], p[2]]) as usize;
        let breite = u32_bei(&p, 3).max(1);
        let ms = u32_bei(&p, 19) as f64 / 1000.0;
        if anzahl == 0 || anzahl > 2048 || a.merkmal < 3 + b.plaetze * 6 {
            return Err(unbekannt());
        }
        let mut lampen = Vec::with_capacity(anzahl);
        for i in 0..anzahl as u16 {
            let mut f = vec![0u8; a.merkmal];
            f[0] = b.frage;
            f[1..3].copy_from_slice(&i.to_le_bytes());
            usb.merkmal_setzen(&f)?;
            p.fill(0);
            p[0] = b.antwort;
            usb.merkmal_holen(&mut p[..a.merkmal])?;
            let x = u32_bei(&p, 3) as f64 / breite as f64;
            lampen.push(Lampe { spalte: ((x * SPALTEN as f64) as usize).min(SPALTEN - 1), stufen: [p[23], p[24], p[25], p[26]] });
        }
        let l = LampArray { usb, b, lampen, ms, zuletzt: vec![] };
        l.selbst(false, a.merkmal)?;
        Ok(l)
    }

    /// Schaltet um, ob das Gerät seine eigenen Effekte zeigt.
    fn selbst(&self, an: bool, laenge: usize) -> Ergebnis<()> {
        let mut p = vec![0u8; laenge];
        (p[0], p[1]) = (self.b.steuerung, an as u8);
        self.usb.merkmal_setzen(&p)
    }

    pub fn freigeben(&self, a: &HidAngaben) {
        let _ = self.selbst(true, a.merkmal);
    }

    /// Zeigt ein Bild aus `SPALTEN` Farben. Übertragen wird nur, was sich geändert hat.
    pub fn bild(&mut self, rgb: &[u8], laenge: usize) -> Ergebnis<()> {
        let neu: Vec<[u8; 4]> = self.lampen.iter().map(|l| {
            let c = &rgb[l.spalte * 3..];
            farbe(l.stufen, [c[0], c[1], c[2]])
        }).collect();
        let r = pakete(&self.b, &self.zuletzt, &neu, laenge).iter().try_for_each(|p| self.usb.merkmal_setzen(p));
        // Nach einem Fehler ist unklar, was das Gerät zeigt; dann kommt das nächste Bild vollständig
        self.zuletzt = if r.is_ok() { neu } else { vec![] };
        r
    }
}

fn farbe(stufen: [u8; 4], c: [u8; 3]) -> [u8; 4] {
    let teil = |i: usize| (c[i] as u32 * stufen[i] as u32 / 255) as u8;
    [teil(0), teil(1), teil(2), stufen[3].max(1)]
}

fn pakete(b: &Berichte, alt: &[[u8; 4]], neu: &[[u8; 4]], laenge: usize) -> Vec<Vec<u8>> {
    if alt == neu || neu.is_empty() {
        return vec![];
    }
    // Eine einzige Farbe passt in ein Paket für alle Lampen
    if neu.len() > 1 && neu.iter().all(|f| *f == neu[0]) {
        let mut p = vec![0u8; laenge.max(10)];
        (p[0], p[1]) = (b.bereich, 1);
        p[4..6].copy_from_slice(&(neu.len() as u16 - 1).to_le_bytes());
        p[6..10].copy_from_slice(&neu[0]);
        return vec![p];
    }
    let geaendert: Vec<usize> = (0..neu.len()).filter(|&i| alt.get(i) != Some(&neu[i])).collect();
    let mut v: Vec<Vec<u8>> = geaendert.chunks(b.plaetze).map(|teil| {
        let mut p = vec![0u8; laenge.max(3 + b.plaetze * 6)];
        (p[0], p[1]) = (b.mehrere, teil.len() as u8);
        for (n, &i) in teil.iter().enumerate() {
            p[3 + n * 2..5 + n * 2].copy_from_slice(&(i as u16).to_le_bytes());
            let f = 3 + b.plaetze * 2 + n * 4;
            p[f..f + 4].copy_from_slice(&neu[i]);
        }
        p
    }).collect();
    // Erst mit dem letzten Paket wird das ganze Bild auf einmal sichtbar
    if let Some(p) = v.last_mut() {
        p[2] = 1;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    const B: Berichte = Berichte { eigenschaften: 1, frage: 2, antwort: 3, mehrere: 4, bereich: 5, steuerung: 6, plaetze: 8 };

    #[test]
    fn bilder_nach_vorlage() {
        let rot = [255, 0, 0, 1];
        let mut neu = vec![rot; 20];
        assert_eq!(pakete(&B, &[], &neu, 51)[0][..10], [5, 1, 0, 0, 19, 0, 255, 0, 0, 1]);
        neu[3] = [0, 0, 255, 1];
        let v = pakete(&B, &[], &neu, 51);
        assert_eq!((v.len(), v[0].len(), v[0][2], v[2][2], v[2][1]), (3, 51, 0, 1, 4));
        assert_eq!((&v[0][3..5], &v[2][3..5], &v[0][19 + 12..19 + 16]), (&[0u8, 0][..], &[16u8, 0][..], &[0u8, 0, 255, 1][..]));
        let mut weiter = neu.clone();
        weiter[19] = [9, 9, 9, 1];
        let v = pakete(&B, &neu, &weiter, 51);
        assert_eq!((v.len(), &v[0][..5]), (1, &[4u8, 1, 1, 19, 0][..]));
        assert!(pakete(&B, &neu, &neu, 51).is_empty());
    }

    #[test]
    fn beschreibung() {
        let f = |bericht, gruppe, nutzung, bits, anzahl| HidFeld { seite: 0x59, bericht, gruppe, nutzung, bits, anzahl };
        let felder = [f(1, 2, 3, 16, 1), f(2, 0x20, 0x21, 16, 1), f(3, 0x22, 0x23, 32, 1), f(4, 0x50, 0x55, 8, 1), f(4, 0x50, 0x21, 16, 8), f(5, 0x60, 0x61, 16, 1), f(6, 0x70, 0x71, 8, 1)];
        assert_eq!(berichte(&felder), Some(B));
        assert_eq!(berichte(&felder[1..]), None);
        assert_eq!(farbe([255, 128, 1, 0], [255, 255, 0]), [255, 128, 0, 1]);
    }
}

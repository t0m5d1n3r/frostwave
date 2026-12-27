//! Lüftersteuerungen und Wasserkühlungen von Corsair und NZXT. Befehle nach den Linux-Treibern corsair-cpro,
//! nzxt-smart2 und nzxt-kraken3 (GPL-2.0-or-later). Hier fehlen die Geräte zum Erproben, deshalb schaltet Frostwave
//! sie nur auf ausdrücklichen Wunsch ein.

use crate::{sprache::{tf, tx}, system::*};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Typ {
    Commander,
    Smart2,
    KrakenX,
    KrakenZ,
    Kraken2023,
}

const LISTE: &[(u16, u16, Typ, &str)] = &[
    (0x1B1C, 0x0C10, Typ::Commander, "Corsair Commander Pro"),
    (0x1B1C, 0x1D00, Typ::Commander, "Corsair Obsidian 1000D"),
    (0x1E71, 0x2006, Typ::Smart2, "NZXT Smart Device V2"),
    (0x1E71, 0x200D, Typ::Smart2, "NZXT Smart Device V2"),
    (0x1E71, 0x200F, Typ::Smart2, "NZXT Smart Device V2"),
    (0x1E71, 0x2009, Typ::Smart2, "NZXT RGB & Fan Controller"),
    (0x1E71, 0x200E, Typ::Smart2, "NZXT RGB & Fan Controller"),
    (0x1E71, 0x2010, Typ::Smart2, "NZXT RGB & Fan Controller"),
    (0x1E71, 0x2011, Typ::Smart2, "NZXT RGB & Fan Controller"),
    (0x1E71, 0x2019, Typ::Smart2, "NZXT RGB & Fan Controller"),
    (0x1E71, 0x2020, Typ::Smart2, "NZXT RGB & Fan Controller"),
    (0x1E71, 0x2007, Typ::KrakenX, "NZXT Kraken X"),
    (0x1E71, 0x2014, Typ::KrakenX, "NZXT Kraken X"),
    (0x1E71, 0x3008, Typ::KrakenZ, "NZXT Kraken Z"),
    (0x1E71, 0x300E, Typ::Kraken2023, "NZXT Kraken 2023"),
    (0x1E71, 0x300C, Typ::Kraken2023, "NZXT Kraken Elite 2023"),
    (0x1E71, 0x3012, Typ::Kraken2023, "NZXT Kraken Elite 2024"),
];

pub fn bekannt(vid: u16, pid: u16) -> Option<&'static str> {
    LISTE.iter().find(|l| (l.0, l.1) == (vid, pid)).map(|l| l.3)
}

/// Kann dieses Gerät Lüfter und eine Pumpe regeln?
pub fn kuehlt(id: &str) -> (bool, bool) {
    let zahl = |t: Option<&str>| t.and_then(|t| u16::from_str_radix(t, 16).ok());
    let mut t = id.strip_prefix("hid:").unwrap_or("").split(':');
    let (vid, pid) = (zahl(t.next()), zahl(t.next()));
    match LISTE.iter().find(|l| (Some(l.0), Some(l.1)) == (vid, pid)).map(|l| l.2) {
        Some(Typ::KrakenX) => (false, true),
        Some(Typ::KrakenZ | Typ::Kraken2023) => (true, true),
        Some(_) => (true, false),
        None => (false, false),
    }
}

/// Kurzer Name für einen Kanal, auch wenn das Gerät gerade nicht da ist. None bei anderen Kennungen.
pub fn kurzname(id: &str) -> Option<String> {
    let mut t = id.strip_prefix("hid:")?.split(':');
    let (vid, _, n) = (t.next()?, t.next()?, t.next()?.parse::<u8>().ok()?);
    Some(tf!("{} Lüfter {}", "{} fan {}", if vid == "1b1c" { "Corsair" } else { "NZXT" }, n + 1))
}

/// Ein Anschluss für Lüfter oder die Pumpe einer Wasserkühlung.
#[derive(Clone, Debug, PartialEq)]
pub struct Kanal {
    pub id: String,
    pub name: String,
    pub pumpe: bool,
    pub upm: Option<i32>,
    pub prozent: i32,
}

pub struct Steuerung {
    usb: Hid,
    typ: Typ,
    /// Länge eines Ausgabeberichts, wie Windows sie verlangt
    aus: usize,
    kennung: String,
    name: &'static str,
    /// Nummer am Gerät und Zustand
    kanaele: Vec<(u8, Kanal)>,
    gesetzt: Vec<Option<(i32, Instant)>>,
}

/// Kleinste Werte in Prozent: So laufen Lüfter und Pumpe sicher an
pub const MIN_LUEFTER: i32 = 20;
pub const MIN_KRAKEN: i32 = 40;

fn setzbefehl(typ: Typ, kanal: u8, prozent: u8) -> Vec<u8> {
    match typ {
        Typ::Commander => vec![0, 0x23, kanal, prozent, 0], // die Null vorn steht für „keine Berichtsnummer“
        Typ::Smart2 => {
            let mut p = vec![0x62, 0x01, 1 << kanal, 0, 0, 0, 0, 0, 0, 0, 0];
            p[3 + kanal as usize] = prozent;
            p
        }
        _ => {
            // Kurve mit 40 Punkten für 20 bis 59 °C Wassertemperatur; am heißen Ende immer volle Leistung
            let neu = (typ == Typ::Kraken2023) as u8;
            let mut p = vec![0x72, kanal + 1, neu, if kanal == 1 { neu } else { 0 }];
            p.extend([prozent; 39]);
            p.push(100);
            p
        }
    }
}

/// Drehzahlen aus einem Statusbericht: Nummer des Kanals und Wert.
fn drehzahlen(typ: Typ, r: &[u8]) -> Vec<(u8, i32)> {
    let wert = |i: usize| r.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as i32);
    match typ {
        Typ::Commander => vec![],
        Typ::Smart2 if r.starts_with(&[0x67, 0x02]) => (0..3u8).filter_map(|i| Some((i, wert(24 + 2 * i as usize)?))).collect(),
        Typ::KrakenX | Typ::KrakenZ | Typ::Kraken2023 if r.first() == Some(&0x75) && r.get(15..17) != Some(&[0xFF, 0xFF]) => {
            let mut v: Vec<(u8, i32)> = wert(17).map(|w| (0, w)).into_iter().collect();
            if typ != Typ::KrakenX {
                v.extend(wert(23).map(|w| (1, w)));
            }
            v
        }
        _ => vec![],
    }
}

impl Steuerung {
    pub fn neu(a: &HidAngaben) -> Ergebnis<Steuerung> {
        let &(vid, pid, typ, name) = LISTE.iter().find(|l| (l.0, l.1) == (a.vid, a.pid)).ok_or("?")?;
        let mut s = Steuerung { usb: Hid::pfad(&a.pfad, name)?, typ, aus: a.aus.max(64), kennung: format!("hid:{vid:04x}:{pid:04x}"), name, kanaele: vec![], gesetzt: vec![] };
        let anschluesse: Vec<u8> = match typ {
            Typ::Commander => {
                let r = s.fragen(&[0x20])?;
                (0..6).filter(|&i| r[1 + i as usize] != 0).collect()
            }
            Typ::Smart2 => {
                s.senden(&[0x60, 0x03])?;
                let mut gefunden = None;
                let zeit = Instant::now();
                while gefunden.is_none() && zeit.elapsed() < Duration::from_secs(3) {
                    gefunden = s.lesen(500)?.filter(|r| r.len() >= 24 && r[0] == 0x61);
                }
                let r = gefunden.ok_or_else(|| s.stumm())?;
                s.senden(&[0x60, 0x02, 0x01, 0xE8, 0x03, 0x01, 0xE8, 0x03])?;
                (0..3).filter(|&i| r[16 + i as usize] != 0).collect()
            }
            _ => {
                s.senden(&[0x70, 0x02, 0x01, 0xB8, 0x01])?;
                s.senden(&[0x70, 0x01])?;
                if typ == Typ::KrakenX { vec![0] } else { vec![0, 1] }
            }
        };
        let kraken = matches!(typ, Typ::KrakenX | Typ::KrakenZ | Typ::Kraken2023);
        for n in anschluesse {
            let pumpe = kraken && n == 0;
            let teil = if pumpe { tx("Pumpe", "pump").to_string() } else if kraken { tx("Lüfter", "fan").into() } else { format!("{} {}", tx("Lüfter", "fan"), n + 1) };
            s.kanaele.push((n, Kanal { id: format!("{}:{n}", s.kennung), name: format!("{} · {teil}", s.name), pumpe, upm: None, prozent: 0 }));
            s.gesetzt.push(None);
        }
        Ok(s)
    }

    fn stumm(&self) -> String {
        format!("{} {}", self.name, tx("antwortet nicht", "is not responding"))
    }

    fn senden(&self, daten: &[u8]) -> Ergebnis<()> {
        let mut p = daten.to_vec();
        p.resize(self.aus, 0);
        self.usb.schreiben(&p)
    }
    fn lesen(&self, ms: u32) -> Ergebnis<Option<Vec<u8>>> {
        let mut p = vec![0u8; 512];
        Ok(self.usb.lesen(&mut p, ms)?.map(|n| {
            p.truncate(n);
            p
        }))
    }
    /// Nur Commander Pro: Frage und Antwort gehören immer direkt zusammen.
    fn fragen(&self, frage: &[u8]) -> Ergebnis<Vec<u8>> {
        self.senden(&[&[0], frage].concat())?;
        let r = self.lesen(300)?.filter(|r| r.len() >= 17).ok_or_else(|| self.stumm())?;
        if r[1] != 0 {
            return Err(format!("{} {} {:02X}", self.name, tx("meldet Fehler", "reports error"), r[1]));
        }
        Ok(r[1..].to_vec())
    }

    pub fn kennung(&self) -> &str {
        &self.kennung
    }

    pub fn kanaele(&self) -> impl Iterator<Item = &Kanal> {
        self.kanaele.iter().map(|k| &k.1)
    }

    /// Liest die Drehzahlen.
    pub fn abfragen(&mut self) -> Ergebnis<()> {
        if self.typ == Typ::Commander {
            for i in 0..self.kanaele.len() {
                let r = self.fragen(&[0x21, self.kanaele[i].0])?;
                self.kanaele[i].1.upm = Some((r[1] as i32) << 8 | r[2] as i32);
            }
            return Ok(());
        }
        if matches!(self.typ, Typ::KrakenZ | Typ::Kraken2023) {
            self.senden(&[0x74, 0x01])?;
        }
        // Die Berichte kommen von selbst; alle aufgelaufenen lesen, der letzte gilt
        for _ in 0..64 {
            let Some(r) = self.lesen(15)? else { break };
            for (n, upm) in drehzahlen(self.typ, &r) {
                if let Some(k) = self.kanaele.iter_mut().find(|k| k.0 == n) {
                    k.1.upm = Some(upm);
                }
            }
        }
        Ok(())
    }

    /// Setzt die Leistung. Gesendet wird bei einer Änderung und sonst einmal je Minute.
    pub fn setzen(&mut self, id: &str, prozent: i32) -> Ergebnis<()> {
        let Some(i) = self.kanaele.iter().position(|k| k.1.id == id) else { return Ok(()) };
        let p = prozent.clamp(if self.kanaele[i].1.pumpe { MIN_KRAKEN } else { MIN_LUEFTER }, 100);
        self.kanaele[i].1.prozent = p;
        if self.gesetzt[i].is_some_and(|(alt, wann)| alt == p && wann.elapsed() < Duration::from_secs(60)) {
            return Ok(());
        }
        let befehl = setzbefehl(self.typ, self.kanaele[i].0, p as u8);
        if self.typ == Typ::Commander { self.fragen(&befehl[1..])?; } else { self.senden(&befehl)?; }
        self.gesetzt[i] = Some((p, Instant::now()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn befehle_wie_im_linux_treiber() {
        assert_eq!(setzbefehl(Typ::Commander, 2, 60), [0, 0x23, 2, 60, 0]);
        assert_eq!(setzbefehl(Typ::Smart2, 1, 45), [0x62, 1, 2, 0, 45, 0, 0, 0, 0, 0, 0]);
        let k = setzbefehl(Typ::KrakenX, 0, 70);
        assert_eq!((k.len(), &k[..5], k[42], k[43]), (44, &[0x72, 1, 0, 0, 70][..], 70, 100));
        assert_eq!(setzbefehl(Typ::Kraken2023, 1, 50)[..4], [0x72, 2, 1, 1]);
        assert_eq!(setzbefehl(Typ::Kraken2023, 0, 50)[..4], [0x72, 1, 1, 0]);
    }

    #[test]
    fn statusberichte() {
        let mut r = [0u8; 64];
        (r[0], r[1]) = (0x67, 2);
        r[24..28].copy_from_slice(&[0x20, 0x03, 0xB0, 0x04]);
        assert_eq!(drehzahlen(Typ::Smart2, &r), [(0, 800), (1, 1200), (2, 0)]);
        let mut r = [0u8; 64];
        r[0] = 0x75;
        (r[17], r[18], r[23], r[24]) = (0xD0, 0x07, 0xE8, 0x03);
        assert_eq!((drehzahlen(Typ::KrakenX, &r), drehzahlen(Typ::KrakenZ, &r)), (vec![(0, 2000)], vec![(0, 2000), (1, 1000)]));
        (r[15], r[16]) = (0xFF, 0xFF);
        assert!(drehzahlen(Typ::KrakenZ, &r).is_empty() && drehzahlen(Typ::Smart2, &[]).is_empty());
        assert_eq!((bekannt(0x1E71, 0x2007), bekannt(1, 2)), (Some("NZXT Kraken X"), None));
    }
}

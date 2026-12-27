//! Verbindung zu OpenRGB, falls es läuft. Darüber lassen sich Hunderte Geräte anderer Hersteller im Takt beleuchten.
//! Protokoll: Documentation/OpenRGBSDK.md, Fassung 3.

use crate::{geraete::{Art, Geraet, Weg}, sprache::tx, system::Ergebnis};
use std::{io::{Read, Write}, net::{SocketAddr, TcpStream}, time::{Duration, Instant}};

pub const PORT: u16 = 6742;
const FASSUNG: u32 = 3;
const KEINE: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq)]
pub struct Regler {
    nr: u32,
    art: i32,
    pub name: String,
    pub ort: String,
    /// Stelle jeder LED von links (0) nach rechts (1)
    stellen: Vec<f32>,
}

impl Regler {
    pub fn geraet(&self) -> Geraet {
        let art = match self.art {
            0 => Art::Mainboard,
            1 => Art::Ram,
            3 => Art::Luefter,
            5 | 18 => Art::Tastatur,
            6 => Art::Maus,
            _ => Art::Weitere,
        };
        Geraet { id: format!("openrgb:{}:{}", self.name, self.ort), art, name: self.name.clone(), weg: Weg::OpenRgb }
    }
    /// Steht das Gerät mit dieser USB-Kennung dahinter?
    pub fn ist_usb(&self, vid: &str, pid: &str) -> bool {
        let o = self.ort.to_lowercase();
        o.contains(&format!("vid_{vid}")) && o.contains(&format!("pid_{pid}"))
    }
}

pub struct OpenRgb {
    netz: TcpStream,
    pub regler: Vec<Regler>,
    /// Stellen der bedienten Regler in der Liste
    aktiv: Vec<usize>,
    geschaut: Instant,
}

/// Liest die Angaben eines Reglers; None bei allem, was nicht passt.
struct Leser<'a>(&'a [u8]);
impl<'a> Leser<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u16(&mut self) -> Option<usize> {
        self.bytes(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
    }
    fn u32(&mut self) -> Option<u32> {
        self.bytes(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn text(&mut self) -> Option<String> {
        let n = self.u16()?;
        self.bytes(n).map(|b| String::from_utf8_lossy(b).trim_end_matches('\0').trim().to_string())
    }
}

fn regler_lesen(nr: u32, daten: &[u8], fassung: u32) -> Option<Regler> {
    let mut l = Leser(daten);
    l.u32()?;
    let art = l.u32()? as i32;
    let name = l.text()?;
    if fassung >= 1 {
        l.text()?; // Hersteller; er steht meist schon im Namen
    }
    for _ in 0..3 {
        l.text()?; // Beschreibung, Version, Seriennummer
    }
    let ort = l.text()?;
    let modi = l.u16()?;
    l.u32()?;
    for _ in 0..modi {
        l.text()?;
        l.bytes(4 * if fassung >= 3 { 12 } else { 9 })?;
        let n = l.u16()?;
        l.bytes(n * 4)?;
    }
    let mut stellen: Vec<f32> = vec![];
    for _ in 0..l.u16()? {
        l.text()?;
        l.bytes(12)?;
        let leds = l.u32()? as usize;
        if leds > 20_000 {
            return None;
        }
        let anfang = stellen.len();
        stellen.extend((0..leds).map(|i| if leds > 1 { i as f32 / (leds - 1) as f32 } else { 0.5 }));
        let plan = l.u16()?;
        if plan > 0 {
            // Bei Tastaturen steht, an welcher Stelle im Raster jede LED sitzt
            let mut p = Leser(l.bytes(plan)?);
            let (hoch, breit) = (p.u32()?, p.u32()?);
            for i in 0..hoch.checked_mul(breit)? {
                let led = p.u32()?;
                if led != KEINE && (led as usize) < leds && breit > 1 {
                    stellen[anfang + led as usize] = (i % breit) as f32 / (breit - 1) as f32;
                }
            }
        }
    }
    let leds = l.u16()?;
    stellen.resize(leds, 0.5);
    Some(Regler { nr, art, name, ort, stellen })
}

fn fehler(e: std::io::Error) -> String {
    format!("OpenRGB: {e}")
}

impl OpenRgb {
    pub fn neu(port: u16) -> Ergebnis<OpenRgb> {
        let ziel = SocketAddr::from(([127, 0, 0, 1], port));
        let netz = TcpStream::connect_timeout(&ziel, Duration::from_millis(400)).map_err(|_| tx("wartet auf OpenRGB, dort muss der SDK-Server eingeschaltet sein", "waiting for OpenRGB, its SDK server must be switched on").to_string())?;
        let _ = netz.set_nodelay(true);
        let _ = netz.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = netz.set_write_timeout(Some(Duration::from_secs(2)));
        let mut o = OpenRgb { netz, regler: vec![], aktiv: vec![], geschaut: Instant::now() };
        o.senden(0, 50, b"Frostwave\0")?;
        o.senden(0, 40, &FASSUNG.to_le_bytes())?;
        let antwort = o.warten(40)?;
        let fassung = Leser(&antwort).u32().unwrap_or(0).min(FASSUNG);
        o.senden(0, 0, &[])?;
        let anzahl = Leser(&o.warten(0)?).u32().unwrap_or(0).min(256);
        for nr in 0..anzahl {
            o.senden(nr, 1, &fassung.to_le_bytes()[..if fassung > 0 { 4 } else { 0 }])?;
            let daten = o.warten(1)?;
            o.regler.extend(regler_lesen(nr, &daten, fassung).filter(|r| !r.stellen.is_empty()));
        }
        Ok(o)
    }

    fn senden(&mut self, geraet: u32, art: u32, daten: &[u8]) -> Ergebnis<()> {
        let mut p = b"ORGB".to_vec();
        for w in [geraet, art, daten.len() as u32] {
            p.extend(w.to_le_bytes());
        }
        p.extend(daten);
        self.netz.write_all(&p).map_err(fehler)
    }

    fn warten(&mut self, art: u32) -> Ergebnis<Vec<u8>> {
        for _ in 0..50 {
            let mut k = [0u8; 16];
            self.netz.read_exact(&mut k).map_err(fehler)?;
            let mut l = Leser(&k[4..]);
            let (_, id, n) = (l.u32(), l.u32().unwrap_or(0), l.u32().unwrap_or(0) as usize);
            if &k[..4] != b"ORGB" || n > 16 << 20 {
                break;
            }
            let mut daten = vec![0u8; n];
            self.netz.read_exact(&mut daten).map_err(fehler)?;
            if id == art {
                return Ok(daten);
            }
        }
        Err(tx("OpenRGB antwortet nicht verständlich", "OpenRGB sent an unexpected answer").into())
    }

    /// Legt fest, welche Geräte das Programm bedient, und schaltet neue davon auf Farben von außen um. Ergebnis: Anzahl.
    pub fn uebernehmen(&mut self, gewaehlt: impl Fn(&Regler) -> bool) -> Ergebnis<usize> {
        let neu: Vec<usize> = (0..self.regler.len()).filter(|&i| gewaehlt(&self.regler[i])).collect();
        let alt = std::mem::replace(&mut self.aktiv, neu.clone());
        for i in neu.iter().filter(|i| !alt.contains(i)) {
            self.senden(self.regler[*i].nr, 1100, &[])?;
        }
        Ok(neu.len())
    }

    /// Meldet sich OpenRGB von selbst, hat sich die Geräteliste geändert, oder es wurde beendet.
    pub fn liste_pruefen(&mut self) -> Ergebnis<()> {
        if self.geschaut.elapsed() > Duration::from_secs(1) {
            self.geschaut = Instant::now();
            let _ = self.netz.set_nonblocking(true);
            let da = self.netz.peek(&mut [0u8; 1]);
            let _ = self.netz.set_nonblocking(false);
            if da.is_ok() {
                return Err(tx("wartet auf die neue Geräteliste von OpenRGB", "waiting for the new device list from OpenRGB").into());
            }
        }
        Ok(())
    }

    /// Zeigt ein Bild; `rgb` enthält eine Farbe je Spalte von links nach rechts.
    pub fn bild(&mut self, rgb: &[u8]) -> Ergebnis<()> {
        self.liste_pruefen()?;
        for i in self.aktiv.clone() {
            let (nr, daten) = (self.regler[i].nr, farbpaket(&self.regler[i].stellen, rgb));
            self.senden(nr, 1050, &daten)?;
        }
        Ok(())
    }
}

fn farbpaket(stellen: &[f32], rgb: &[u8]) -> Vec<u8> {
    let spalten = rgb.len() / 3;
    let laenge = 6 + stellen.len() * 4;
    let mut d = Vec::with_capacity(laenge);
    d.extend((laenge as u32).to_le_bytes());
    d.extend((stellen.len() as u16).to_le_bytes());
    for x in stellen {
        let s = ((x * spalten as f32) as usize).min(spalten - 1) * 3;
        d.extend([rgb[s], rgb[s + 1], rgb[s + 2], 0]);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(d: &mut Vec<u8>, t: &str) {
        d.extend((t.len() as u16 + 1).to_le_bytes());
        d.extend(t.as_bytes());
        d.push(0);
    }
    /// Tastatur mit einem Modus und einer Zone aus 3 LEDs in einem Raster von 1 × 5
    fn beispiel() -> Vec<u8> {
        let mut d = vec![0; 4];
        d.extend(5u32.to_le_bytes());
        for t in ["Test Board", "Firma", "", "1.0", "", r"HID: \\?\hid#vid_1532&pid_0241&mi_02"] {
            text(&mut d, t);
        }
        d.extend(1u16.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        text(&mut d, "Direct");
        d.extend([0u8; 48]);
        d.extend(1u16.to_le_bytes());
        d.extend([1, 2, 3, 0]);
        d.extend(1u16.to_le_bytes());
        text(&mut d, "Keys");
        d.extend([0u8; 12]);
        d.extend(3u32.to_le_bytes());
        d.extend(28u16.to_le_bytes());
        for w in [1, 5, 0, KEINE, 1, KEINE, 2] {
            d.extend(w.to_le_bytes());
        }
        d.extend(3u16.to_le_bytes());
        d
    }

    #[test]
    fn regler() {
        let d = beispiel();
        let r = regler_lesen(0, &d, 3).unwrap();
        assert_eq!((r.name.as_str(), &r.stellen[..], r.geraet().art), ("Test Board", &[0.0, 0.5, 1.0][..], Art::Tastatur));
        assert!(r.ist_usb("1532", "0241") && !r.ist_usb("1532", "0242"));
        for n in 0..d.len() {
            assert!(regler_lesen(0, &d[..n], 3).is_none());
        }
        assert_eq!(farbpaket(&r.stellen, &[9, 8, 7, 6, 5, 4]), [18, 0, 0, 0, 3, 0, 9, 8, 7, 0, 6, 5, 4, 0, 6, 5, 4, 0]);
    }

    /// Spielt einen Server nach und prüft den ganzen Ablauf.
    #[test]
    fn gespraech() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let faden = std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let mut gesehen = vec![];
            loop {
                let mut k = [0u8; 16];
                s.read_exact(&mut k).unwrap();
                assert_eq!(&k[..4], b"ORGB");
                let w = |i: usize| u32::from_le_bytes(k[i..i + 4].try_into().unwrap());
                let mut daten = vec![0; w(12) as usize];
                s.read_exact(&mut daten).unwrap();
                gesehen.push(w(8));
                let mut antworten = |art: u32, d: &[u8]| {
                    let kopf: Vec<u8> = [0, art, d.len() as u32].iter().flat_map(|v| v.to_le_bytes()).collect();
                    s.write_all(&[b"ORGB", &kopf[..], d].concat()).unwrap();
                };
                match w(8) {
                    40 => {
                        antworten(100, &[]); // Meldungen dazwischen gehören übersprungen
                        antworten(40, &5u32.to_le_bytes());
                    }
                    0 => antworten(0, &1u32.to_le_bytes()),
                    1 => antworten(1, &beispiel()),
                    1050 => return (gesehen, daten.len()),
                    _ => {}
                }
            }
        });
        let mut o = OpenRgb::neu(port).unwrap();
        assert_eq!(o.regler.len(), 1);
        assert_eq!(o.uebernehmen(|_| true), Ok(1));
        assert_eq!(o.uebernehmen(|r| r.name == "Test Board"), Ok(1)); // schon umgeschaltet, kein zweiter Befehl
        o.bild(&[1, 2, 3]).unwrap();
        assert_eq!(faden.join().unwrap(), (vec![50, 40, 0, 1, 1100, 1050], 18));
    }
}

//! G.Skill-RGB-Module mit ENE-Controller am SMBus des AMD-Chipsatzes.

use crate::sprache::{tf, tx};
use crate::{effekte::{aehnlich, dimmen, ge, Farbe, GeraeteEffekt}, konfig::Licht, system::*};
use std::{cell::{Cell, RefCell}, thread::sleep, time::{Duration, Instant}};

/// Portzugriff; im Test durch einen nachgebauten Bus ersetzt.
pub trait Ports: Send {
    fn ein(&self, port: u16) -> Ergebnis<u8>;
    fn aus(&self, port: u16, wert: u8) -> Ergebnis<()>;
}
impl Ports for Bios {
    fn ein(&self, port: u16) -> Ergebnis<u8> {
        self.port_lesen(port)
    }
    fn aus(&self, port: u16, wert: u8) -> Ergebnis<()> {
        self.port_schreiben(port, wert)
    }
}

const BASIS: u16 = 0xB00;
const STATUS: u16 = 0;
const STEUERUNG: u16 = 2;
const BEFEHL: u16 = 3;
const ADRESSE: u16 = 4;
const DATEN0: u16 = 5;
const DATEN1: u16 = 6;
const BLOCKDATEN: u16 = 7;
const BELEGUNG: u16 = 8;

#[derive(Clone, Copy, PartialEq)]
enum Art {
    NurByte = 0x04,
    Byte = 0x08,
    Wort = 0x0C,
    Block = 0x14,
}

struct Smbus {
    ports: Box<dyn Ports>,
    wecker: Wecker,
    // Diese Sperre benutzen auch HWiNFO, AIDA64 und ähnliche Programme, um sich abzuwechseln
    sperre: Sperre,
    /// Zuletzt gesetzte Adresse; der Controller behält sie, solange niemand anders den Bus benutzt.
    adresse: Cell<Option<u8>>,
    /// Was im Blockpuffer des Controllers liegt. Jeder Portzugriff kostet rund 45 µs, ein Block allein 24 davon.
    puffer: RefCell<Vec<u8>>,
    /// Bleibt der Puffer nach dem Senden erhalten? Dann reicht für dasselbe Bild auf dem nächsten Modul ein neuer Start.
    behaelt: Cell<bool>,
}

fn led_adresse(geraet: u8) -> bool {
    matches!(geraet, 0x39..=0x3D | 0x70..=0x77)
}

impl Smbus {
    fn neu(ports: Box<dyn Ports>) -> Smbus {
        Smbus { ports, wecker: Wecker::neu(), sperre: Sperre::neu(if cfg!(test) { "Frostwave.Test" } else { r"Global\Access_SMBUS.HTP.Method" }), adresse: Cell::new(None), puffer: Default::default(), behaelt: Cell::new(false) }
    }
    fn ein(&self, r: u16) -> Ergebnis<u8> {
        self.ports.ein(BASIS + r)
    }
    fn aus(&self, r: u16, wert: u8) -> Ergebnis<()> {
        self.ports.aus(BASIS + r, wert)
    }

    /// Führt mehrere Übertragungen am Stück aus, ohne dass ein anderes Programm dazwischenkommt.
    fn exklusiv<T>(&self, arbeit: impl FnOnce() -> Ergebnis<T>) -> Ergebnis<T> {
        let _gesperrt = self.sperre.nehmen(3000).ok_or(tx("Der SMBus ist durch ein anderes Programm belegt", "The SMBus is in use by another program"))?;
        self.adresse.set(None);
        self.puffer.borrow_mut().clear();
        let s = self.ein(STATUS)?;
        if s == 0xFF {
            return Err(tx("Der SMBus-Controller antwortet nicht", "The SMBus controller is not responding").into());
        }
        // Der Chipsatz selbst benutzt den Bus auch; er gibt ihn über dieses Register frei
        let mut b = self.ein(BELEGUNG)?;
        for i in 0.. {
            self.aus(BELEGUNG, b | 0x10)?;
            b = self.ein(BELEGUNG)?;
            if b & 0x10 != 0 {
                break;
            }
            if i == 20 {
                return Err(tx("Der Chipsatz gibt den SMBus nicht frei", "The chipset does not release the SMBus").into());
            }
            sleep(Duration::from_millis(2));
        }
        let ergebnis = self.aufraeumen().and_then(|_| arbeit());
        let frei = self.aus(BELEGUNG, b | 0x20);
        ergebnis.and_then(|e| frei.map(|_| e))
    }

    fn aufraeumen(&self) -> Ergebnis<()> {
        let s = self.ein(STATUS)?;
        if s != 0 {
            self.aus(STATUS, s)?;
            if self.ein(STATUS)? != 0 {
                return Err(tx("Der SMBus ist beschäftigt", "The SMBus is busy").into());
            }
        }
        Ok(())
    }

    /// Ergebnis: gelesenes Byte (beim Schreiben 0) oder None, wenn das Gerät nicht antwortet.
    fn uebertragen(&self, geraet: u8, lesen: bool, art: Art, befehl: u8, daten: &[u8]) -> Ergebnis<Option<u8>> {
        // Geschrieben wird ausschließlich an die Adressen der LED-Controller. Unter anderen Adressen liegen
        // die Speicherdaten (SPD) der RAM-Module, die niemals verändert werden dürfen.
        if !lesen && !led_adresse(geraet) {
            return Err(tx("Schreibzugriff auf diese SMBus-Adresse ist gesperrt", "Writing to this SMBus address is blocked").into());
        }
        let ziel = geraet << 1 | lesen as u8;
        if self.adresse.get() != Some(ziel) {
            self.adresse.set(None);
            self.aus(ADRESSE, ziel)?;
            self.adresse.set(Some(ziel));
        }
        if art != Art::NurByte {
            self.aus(BEFEHL, befehl)?;
        }
        match art {
            Art::Block => {
                self.aus(DATEN0, daten.len() as u8)?;
                self.ein(STEUERUNG)?; // setzt den Schreibzeiger des Blockpuffers zurück
                let mut puffer = self.puffer.borrow_mut();
                if !self.behaelt.get() || *puffer != daten {
                    puffer.clear();
                    for &b in daten {
                        self.aus(BLOCKDATEN, b)?;
                    }
                    puffer.extend(daten);
                }
            }
            _ if !lesen => {
                self.aus(DATEN0, daten[0])?;
                if art == Art::Wort {
                    self.aus(DATEN1, daten[1])?;
                }
            }
            _ => {}
        }
        self.aus(STEUERUNG, art as u8 | 0x40)?;

        // Je Byte rund 90 µs auf dem Bus; so lange gar nicht erst nachfragen, denn jede Nachfrage kostet Rechenzeit
        self.wecker.pause(400 + if art == Art::Block { 95 * daten.len() as u64 } else { 0 });
        let zeit = Instant::now();
        let s = loop {
            let s = self.ein(STATUS)?;
            if s != 0 && s & 1 == 0 {
                break s;
            }
            if zeit.elapsed() > Duration::from_millis(500) {
                return Err(tx("Zeitüberschreitung am SMBus", "SMBus timeout").into());
            }
            self.wecker.pause(100);
        };
        let ergebnis = if s & 0x1C != 0 { None } else if lesen { Some(self.ein(DATEN0)?) } else { Some(0) };
        self.aus(STATUS, s)?;
        Ok(ergebnis)
    }

    fn antwortet(&self, geraet: u8) -> Ergebnis<bool> {
        Ok(self.uebertragen(geraet, true, Art::NurByte, 0, &[])?.is_some())
    }
    fn lesen(&self, geraet: u8, befehl: u8) -> Ergebnis<Option<u8>> {
        self.uebertragen(geraet, true, Art::Byte, befehl, &[])
    }
    fn schreiben(&self, geraet: u8, art: Art, befehl: u8, daten: &[u8]) -> Ergebnis<()> {
        self.uebertragen(geraet, false, art, befehl, daten)?.map(|_| ()).ok_or_else(|| tf!("RAM-Modul 0x{geraet:02X} hat nicht geantwortet", "Memory module 0x{geraet:02X} did not respond"))
    }
}

pub static EFFEKTE: [GeraeteEffekt; 9] = [
    ge("Aus", 0, 0, false),
    ge("Statisch", 1, 1, false),
    ge("Atmen", 2, 1, false),
    ge("Blinken", 3, 1, false),
    ge("Regenbogen-Wechsel", 4, 0, false),
    ge("Regenbogen", 5, 0, true),
    ge("Lauflicht weich", 7, 1, true),
    ge("Lauflicht", 9, 1, true),
    ge("Flackern", 13, 0, false),
];

pub const LEDS_JE_MODUL: usize = 8;
const SAMMELADRESSE: u8 = 0x77;
// Auf 39 bis 3D legt auch die ASUS-Software die Module dieses Mainboards, deshalb zuerst
const PLAETZE: [u8; 12] = [0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76];

struct Modul {
    adresse: u8,
    leds: usize,
    farbregister: u16,
}
impl Modul {
    /// Die direkten Farben liegen bei der neueren Controllergeneration ab 8100, bei der älteren ab 8000
    fn direkt(&self) -> u16 {
        if self.farbregister == 0x8160 { 0x8100 } else { 0x8000 }
    }
    /// Reihenfolge der Controller: Rot, Blau, Grün
    fn daten(&self, rgb: &[u8]) -> Vec<u8> {
        (0..self.leds).map(|i| i * LEDS_JE_MODUL / self.leds * 3).flat_map(|q| [rgb[q], rgb[q + 2], rgb[q + 1]]).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kurzweg {
    Offen,
    Geht,
    GehtNicht,
}

pub struct RamLicht {
    bus: Smbus,
    /// Dürfen Module mit gleichem Bild den Blockpuffer teilen? Das zeigt sich erst am Gerät.
    pub kurzweg: Kurzweg,
    module: Vec<Modul>,
    /// Zuletzt gezeigtes Bild im Direktbetrieb, leer = Module spielen selbst
    bild: Vec<u8>,
}

impl RamLicht {
    pub fn neu(ports: Box<dyn Ports>) -> Ergebnis<RamLicht> {
        let mut r = RamLicht { bus: Smbus::neu(ports), kurzweg: Kurzweg::Offen, module: vec![], bild: vec![] };
        r.module = r.bus.exklusiv(|| {
            r.adressen_verteilen()?;
            r.erkennen()
        })?;
        if r.module.is_empty() { Err(tx("Kein RGB-RAM gefunden", "No RGB memory found").into()) } else { Ok(r) }
    }

    pub fn anzahl(&self) -> usize {
        self.module.len()
    }

    fn erkennen(&self) -> Ergebnis<Vec<Modul>> {
        let mut module = vec![];
        for adresse in PLAETZE {
            if !self.ist_led_controller(adresse)? {
                continue;
            }
            let mut name = String::new();
            for i in 0..15 {
                name.push(self.lesen(adresse, 0x1000 + i)? as char);
            }
            let farbregister = match name.trim_end_matches(['\0', ' ']) {
                "AUDA0-E6K5-0101" => 0x8160,
                "DIMM_LED-0102" | "DIMM_LED-0103" => 0x8010,
                n => return Err(tf!("Unbekannter RAM-Controller „{n}“", "Unknown memory controller “{n}”")),
            };
            let leds = self.lesen(adresse, 0x1C02)? as usize;
            if (1..=10).contains(&leds) {
                module.push(Modul { adresse, leds, farbregister });
            }
        }
        Ok(module)
    }

    /// Nach dem Einschalten hören alle Module auf dieselbe Adresse. Wie bei der Herstellersoftware bekommt
    /// jeder Steckplatz eine eigene; das gilt bis zum Ausschalten.
    fn adressen_verteilen(&self) -> Ergebnis<()> {
        if !self.ist_led_controller(SAMMELADRESSE)? {
            return Ok(());
        }
        for platz in 0..8 {
            if !self.bus.antwortet(SAMMELADRESSE)? {
                break;
            }
            let mut frei = None;
            for a in PLAETZE {
                if !self.bus.antwortet(a)? {
                    frei = Some(a);
                    break;
                }
            }
            let Some(frei) = frei else { break };
            self.schreiben(SAMMELADRESSE, 0x80F8, platz)?;
            self.schreiben(SAMMELADRESSE, 0x80F9, frei << 1)?;
            sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    /// ENE-Controller melden unter A0 bis AF die Werte 0 bis 15; nur dann wird überhaupt etwas geschrieben.
    fn ist_led_controller(&self, adresse: u8) -> Ergebnis<bool> {
        if !self.bus.antwortet(adresse)? {
            return Ok(false);
        }
        for i in 0..16 {
            if self.bus.lesen(adresse, 0xA0 + i)? != Some(i) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn zeiger(&self, adresse: u8, register: u16) -> Ergebnis<()> {
        self.bus.schreiben(adresse, Art::Wort, 0x00, &register.to_be_bytes())
    }
    fn lesen(&self, adresse: u8, register: u16) -> Ergebnis<u8> {
        self.zeiger(adresse, register)?;
        self.bus.lesen(adresse, 0x81)?.ok_or_else(|| tf!("RAM-Modul 0x{adresse:02X} antwortet nicht", "Memory module 0x{adresse:02X} is not responding"))
    }
    fn schreiben(&self, adresse: u8, register: u16, wert: u8) -> Ergebnis<()> {
        self.zeiger(adresse, register)?;
        self.bus.schreiben(adresse, Art::Byte, 0x01, &[wert])
    }

    /// Zeigt ein einzelnes Bild auf allen Modulen, je Modul in einer einzigen Übertragung.
    pub fn bild(&mut self, rgb: &[u8]) -> Ergebnis<()> {
        if self.bild == rgb {
            return Ok(());
        }
        let erstes = self.bild.len() != rgb.len();
        let pruefen = self.kurzweg == Kurzweg::Offen && !erstes && self.module.len() > 1;
        self.bus.behaelt.set(self.kurzweg == Kurzweg::Geht || pruefen);
        self.kurzweg = self.bus.exklusiv(|| {
            if erstes {
                for m in &self.module {
                    self.schreiben(m.adresse, 0x8020, 1)?;
                    self.schreiben(m.adresse, 0x80A0, 1)?;
                }
            }
            self.bild_senden(rgb)?;
            if !pruefen {
                return Ok(self.kurzweg);
            }
            let ergebnis = self.bild_pruefen(rgb)?;
            if ergebnis == Kurzweg::GehtNicht {
                self.bus.behaelt.set(false);
                self.bild_senden(rgb)?;
            }
            Ok(ergebnis)
        })?;
        self.bild = rgb.to_vec();
        Ok(())
    }

    fn bild_senden(&self, rgb: &[u8]) -> Ergebnis<()> {
        for m in &self.module {
            self.zeiger(m.adresse, m.direkt())?;
            self.bus.schreiben(m.adresse, Art::Block, 0x03, &m.daten(rgb))?;
        }
        Ok(())
    }

    /// Liest zurück, was in den Modulen ab dem zweiten steht. Es zählen nur Werte, die sich gerade geändert haben;
    /// sind es zu wenige, entscheidet erst ein späteres Bild.
    fn bild_pruefen(&self, rgb: &[u8]) -> Ergebnis<Kurzweg> {
        const PROBEN: usize = 6;
        for m in &self.module[1..] {
            let (alt, neu) = (m.daten(&self.bild), m.daten(rgb));
            let anders: Vec<usize> = (0..neu.len()).filter(|&i| alt[i] != neu[i]).collect();
            if anders.len() < PROBEN {
                return Ok(Kurzweg::Offen);
            }
            for i in anders.iter().step_by(anders.len() / PROBEN).copied() {
                if self.lesen(m.adresse, m.direkt() + i as u16)? != neu[i] {
                    return Ok(Kurzweg::GehtNicht);
                }
            }
        }
        Ok(Kurzweg::Geht)
    }

    /// Lässt die Module einen eigenen Effekt spielen.
    pub fn setzen(&mut self, licht: &Licht) -> Ergebnis<()> {
        self.bild.clear();
        let e = aehnlich(&licht.effekt, &EFFEKTE);
        let c = dimmen(Farbe::aus_hex(licht.farben.first().map_or("", |f| f)), licht.helligkeit as f64 / 100.0);
        self.bus.exklusiv(|| {
            if e.farben > 0 {
                for m in &self.module {
                    for i in 0..m.leds as u16 {
                        for (n, wert) in [c.r, c.b, c.g].into_iter().enumerate() {
                            self.schreiben(m.adresse, m.farbregister + 3 * i + n as u16, wert)?;
                        }
                    }
                }
            }
            // Modus erst danach und auf allen Modulen direkt hintereinander, damit sie im Gleichtakt laufen
            for m in &self.module {
                self.schreiben(m.adresse, 0x8020, 0)?;
                self.schreiben(m.adresse, 0x8021, e.id)?;
                self.schreiben(m.adresse, 0x8022, 5 - licht.tempo.clamp(1, 5) as u8)?;
                self.schreiben(m.adresse, 0x8023, licht.rueckwaerts as u8)?;
            }
            self.module.iter().try_for_each(|m| self.schreiben(m.adresse, 0x80A0, 1))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, sync::{Arc, Mutex}};

    /// Nachgebauter Controller mit RAM-Modulen, die nach dem Einschalten alle auf 0x77 hören, und SPD-Speichern.
    #[derive(Default)]
    struct Bus {
        reg: HashMap<u16, u8>,
        block: Vec<u8>,
        module: Vec<(u8, u8, u16, HashMap<u16, u8>)>, // Adresse, Steckplatz, Zeiger, Register
        fremd: Vec<u8>,
        geschrieben: Vec<u8>,
        /// Controller, der seinen Blockpuffer beim Senden verliert
        vergisst: bool,
        neu_ab: bool,
        zugriffe: usize,
    }
    struct Sim(Arc<Mutex<Bus>>);
    impl Ports for Sim {
        fn ein(&self, port: u16) -> Ergebnis<u8> {
            let mut b = self.0.lock().unwrap();
            b.zugriffe += 1;
            // Setzt nur den Zeiger zurück; erst das nächste Byte überschreibt den Puffer
            b.neu_ab |= port == 0xB02;
            Ok(*b.reg.get(&port).unwrap_or(&0))
        }
        fn aus(&self, port: u16, wert: u8) -> Ergebnis<()> {
            let mut b = self.0.lock().unwrap();
            b.zugriffe += 1;
            match port {
                0xB00 => { b.reg.insert(port, 0); }
                0xB07 => {
                    if std::mem::take(&mut b.neu_ab) { b.block.clear(); }
                    b.block.push(wert);
                }
                0xB02 => {
                    let r = |p: u16| *b.reg.get(&p).unwrap_or(&0);
                    let (a, lesen, befehl, d0, d1) = (r(0xB04) >> 1, r(0xB04) & 1 == 1, r(0xB03), r(0xB05), r(0xB06));
                    if !lesen { b.geschrieben.push(a); }
                    let (mut da, mut antwort, block, vergisst) = (b.fremd.contains(&a), 0, b.block.clone(), b.vergisst);
                    for m in b.module.iter_mut().filter(|m| m.0 == a) {
                        da = true;
                        match (wert & 0x1C, lesen, befehl) {
                            (0x08, true, 0xA0..=0xAF) => antwort = befehl - 0xA0,
                            (0x08, true, 0x81) => antwort = match m.2 { 0x1C02 => 8, r @ 0x1000..=0x100E => b"AUDA0-E6K5-0101"[(r - 0x1000) as usize], r => *m.3.get(&r).unwrap_or(&0) },
                            (0x0C, false, 0) => m.2 = (d0 as u16) << 8 | d1 as u16,
                            (0x08, false, 1) => {
                                m.3.insert(m.2, d0);
                                // Nur das Modul im gewählten Steckplatz übernimmt die neue Adresse
                                if m.2 == 0x80F9 && m.3.get(&0x80F8) == Some(&m.1) { m.0 = d0 >> 1; }
                            }
                            (0x14, false, 3) => { if !vergisst { assert_eq!(block.len(), d0 as usize); } for x in &block { m.3.insert(m.2, *x); m.2 += 1; } }
                            _ => {}
                        }
                    }
                    if b.vergisst && wert & 0x1C == 0x14 { b.block.fill(0); }
                    b.reg.insert(0xB05, antwort);
                    b.reg.insert(0xB00, if da { 2 } else { 4 });
                }
                _ => { b.reg.insert(port, wert); }
            }
            Ok(())
        }
    }

    #[test]
    fn kaltstart_und_bild() {
        let bus = Arc::new(Mutex::new(Bus { fremd: vec![0x3A, 0x50, 0x51, 0x52, 0x53], ..Default::default() }));
        bus.lock().unwrap().module = (0..4).map(|p| (0x77, p, 0, HashMap::new())).collect();
        let mut r = RamLicht::neu(Box::new(Sim(bus.clone()))).unwrap();
        assert_eq!(r.anzahl(), 4);
        let bild: Vec<u8> = (1..=24).collect();
        r.bild(&bild).unwrap();
        let b = bus.lock().unwrap();
        assert_eq!(b.module.iter().map(|m| m.0).collect::<Vec<_>>(), [0x39, 0x3B, 0x3C, 0x3D]);
        for m in &b.module {
            let farben: Vec<u8> = (0..24).map(|i| m.3[&(0x8100 + i)]).collect();
            assert_eq!(&farben[..6], [1, 3, 2, 4, 6, 5]);
        }
        assert!(b.geschrieben.iter().all(|&a| led_adresse(a) && a != 0x3A), "an fremde Geräte geschrieben");
    }

    #[test]
    fn gleiches_bild_nur_einmal_uebertragen() {
        for vergisst in [false, true] {
            let bus = Arc::new(Mutex::new(Bus { vergisst, ..Default::default() }));
            bus.lock().unwrap().module = (0..4).map(|p| (0x77, p, 0, HashMap::new())).collect();
            let mut r = RamLicht::neu(Box::new(Sim(bus.clone()))).unwrap();
            let bild = |n: u8| (0..24).map(|i| i * 3 + n).collect::<Vec<u8>>();
            r.bild(&bild(1)).unwrap();
            assert_eq!(r.kurzweg, Kurzweg::Offen);
            // Zu wenig Unterschied für ein Urteil
            let mut fast = bild(1);
            fast[0] += 1;
            r.bild(&fast).unwrap();
            assert_eq!(r.kurzweg, Kurzweg::Offen);
            for n in 2..6 {
                bus.lock().unwrap().zugriffe = 0;
                r.bild(&bild(n)).unwrap();
                assert_eq!(r.kurzweg, if vergisst { Kurzweg::GehtNicht } else { Kurzweg::Geht });
                let b = bus.lock().unwrap();
                for m in &b.module {
                    assert_eq!((m.3[&0x8100], m.3[&0x8101], m.3[&0x8117]), (n, 6 + n, 66 + n), "Modul {:02X}", m.0);
                }
                if n > 2 {
                    assert!(if vergisst { b.zugriffe > 140 } else { b.zugriffe < 90 }, "{} Zugriffe", b.zugriffe);
                }
            }
        }
    }

    #[test]
    fn spd_bleibt_gesperrt() {
        let bus = Smbus::neu(Box::new(Sim(Default::default())));
        for a in (0..0x80).filter(|&a| !led_adresse(a)) {
            assert!(bus.uebertragen(a, false, Art::Byte, 0, &[0]).is_err());
        }
    }
}

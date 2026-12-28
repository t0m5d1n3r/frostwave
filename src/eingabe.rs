//! Mäuse und Tastaturen: Akkustand, DPI und Abtastrate.
//!
//! Befehle nach offenen Projekten: Razer nach OpenRazer, Logitech (HID++ 2.0) nach Solaar, Corsair (Bragi) nach
//! ckb-next und OpenRGB, ASUS und SteelSeries nach libratbag. Bis auf die Erkennung ist nichts davon hier an echten
//! Geräten erprobt. Gelesen wird von selbst; geschrieben nur, wenn der Nutzer es mit einem Klick verlangt.

use crate::{geraete::Art, sprache::{tf, tx}, system::*};
use std::time::{Duration, Instant};

pub const VORSATZ: &str = "eingabe:";

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Werte {
    pub akku: Option<i32>,
    pub laedt: bool,
    pub dpi: Option<i32>,
    pub hz: Option<i32>,
    /// Nur, wenn sich die Stufen lesen und setzen lassen
    pub stufen: Option<Stufen>,
    /// Sekunden ohne Bewegung, bis das Gerät schläft
    pub ruhe: Option<i32>,
    /// Akkustand in Prozent, ab dem das Gerät warnt
    pub warnung: Option<i32>,
}

pub const STUFEN_MAX: usize = 5;
/// DPI-Stufen, zwischen denen die Taste an der Maus umschaltet
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stufen {
    /// Wie viele der Werte gelten, mindestens eine
    pub zahl: usize,
    /// Welche gerade gilt, ab 0
    pub aktiv: usize,
    /// Hinter den geltenden steht 0
    pub dpi: [i32; STUFEN_MAX],
}
impl Stufen {
    pub fn aus(werte: &[i32], aktiv: usize) -> Option<Stufen> {
        if werte.is_empty() || werte.len() > STUFEN_MAX || werte.iter().any(|w| *w <= 0) {
            return None;
        }
        let mut dpi = [0; STUFEN_MAX];
        dpi[..werte.len()].copy_from_slice(werte);
        Some(Stufen { zahl: werte.len(), aktiv: aktiv.min(werte.len() - 1), dpi })
    }
    pub fn werte(&self) -> &[i32] {
        &self.dpi[..self.zahl]
    }
    /// Neue Stufen verdoppeln die letzte, soweit die Maus das kann.
    pub fn mit_zahl(mut self, zahl: usize, max: i32) -> Stufen {
        let zahl = zahl.clamp(1, STUFEN_MAX);
        for i in 1..STUFEN_MAX {
            if i >= zahl {
                self.dpi[i] = 0;
            } else if i >= self.zahl {
                self.dpi[i] = (self.dpi[i - 1] * 2).min(max);
            }
        }
        (self.zahl, self.aktiv) = (zahl, self.aktiv.min(zahl - 1));
        self
    }
}

/// Was der Nutzer ändern möchte; None bleibt, wie es ist.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Wunsch {
    pub dpi: Option<i32>,
    pub hz: Option<i32>,
    pub stufen: Option<Stufen>,
    pub ruhe: Option<i32>,
    pub warnung: Option<i32>,
}
impl Wunsch {
    /// Nur, was sich vom Stand im Gerät unterscheidet
    pub fn ohne(self, w: &Werte) -> Wunsch {
        fn neu<T: PartialEq>(a: Option<T>, b: Option<T>) -> Option<T> {
            if a == b { None } else { a }
        }
        Wunsch { dpi: neu(self.dpi, w.dpi), hz: neu(self.hz, w.hz), stufen: neu(self.stufen, w.stufen), ruhe: neu(self.ruhe, w.ruhe), warnung: neu(self.warnung, w.warnung) }
    }
    pub fn text(&self) -> String {
        let stufen = self.stufen.map(|s| {
            let (werte, nr) = (s.werte().iter().map(|d| d.to_string()).collect::<Vec<_>>().join(" / "), s.aktiv + 1);
            tf!("DPI-Stufen {werte}, aktiv {nr}", "DPI stages {werte}, active {nr}")
        });
        let ruhe = self.ruhe.map(|r| {
            let m = r / 60;
            tf!("Ruhezustand nach {m} min", "sleep after {m} min")
        });
        [self.dpi.map(|d| format!("{d} DPI")), stufen, self.hz.map(|h| format!("{h} Hz")), ruhe, self.warnung.map(|p| tf!("Akkuwarnung ab {p} %", "battery warning at {p} %"))].into_iter().flatten().collect::<Vec<_>>().join(", ")
    }
}
/// Zur Wahl gestellte Zeiten in Sekunden; die Maus nimmt 60 bis 900
pub const RUHEZEITEN: [i32; 6] = [60, 120, 180, 300, 600, 900];
pub const WARNUNGEN: [i32; 5] = [5, 10, 15, 20, 25];

/// Mögliche DPI-Werte
#[derive(Clone, Default, PartialEq, Debug)]
pub enum Dpi {
    #[default]
    Keine,
    Liste(Vec<i32>),
    /// Von, bis, Schritt; aufsteigend
    Bereiche(Vec<(i32, i32, i32)>),
}
impl Dpi {
    pub fn grenzen(&self) -> Option<(i32, i32)> {
        match self {
            Dpi::Keine => None,
            Dpi::Liste(l) => Some((*l.iter().min()?, *l.iter().max()?)),
            Dpi::Bereiche(b) => Some((b.first()?.0, b.last()?.1)),
        }
    }
    /// Der nächste Wert, den das Gerät annimmt.
    pub fn passend(&self, dpi: i32) -> i32 {
        let nah = |werte: &mut dyn Iterator<Item = i32>| werte.min_by_key(|w| (w - dpi).abs()).unwrap_or(dpi);
        match self {
            Dpi::Keine => dpi,
            Dpi::Liste(l) => nah(&mut l.iter().copied()),
            Dpi::Bereiche(b) => nah(&mut b.iter().map(|&(von, bis, schritt)| {
                let s = schritt.max(1);
                von + ((dpi.clamp(von, bis) - von + s / 2) / s * s).min((bis - von) / s * s)
            })),
        }
    }
}

/// Eine Maus oder Tastatur; hinter einem Funkempfänger können mehrere stecken.
#[derive(Clone, PartialEq, Debug)]
pub struct Teilgeraet {
    pub nr: u8,
    /// Vom Gerät selbst gemeldet, sonst gilt der Name aus der Geräteliste
    pub name: Option<String>,
    pub art: Art,
    pub werte: Werte,
    pub dpi: Dpi,
    pub hz: Vec<i32>,
    /// Verrät das Gerät, was eingestellt ist?
    pub lesbar: bool,
}

/// Weg zum Gerät; in den Tests steht dahinter ein nachgebautes.
pub trait Leitung: Send {
    /// Länge der Ausgabeberichte einschließlich ihrer Nummer
    fn aus(&self) -> usize;
    fn schreiben(&self, p: &[u8]) -> Ergebnis<()>;
    fn lesen(&self, p: &mut [u8], ms: u32) -> Ergebnis<Option<usize>>;
    fn merkmal_setzen(&self, p: &[u8]) -> Ergebnis<()>;
    fn merkmal_holen(&self, p: &mut [u8]) -> Ergebnis<()>;
    fn pause(&self, ms: u64);
}
struct UeberUsb(Hid, usize);
impl Leitung for UeberUsb {
    fn aus(&self) -> usize {
        self.1
    }
    fn schreiben(&self, p: &[u8]) -> Ergebnis<()> {
        self.0.schreiben(p)
    }
    fn lesen(&self, p: &mut [u8], ms: u32) -> Ergebnis<Option<usize>> {
        self.0.lesen(p, ms)
    }
    fn merkmal_setzen(&self, p: &[u8]) -> Ergebnis<()> {
        self.0.merkmal_setzen(p)
    }
    fn merkmal_holen(&self, p: &mut [u8]) -> Ergebnis<()> {
        self.0.merkmal_holen(p)
    }
    fn pause(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

pub fn schlaeft() -> String {
    tx("Das Gerät schläft oder ist ausgeschaltet", "The device is asleep or switched off").into()
}
fn abgelehnt() -> String {
    tx("Das Gerät nimmt diesen Befehl nicht an", "The device does not accept this command").into()
}

/// Verspätete Antworten auf frühere Fragen wegwerfen, damit sie nicht als Antwort auf die nächste gelten.
fn leeren(l: &dyn Leitung) -> Ergebnis<()> {
    for _ in 0..64 {
        if l.lesen(&mut [0u8; 1100], 0)?.is_none() {
            break;
        }
    }
    Ok(())
}

/// Bis die passende Antwort kommt oder die Zeit um ist; andere Berichte, etwa Tastendrücke, fallen weg.
fn abwarten<T>(l: &dyn Leitung, ms: u64, mut passt: impl FnMut(&[u8]) -> Option<T>) -> Ergebnis<Option<T>> {
    let ende = Instant::now() + Duration::from_millis(ms);
    loop {
        let rest = ende.saturating_duration_since(Instant::now()).as_millis() as u32;
        let mut p = [0u8; 1100];
        match if rest == 0 { None } else { l.lesen(&mut p, rest)? } {
            None => return Ok(None),
            Some(n) => {
                if let Some(t) = passt(&p[..n]) {
                    return Ok(Some(t));
                }
            }
        }
    }
}

// ---- Razer ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hz {
    Keine,
    /// 125, 500 und 1000 Hz; Nummern der Vorgänge beim Lesen und Schreiben
    Alt(u8, u8),
    /// Höchste Rate; Nummer des Vorgangs beim zweiten Schreiben, 0 = es gibt keins
    Neu(i32, u8),
}

struct Razer {
    pid: u16,
    name: &'static str,
    /// Am Kabel; dasselbe Gerät meldet sich über Funk mit einer anderen Kennung
    kabel: bool,
    /// Nummer der Vorgänge, je nach Baureihe
    vorgang: u8,
    ablage: u8,
    /// 0 bei Tastaturen
    dpi: i32,
    hz: Hz,
    /// Nummer der Vorgänge zum Akku, 0 = ohne Akku
    akku: u8,
    laden: bool,
}
#[allow(clippy::too_many_arguments)]
const fn m(pid: u16, name: &'static str, kabel: bool, vorgang: u8, ablage: u8, dpi: i32, hz: Hz, akku: u8, laden: bool) -> Razer {
    Razer { pid, name, kabel, vorgang, ablage, dpi, hz, akku, laden }
}

/// Aus razermouse_driver.c, razerkbd_driver.c und den Gerätelisten von OpenRazer
#[rustfmt::skip]
const RAZER: &[Razer] = &[
    m(0x0024, "Mamba 2012", true, 0xFF, 0, 6400, Hz::Alt(0xFF, 0xFF), 0xFF, true),
    m(0x0025, "Mamba 2012", false, 0xFF, 0, 6400, Hz::Alt(0xFF, 0xFF), 0xFF, true),
    m(0x002F, "Imperator 2012", false, 0xFF, 1, 6400, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0032, "Ouroboros", false, 0xFF, 0, 8200, Hz::Alt(0xFF, 0xFF), 0xFF, true),
    m(0x0034, "Taipan", false, 0xFF, 0, 8200, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0039, "Orochi 2013", false, 0xFF, 1, 6400, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x003E, "Naga Epic Chroma", true, 0xFF, 0, 8200, Hz::Alt(0xFF, 0xFF), 0xFF, true),
    m(0x003F, "Naga Epic Chroma", false, 0xFF, 0, 8200, Hz::Alt(0xFF, 0xFF), 0xFF, true),
    m(0x0040, "Naga 2014", false, 0xFF, 0, 8200, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0043, "DeathAdder Chroma", false, 0xFF, 0, 10000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0044, "Mamba Chroma", true, 0xFF, 0, 16000, Hz::Alt(0xFF, 0x3F), 0xFF, true),
    m(0x0045, "Mamba Chroma", false, 0xFF, 0, 16000, Hz::Alt(0xFF, 0x3F), 0xFF, true),
    m(0x0046, "Mamba Tournament Edition", false, 0xFF, 0, 16000, Hz::Keine, 0x00, false),
    m(0x0048, "Orochi", true, 0xFF, 0, 8200, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x004C, "Diamondback Chroma", false, 0xFF, 0, 16000, Hz::Keine, 0x00, false),
    m(0x004F, "DeathAdder 2000", false, 0xFF, 0, 2000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0050, "Naga Hex V2", false, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x00, false),
    m(0x0053, "Naga Chroma", false, 0xFF, 0, 16000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0054, "DeathAdder 3500", false, 0xFF, 0, 3500, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0059, "Lancehead", true, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x3F, true),
    m(0x005A, "Lancehead", false, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x3F, true),
    m(0x005B, "Abyssus V2", false, 0xFF, 0, 5000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x005C, "DeathAdder Elite", false, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x00, false),
    m(0x005E, "Abyssus 2000", false, 0xFF, 0, 2000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x005F, "DeathAdder 2000", false, 0xFF, 0, 2000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0060, "Lancehead Tournament Edition", false, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x00, false),
    m(0x0062, "Atheris", false, 0x1F, 0, 7200, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x0064, "Basilisk", false, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x00, false),
    m(0x0065, "Basilisk Essential", false, 0x3F, 0, 6400, Hz::Alt(0x3F, 0x3F), 0x00, false),
    m(0x0067, "Naga Trinity", false, 0xFF, 0, 16000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x006A, "Abyssus Elite (D.Va Edition)", false, 0xFF, 0, 7200, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x006B, "Abyssus Essential", false, 0xFF, 0, 7200, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x006C, "Mamba Elite", false, 0x1F, 0, 16000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x006E, "DeathAdder Essential", false, 0xFF, 0, 6400, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x006F, "Lancehead Wireless", false, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x1F, true),
    m(0x0070, "Lancehead Wireless", true, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x1F, true),
    m(0x0071, "DeathAdder Essential (White Edition)", false, 0xFF, 0, 6400, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0072, "Mamba Wireless", false, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x3F, true),
    m(0x0073, "Mamba Wireless", true, 0x3F, 0, 16000, Hz::Alt(0x3F, 0x3F), 0x3F, true),
    m(0x0077, "Pro Click", false, 0x1F, 0, 16000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x0078, "Viper", false, 0xFF, 0, 16000, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x007A, "Viper Ultimate", true, 0xFF, 0, 20000, Hz::Alt(0xFF, 0xFF), 0xFF, true),
    m(0x007B, "Viper Ultimate", false, 0xFF, 0, 20000, Hz::Alt(0xFF, 0xFF), 0xFF, true),
    m(0x007C, "DeathAdder V2 Pro", true, 0x3F, 0, 20000, Hz::Alt(0x3F, 0x3F), 0x3F, true),
    m(0x007D, "DeathAdder V2 Pro", false, 0x3F, 0, 20000, Hz::Alt(0x3F, 0x3F), 0x3F, true),
    m(0x0080, "Pro Click", true, 0x1F, 0, 16000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x0083, "Basilisk X HyperSpeed", false, 0xFF, 0, 16000, Hz::Alt(0xFF, 0xFF), 0xFF, false),
    m(0x0084, "DeathAdder V2", false, 0x3F, 0, 20000, Hz::Alt(0x3F, 0x3F), 0x00, false),
    m(0x0085, "Basilisk V2", false, 0x1F, 0, 20000, Hz::Alt(0x1F, 0x1F), 0x00, false),
    m(0x0086, "Basilisk Ultimate", false, 0x1F, 0, 20000, Hz::Alt(0xFF, 0x1F), 0x1F, true),
    m(0x0088, "Basilisk Ultimate", false, 0x1F, 0, 20000, Hz::Alt(0xFF, 0x1F), 0x1F, true),
    m(0x008A, "Viper Mini", false, 0xFF, 0, 8500, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x008C, "DeathAdder V2 Mini", false, 0x3F, 0, 8500, Hz::Alt(0x3F, 0x3F), 0x00, false),
    m(0x008D, "Naga Left Handed Edition 2020", false, 0x1F, 0, 20000, Hz::Alt(0x1F, 0x1F), 0x00, false),
    m(0x008F, "Naga Pro", true, 0x1F, 0, 20000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x0090, "Naga Pro", false, 0x1F, 0, 20000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x0091, "Viper 8KHz", false, 0xFF, 0, 20000, Hz::Neu(8000, 0xFF), 0x00, false),
    m(0x0094, "Orochi V2", false, 0x1F, 0, 18000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x0095, "Orochi V2 (Bluetooth)", false, 0x1F, 0, 18000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x0096, "Naga X", false, 0x1F, 0, 18000, Hz::Alt(0x1F, 0x1F), 0x00, false),
    m(0x0098, "DeathAdder Essential (2021)", false, 0xFF, 0, 6400, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x0099, "Basilisk V3", false, 0x1F, 0, 26000, Hz::Alt(0x1F, 0x1F), 0x00, false),
    m(0x009A, "Pro Click Mini", false, 0x1F, 0, 12000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x009C, "DeathAdder V2 X HyperSpeed", false, 0x1F, 0, 14000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x009E, "Viper Mini SE", true, 0x1F, 0, 30000, Hz::Neu(1000, 0x1F), 0x1F, true),
    m(0x009F, "Viper Mini SE", false, 0x1F, 0, 30000, Hz::Neu(8000, 0x1F), 0x1F, true),
    m(0x00A1, "DeathAdder V2 Lite", false, 0x1F, 0, 8500, Hz::Alt(0x1F, 0x1F), 0x00, false),
    m(0x00A3, "Cobra", false, 0xFF, 0, 8500, Hz::Alt(0xFF, 0xFF), 0x00, false),
    m(0x00A5, "Viper V2 Pro", true, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00A6, "Viper V2 Pro", false, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00A7, "Naga V2 Pro", true, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00A8, "Naga V2 Pro", false, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00AA, "Basilisk V3 Pro", true, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00AB, "Basilisk V3 Pro", false, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00AF, "Cobra Pro", true, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00B0, "Cobra Pro", false, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00B2, "DeathAdder V3", false, 0x1F, 0, 30000, Hz::Neu(8000, 0x1F), 0x00, false),
    m(0x00B3, "HyperPolling Wireless Dongle", false, 0x1F, 0, 30000, Hz::Neu(8000, 0xFF), 0x1F, true),
    m(0x00B4, "Naga V2 HyperSpeed", false, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x00B6, "DeathAdder V3 Pro", true, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00B7, "DeathAdder V3 Pro", false, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00B8, "Viper V3 HyperSpeed", false, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x00B9, "Basilisk V3 X HyperSpeed", false, 0x1F, 0, 18000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x00BE, "DeathAdder V4 Pro", true, 0x1F, 0, 45000, Hz::Neu(8000, 0x1F), 0x1F, true),
    m(0x00BF, "DeathAdder V4 Pro", false, 0x1F, 0, 45000, Hz::Neu(8000, 0x1F), 0x1F, true),
    m(0x00C0, "Viper V3 Pro", true, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00C1, "Viper V3 Pro", false, 0x1F, 0, 35000, Hz::Neu(8000, 0x1F), 0x1F, true),
    m(0x00C2, "DeathAdder V3 Pro", true, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00C3, "DeathAdder V3 Pro", false, 0x1F, 0, 35000, Hz::Neu(8000, 0xFF), 0x1F, true),
    m(0x00C4, "DeathAdder V3 HyperSpeed", true, 0x1F, 0, 26000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00C5, "DeathAdder V3 HyperSpeed", false, 0x1F, 0, 26000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00C7, "Pro Click V2 Vertical Edition", true, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00C8, "Pro Click V2 Vertical Edition", false, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00CB, "Basilisk V3 35K", false, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x00, false),
    m(0x00CC, "Basilisk V3 Pro 35K", true, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00CD, "Basilisk V3 Pro 35K", false, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00D0, "Pro Click V2", true, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00D1, "Pro Click V2", false, 0x1F, 0, 30000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00D3, "Basilisk Mobile", true, 0x1F, 0, 18000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x00D4, "Basilisk Mobile", false, 0x1F, 0, 18000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x00D6, "Basilisk V3 Pro 35K Phantom Green Edition", true, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00D7, "Basilisk V3 Pro 35K Phantom Green Edition", false, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00DA, "Cobra HyperSpeed", false, 0x1F, 0, 26000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00DB, "Cobra HyperSpeed", false, 0x1F, 0, 26000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00DE, "Viper V3 Pro SE", true, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00DF, "Viper V3 Pro SE", false, 0x1F, 0, 35000, Hz::Alt(0x1F, 0x1F), 0x1F, true),
    m(0x00E0, "Orochi V2 (2026)", false, 0x1F, 0, 18000, Hz::Alt(0x1F, 0x1F), 0x1F, false),
    m(0x00E5, "Viper V4 Pro", true, 0x1F, 0, 50000, Hz::Neu(8000, 0x1F), 0x1F, true),
    m(0x00E6, "Viper V4 Pro", false, 0x1F, 0, 50000, Hz::Neu(8000, 0x1F), 0x1F, true),
    m(0x0258, "BlackWidow V3 Mini HyperSpeed", true, 0x1F, 0, 0, Hz::Keine, 0x1F, true),
    m(0x0271, "BlackWidow V3 Mini HyperSpeed", false, 0x9F, 0, 0, Hz::Keine, 0x9F, true),
    m(0x025A, "BlackWidow V3 Pro", true, 0x3F, 0, 0, Hz::Keine, 0x3F, true),
    m(0x025C, "BlackWidow V3 Pro", false, 0x9F, 0, 0, Hz::Keine, 0x9F, true),
    m(0x026B, "Huntsman V2 Tenkeyless", true, 0x1F, 0, 0, Hz::Neu(8000, 0), 0, false),
    m(0x026C, "Huntsman V2", true, 0x1F, 0, 0, Hz::Neu(8000, 0), 0, false),
    m(0x0287, "BlackWidow V4", true, 0x1F, 0, 0, Hz::Neu(8000, 0), 0, false),
    m(0x028D, "BlackWidow V4 Pro", true, 0x1F, 0, 0, Hz::Neu(8000, 0), 0, false),
    m(0x0290, "DeathStalker V2 Pro", false, 0x9F, 0, 0, Hz::Keine, 0x9F, true),
    m(0x0292, "DeathStalker V2 Pro", true, 0x1F, 0, 0, Hz::Keine, 0x1F, true),
    m(0x0296, "DeathStalker V2 Pro TKL", false, 0x9F, 0, 0, Hz::Keine, 0x9F, true),
    m(0x0298, "DeathStalker V2 Pro TKL", true, 0x1F, 0, 0, Hz::Keine, 0x1F, true),
    m(0x02A5, "BlackWidow V4 75%", true, 0x1F, 0, 0, Hz::Neu(8000, 0), 0, false),
    m(0x02B9, "BlackWidow V4 Mini HyperSpeed", true, 0x1F, 0, 0, Hz::Keine, 0x1F, true),
    m(0x02BA, "BlackWidow V4 Mini HyperSpeed", false, 0x9F, 0, 0, Hz::Keine, 0x9F, true),
    m(0x02CD, "Joro", true, 0x1F, 0, 0, Hz::Keine, 0x1F, true),
    m(0x02D2, "BlackWidow V4 Low Profile TKL HyperSpeed", false, 0x9F, 0, 0, Hz::Neu(1000, 0), 0x9F, true),
    m(0x02D4, "BlackWidow V4 Low Profile TKL HyperSpeed", true, 0x1F, 0, 0, Hz::Neu(1000, 0), 0x1F, true),
    m(0x02D5, "BlackWidow V4 TKL HyperSpeed", false, 0x9F, 0, 0, Hz::Neu(1000, 0), 0x9F, true),
    m(0x02D7, "BlackWidow V4 TKL HyperSpeed", true, 0x1F, 0, 0, Hz::Neu(1000, 0), 0x1F, true),
];

/// Kennung und die Nummern der Vorgänge für DPI-Stufen, Ruhezustand und Akkuwarnung, 0 = gibt es nicht.
/// Aus razermouse_driver.c von OpenRazer
#[rustfmt::skip]
const RAZER_MEHR: &[(u16, u8, u8, u8)] = &[
    (0x0024, 0, 0xFF, 0xFF), (0x0025, 0, 0xFF, 0xFF), (0x0032, 0, 0xFF, 0xFF), (0x003E, 0, 0xFF, 0xFF), (0x003F, 0, 0xFF, 0xFF),
    (0x0044, 0, 0xFF, 0xFF), (0x0045, 0, 0xFF, 0xFF), (0x0048, 0, 0xFF, 0xFF), (0x0059, 0xFF, 0xFF, 0xFF), (0x005A, 0xFF, 0xFF, 0xFF),
    (0x0060, 0xFF, 0, 0), (0x0062, 0xFF, 0xFF, 0xFF), (0x0065, 0xFF, 0, 0), (0x006F, 0xFF, 0xFF, 0xFF), (0x0070, 0xFF, 0xFF, 0xFF),
    (0x0072, 0, 0xFF, 0xFF), (0x0073, 0, 0xFF, 0xFF), (0x0077, 0x1F, 0xFF, 0xFF), (0x0078, 0xFF, 0, 0), (0x007A, 0xFF, 0xFF, 0xFF),
    (0x007B, 0xFF, 0xFF, 0xFF), (0x007C, 0xFF, 0xFF, 0xFF), (0x007D, 0xFF, 0xFF, 0xFF), (0x0080, 0x1F, 0xFF, 0xFF), (0x0083, 0xFF, 0xFF, 0xFF),
    (0x0086, 0, 0xFF, 0xFF), (0x0088, 0, 0xFF, 0xFF), (0x008A, 0xFF, 0, 0), (0x008C, 0xFF, 0, 0), (0x008F, 0x1F, 0x1F, 0x1F),
    (0x0090, 0x1F, 0x1F, 0x1F), (0x0091, 0xFF, 0, 0), (0x0094, 0x1F, 0xFF, 0xFF), (0x0095, 0x1F, 0xFF, 0xFF), (0x0096, 0xFF, 0, 0),
    (0x0099, 0xFF, 0, 0), (0x009A, 0x1F, 0x1F, 0x1F), (0x009C, 0x1F, 0x1F, 0xFF), (0x009E, 0x1F, 0x1F, 0x1F), (0x009F, 0x1F, 0x1F, 0x1F),
    (0x00A1, 0xFF, 0, 0), (0x00A3, 0xFF, 0, 0), (0x00A5, 0x1F, 0x1F, 0xFF), (0x00A6, 0x1F, 0x1F, 0xFF), (0x00A7, 0x1F, 0x1F, 0x1F),
    (0x00A8, 0x1F, 0x1F, 0x1F), (0x00AA, 0x1F, 0x1F, 0xFF), (0x00AB, 0x1F, 0x1F, 0xFF), (0x00AF, 0x1F, 0x1F, 0xFF), (0x00B0, 0x1F, 0x1F, 0xFF),
    (0x00B2, 0x1F, 0, 0), (0x00B3, 0x1F, 0x1F, 0xFF), (0x00B4, 0x1F, 0x1F, 0xFF), (0x00B6, 0x1F, 0x1F, 0x1F), (0x00B7, 0x1F, 0x1F, 0x1F),
    (0x00B8, 0x1F, 0x1F, 0x1F), (0x00B9, 0x1F, 0x1F, 0x1F), (0x00BE, 0x1F, 0x1F, 0x1F), (0x00BF, 0x1F, 0x1F, 0x1F), (0x00C0, 0x1F, 0x1F, 0x1F),
    (0x00C1, 0x1F, 0x1F, 0x1F), (0x00C2, 0x1F, 0x1F, 0x1F), (0x00C3, 0x1F, 0x1F, 0x1F), (0x00C4, 0x1F, 0x1F, 0x1F), (0x00C5, 0x1F, 0x1F, 0x1F),
    (0x00C7, 0x1F, 0x1F, 0x1F), (0x00C8, 0x1F, 0x1F, 0x1F), (0x00CB, 0x1F, 0, 0), (0x00CC, 0x1F, 0x1F, 0xFF), (0x00CD, 0x1F, 0x1F, 0xFF),
    (0x00D0, 0x1F, 0x1F, 0x1F), (0x00D1, 0x1F, 0x1F, 0x1F), (0x00D3, 0x1F, 0x1F, 0x1F), (0x00D4, 0x1F, 0x1F, 0x1F), (0x00D6, 0x1F, 0x1F, 0xFF),
    (0x00D7, 0x1F, 0x1F, 0xFF), (0x00DA, 0x1F, 0x1F, 0xFF), (0x00DB, 0x1F, 0x1F, 0x1F), (0x00DE, 0x1F, 0x1F, 0x1F), (0x00DF, 0x1F, 0x1F, 0x1F),
    (0x00E0, 0x1F, 0xFF, 0xFF), (0x00E5, 0x1F, 0x1F, 0x1F), (0x00E6, 0x1F, 0x1F, 0x1F),
];

const RAZER_LAENGE: usize = 91;

/// Feature-Bericht: vorn die Berichtsnummer 0, dann 90 Bytes mit einer Prüfsumme an vorletzter Stelle.
fn razer_paket(vorgang: u8, klasse: u8, befehl: u8, groesse: u8, daten: &[u8]) -> [u8; RAZER_LAENGE] {
    let mut p = [0u8; RAZER_LAENGE];
    (p[2], p[6], p[7], p[8]) = (vorgang, groesse, klasse, befehl);
    p[9..9 + daten.len()].copy_from_slice(daten);
    p[89] = p[3..89].iter().fold(0, |a, b| a ^ b);
    p
}

fn razer_fragen(l: &dyn Leitung, vorgang: u8, klasse: u8, befehl: u8, groesse: u8, daten: &[u8]) -> Ergebnis<[u8; 80]> {
    let p = razer_paket(vorgang, klasse, befehl, groesse, daten);
    let mut letzter = None;
    for _ in 0..3 {
        l.merkmal_setzen(&p)?;
        for _ in 0..25 {
            l.pause(4);
            let mut a = [0u8; RAZER_LAENGE];
            // Solange das Funkgerät noch antwortet, kann das Abholen scheitern
            if let Err(e) = l.merkmal_holen(&mut a) {
                letzter = Some(e);
                continue;
            }
            // Auch andere Programme fragen das Gerät; nur die eigene Antwort zählt
            if (a[2], a[7], a[8]) != (vorgang, klasse, befehl) {
                continue;
            }
            match a[1] {
                2 => return Ok(a[9..89].try_into().unwrap()),
                3 | 5 => return Err(abgelehnt()),
                4 => return Err(schlaeft()),
                _ => {}
            }
        }
    }
    Err(letzter.unwrap_or_else(schlaeft))
}

const RAZER_NEU: [(i32, u8); 7] = [(125, 0x40), (250, 0x20), (500, 0x10), (1000, 8), (2000, 4), (4000, 2), (8000, 1)];
const RAZER_ALT: [(i32, u8); 3] = [(125, 8), (500, 2), (1000, 1)];

/// Kennt dieses Modell den Befehl nicht, fehlt nur diese Angabe.
fn wenn_bekannt<T>(e: Ergebnis<T>) -> Ergebnis<Option<T>> {
    match e {
        Ok(t) => Ok(Some(t)),
        Err(e) if e == abgelehnt() => Ok(None),
        Err(e) => Err(e),
    }
}

/// Antwort: Ablage, aktive Stufe ab 1, Zahl der Stufen, dann je Stufe Nummer, X, Y und zwei leere Bytes.
fn razer_stufen(a: &[u8; 80]) -> Option<Stufen> {
    let zahl = a[2] as usize;
    if !(1..=STUFEN_MAX).contains(&zahl) {
        return None;
    }
    let werte: Vec<i32> = a[3..].chunks_exact(7).take(zahl).map(|s| u16::from_be_bytes([s[1], s[2]]) as i32).collect();
    // Die Nummern in den Stufen zählen je nach Programm, das sie schrieb, ab 0 oder ab 1; die aktive zählt immer ab 1
    let aktiv = (a[1] as usize).saturating_sub(1);
    Stufen::aus(&werte, aktiv)
}

impl Razer {
    fn mehr(&self) -> (u8, u8, u8) {
        RAZER_MEHR.iter().find(|m| m.0 == self.pid).map_or((0, 0, 0), |m| (m.1, m.2, m.3))
    }

    fn raten(&self) -> Vec<i32> {
        match self.hz {
            Hz::Keine => vec![],
            Hz::Alt(..) => RAZER_ALT.map(|r| r.0).to_vec(),
            // 250 Hz kennt OpenRazer nur bei den Tastaturen
            Hz::Neu(max, _) => RAZER_NEU.iter().map(|r| r.0).filter(|&r| r <= max && (r != 250 || self.dpi == 0)).collect(),
        }
    }

    fn lesen(&self, l: &dyn Leitung) -> Ergebnis<Werte> {
        let mut w = Werte::default();
        if self.dpi > 0 {
            let a = razer_fragen(l, self.vorgang, 0x04, 0x85, 7, &[self.ablage])?;
            w.dpi = Some(u16::from_be_bytes([a[1], a[2]]) as i32).filter(|d| *d > 0);
        }
        w.hz = match self.hz {
            Hz::Keine => None,
            Hz::Alt(v, _) => {
                let a = razer_fragen(l, v, 0x00, 0x85, 1, &[])?;
                RAZER_ALT.iter().find(|r| r.1 == a[0]).map(|r| r.0)
            }
            Hz::Neu(..) => {
                let v = if self.vorgang == 0x9F { 0x9F } else { 0x1F };
                let a = razer_fragen(l, v, 0x00, 0xC0, 1, &[])?;
                RAZER_NEU.iter().find(|r| r.1 == a[1]).map(|r| r.0)
            }
        };
        if self.akku > 0 {
            let a = razer_fragen(l, self.akku, 0x07, 0x80, 2, &[])?;
            w.akku = Some((a[1] as i32 * 100 + 127) / 255);
            if self.laden {
                w.laedt = razer_fragen(l, self.akku, 0x07, 0x84, 2, &[])?[1] == 1;
            }
        }
        let (stufen, ruhe, warnung) = self.mehr();
        if stufen > 0 {
            w.stufen = wenn_bekannt(razer_fragen(l, stufen, 0x04, 0x86, 0x26, &[1]))?.and_then(|a| razer_stufen(&a));
        }
        if ruhe > 0 {
            w.ruhe = wenn_bekannt(razer_fragen(l, ruhe, 0x07, 0x83, 2, &[]))?.map(|a| u16::from_be_bytes([a[0], a[1]]) as i32).filter(|r| *r > 0);
        }
        if warnung > 0 {
            w.warnung = wenn_bekannt(razer_fragen(l, warnung, 0x07, 0x81, 1, &[]))?.map(|a| (a[0] as i32 * 100 + 127) / 255).filter(|p| *p > 0);
        }
        Ok(w)
    }

    fn setzen(&self, l: &dyn Leitung, w: &Wunsch) -> Ergebnis<()> {
        let (dpi, hz) = (w.dpi, w.hz);
        let (stufen, ruhe, warnung) = self.mehr();
        if let Some(s) = w.stufen.filter(|_| stufen > 0) {
            let mut d = vec![1, s.aktiv as u8 + 1, s.zahl as u8];
            for (i, dpi) in s.werte().iter().enumerate() {
                let [h, n] = ((*dpi).clamp(100, self.dpi) as u16).to_be_bytes();
                d.extend([i as u8, h, n, h, n, 0, 0]);
            }
            razer_fragen(l, stufen, 0x04, 0x06, 0x26, &d)?;
        }
        if let Some(r) = w.ruhe.filter(|_| ruhe > 0) {
            razer_fragen(l, ruhe, 0x07, 0x03, 2, &(r.clamp(60, 900) as u16).to_be_bytes())?;
        }
        if let Some(p) = w.warnung.filter(|_| warnung > 0) {
            // 5 % sind 0x0C, 25 % sind 0x3F
            razer_fragen(l, warnung, 0x07, 0x01, 1, &[(p * 255 / 100).clamp(0x0C, 0x3F) as u8])?;
        }
        if let Some(d) = dpi.filter(|_| self.dpi > 0) {
            let [h, n] = (d.clamp(100, self.dpi) as u16).to_be_bytes();
            razer_fragen(l, self.vorgang, 0x04, 0x05, 7, &[1, h, n, h, n, 0, 0])?;
        }
        let Some(hz) = hz else { return Ok(()) };
        let code = |liste: &[(i32, u8)]| liste.iter().find(|r| r.0 == hz).map(|r| r.1).ok_or_else(abgelehnt);
        match self.hz {
            Hz::Keine => {}
            Hz::Alt(_, v) => drop(razer_fragen(l, v, 0x00, 0x05, 1, &[code(&RAZER_ALT)?])?),
            Hz::Neu(_, zweiter) => {
                let (c, v) = (code(&RAZER_NEU)?, if self.vorgang == 0x9F { 0x9F } else { 0x1F });
                razer_fragen(l, v, 0x00, 0x40, 2, &[0, c])?;
                if zweiter > 0 {
                    razer_fragen(l, zweiter, 0x00, 0x40, 2, &[1, c])?;
                }
            }
        }
        Ok(())
    }
}

// ---- Logitech ----

/// Kennung dieses Programms in jeder Anfrage; die Antwort trägt sie auch
const HIDPP_WIR: u8 = 0x0A;
const HIDPP_LANG: u8 = 0x11;
const HIDPP_MS: u64 = 500;
/// Funkempfänger für eine oder mehrere Mäuse und Tastaturen
const LOGITECH_EMPFAENGER: [u16; 17] = [0xC52B, 0xC532, 0xC534, 0xC52F, 0xC539, 0xC53A, 0xC53D, 0xC53F, 0xC541, 0xC542, 0xC543, 0xC545, 0xC546, 0xC547, 0xC548, 0xC54D, 0xC517];

/// Funktionen, nach denen gefragt wird; ihre Plätze unterscheiden sich von Gerät zu Gerät
const HIDPP_NAME: usize = 0;
const HIDPP_AKKU: usize = 1;
const HIDPP_SPANNUNG: usize = 2;
const HIDPP_AKKU_NEU: usize = 3;
const HIDPP_DPI: usize = 4;
const HIDPP_DPI_NEU: usize = 5;
const HIDPP_HZ: usize = 6;
const HIDPP_HZ_NEU: usize = 7;
const HIDPP: [u16; 8] = [0x0005, 0x1000, 0x1001, 0x1004, 0x2201, 0x2202, 0x8060, 0x8061];

/// Ein Gerät mit HID++ 2.0
struct Logi {
    nr: u8,
    plaetze: [u8; HIDPP.len()],
    name: Option<String>,
    art: Art,
    dpi: Dpi,
    hz: Vec<i32>,
}

/// None, wenn keine Antwort kommt: Unter dieser Nummer ist nichts da, oder es schläft.
fn hidpp(l: &dyn Leitung, nr: u8, platz: u8, funktion: u8, daten: &[u8]) -> Ergebnis<Option<[u8; 16]>> {
    let mut p = [0u8; 20];
    p[..4].copy_from_slice(&[HIDPP_LANG, nr, platz, funktion | HIDPP_WIR]);
    p[4..4 + daten.len()].copy_from_slice(daten);
    leeren(l)?;
    l.schreiben(&p)?;
    abwarten(l, HIDPP_MS, |a| {
        if a.len() < 20 || a[1] != nr {
            return None;
        }
        match (a[2], a[3], a[4]) {
            (x, f, _) if x == platz && f == funktion | HIDPP_WIR => Some(Ok(a[4..20].try_into().unwrap())),
            (0xFF | 0x8F, x, f) if x == platz && f == funktion | HIDPP_WIR => Some(Err(abgelehnt())),
            _ => None,
        }
    })?.transpose()
}

/// DPI-Angaben der Maus: einzelne Werte, oder dazwischen ein Schritt, gekennzeichnet durch die obersten drei Bits.
fn hidpp_dpi(b: &[u8]) -> Dpi {
    let mut zahlen = b.chunks_exact(2).map(|z| u16::from_be_bytes([z[0], z[1]]) as i32).take_while(|z| *z != 0);
    let (mut werte, mut bereiche): (Vec<i32>, Vec<(i32, i32, i32)>) = (vec![], vec![]);
    while let Some(z) = zahlen.next() {
        if z >> 13 != 7 {
            werte.push(z);
        } else if let (Some(von), Some(bis)) = (werte.pop(), zahlen.next()) {
            bereiche.push((von, bis.max(von), (z & 0x1FFF).max(1)));
            // Der letzte Wert kann der Anfang des nächsten Bereichs sein
            werte.push(bis);
        }
    }
    if bereiche.is_empty() {
        return if werte.is_empty() { Dpi::Keine } else { Dpi::Liste(werte) };
    }
    werte.retain(|w| !bereiche.iter().any(|b| (b.0..=b.1).contains(w)));
    bereiche.extend(werte.iter().map(|&w| (w, w, 1)));
    bereiche.sort_unstable();
    Dpi::Bereiche(bereiche)
}

/// Akkustand aus der Spannung, nach der Tabelle von Solaar.
fn akku_aus_spannung(mv: i32) -> i32 {
    const T: [(i32, i32); 13] = [(3500, 0), (3579, 2), (3646, 5), (3671, 10), (3717, 20), (3751, 30), (3778, 40), (3811, 50), (3859, 60), (3922, 70), (3989, 80), (4067, 90), (4186, 100)];
    crate::konfig::kurvenwert(&T, mv as f64).round() as i32
}

impl Logi {
    /// Fragt einmal alles ab, was sich nicht ändert.
    fn kennenlernen(l: &dyn Leitung, nr: u8) -> Ergebnis<Option<Logi>> {
        // Ältere Geräte ohne HID++ 2.0 lehnen das ab
        const PROBE: u8 = 0x5A;
        match hidpp(l, nr, 0, 0x10, &[0, 0, PROBE]) {
            Ok(Some(a)) if a[2] == PROBE && a[0] >= 2 => {}
            Ok(_) => return Ok(None),
            Err(e) if e == abgelehnt() => return Ok(None),
            Err(e) => return Err(e),
        }
        let mut g = Logi { nr, plaetze: [0; HIDPP.len()], name: None, art: Art::Weitere, dpi: Dpi::Keine, hz: vec![] };
        for (platz, f) in g.plaetze.iter_mut().zip(HIDPP) {
            *platz = hidpp(l, nr, 0, 0, &f.to_be_bytes())?.ok_or_else(schlaeft)?[0];
        }
        let frage = |was: usize, funktion: u8, daten: &[u8]| hidpp(l, nr, g.plaetze[was], funktion, daten)?.ok_or_else(schlaeft);
        if g.plaetze[HIDPP_NAME] > 0 {
            let laenge = frage(HIDPP_NAME, 0, &[])?[0] as usize;
            let mut name = vec![];
            while name.len() < laenge {
                name.extend(frage(HIDPP_NAME, 0x10, &[name.len() as u8])?);
            }
            name.truncate(laenge);
            let name: String = String::from_utf8_lossy(&name).chars().filter(|c| !c.is_control()).collect();
            let art = match frage(HIDPP_NAME, 0x20, &[])?[0] {
                0 | 2 => Art::Tastatur,
                3..=5 => Art::Maus,
                _ => Art::Weitere,
            };
            (g.name, g.art) = (Some(name.trim().into()).filter(|n: &String| !n.is_empty()), art);
        }
        let frage = |was: usize, funktion: u8, daten: &[u8]| hidpp(l, nr, g.plaetze[was], funktion, daten)?.ok_or_else(schlaeft);
        // Die Liste kann über mehrere Seiten gehen; zwei Nullen beenden sie
        let liste = |was: usize, funktion: u8, ab: usize| -> Ergebnis<Dpi> {
            let mut alles = vec![];
            for seite in 0..16u8 {
                alles.extend(&frage(was, funktion, &[0, 0, seite])?[ab..]);
                if alles.ends_with(&[0, 0]) {
                    break;
                }
            }
            Ok(hidpp_dpi(&alles))
        };
        let dpi = if g.plaetze[HIDPP_DPI_NEU] > 0 { liste(HIDPP_DPI_NEU, 0x20, 3)? } else if g.plaetze[HIDPP_DPI] > 0 { liste(HIDPP_DPI, 0x10, 1)? } else { Dpi::Keine };
        let hz = if g.plaetze[HIDPP_HZ_NEU] > 0 {
            let a = frage(HIDPP_HZ_NEU, 0x10, &[])?;
            let maske = u16::from_be_bytes([a[0], a[1]]);
            (0..7).filter(|i| maske >> i & 1 == 1).map(|i| 125 << i).collect()
        } else if g.plaetze[HIDPP_HZ] > 0 {
            let maske = frage(HIDPP_HZ, 0, &[])?[0];
            [8, 4, 2, 1].into_iter().filter(|ms| maske >> (ms - 1) & 1 == 1).map(|ms| 1000 / ms).collect()
        } else {
            vec![]
        };
        (g.dpi, g.hz) = (dpi, hz);
        Ok(Some(g))
    }

    fn frage(&self, l: &dyn Leitung, was: usize, funktion: u8, daten: &[u8]) -> Ergebnis<[u8; 16]> {
        hidpp(l, self.nr, self.plaetze[was], funktion, daten)?.ok_or_else(schlaeft)
    }

    fn lesen(&self, l: &dyn Leitung) -> Ergebnis<Werte> {
        let mut w = Werte::default();
        let gibt = |was: usize| self.plaetze[was] > 0;
        let laedt = |status: u8| (1..=4).contains(&status);
        if gibt(HIDPP_AKKU_NEU) {
            let a = self.frage(l, HIDPP_AKKU_NEU, 0x10, &[])?;
            // Manche Geräte kennen nur vier Stufen
            let stufe = match a[1] { 8 => 90, 4 => 50, 2 => 20, 1 => 5, _ => 0 };
            (w.akku, w.laedt) = (Some(if a[0] > 0 { a[0] as i32 } else { stufe }).filter(|a| *a > 0), laedt(a[2]));
        } else if gibt(HIDPP_SPANNUNG) {
            let a = self.frage(l, HIDPP_SPANNUNG, 0, &[])?;
            (w.akku, w.laedt) = (Some(akku_aus_spannung(u16::from_be_bytes([a[0], a[1]]) as i32)), a[2] & 0x80 != 0);
        } else if gibt(HIDPP_AKKU) {
            let a = self.frage(l, HIDPP_AKKU, 0, &[])?;
            (w.akku, w.laedt) = (Some(a[0] as i32).filter(|a| *a > 0), laedt(a[2]));
        }
        w.akku = w.akku.map(|a| a.min(100));
        // Null heißt: Es gilt die Vorgabe, die dahinter steht
        let zahl = |a: &[u8; 16]| Some(match u16::from_be_bytes([a[1], a[2]]) { 0 => u16::from_be_bytes([a[3], a[4]]), d => d } as i32).filter(|d| *d > 0);
        if gibt(HIDPP_DPI_NEU) {
            w.dpi = zahl(&self.frage(l, HIDPP_DPI_NEU, 0x50, &[0])?);
        } else if gibt(HIDPP_DPI) {
            w.dpi = zahl(&self.frage(l, HIDPP_DPI, 0x20, &[0])?);
        }
        if gibt(HIDPP_HZ_NEU) {
            w.hz = Some(self.frage(l, HIDPP_HZ_NEU, 0x20, &[])?[0]).filter(|i| *i < 7).map(|i| 125 << i);
        } else if gibt(HIDPP_HZ) {
            w.hz = Some(self.frage(l, HIDPP_HZ, 0x10, &[])?[0] as i32).filter(|ms| *ms > 0).map(|ms| 1000 / ms);
        }
        Ok(w)
    }

    fn setzen(&self, l: &dyn Leitung, dpi: Option<i32>, hz: Option<i32>) -> Ergebnis<()> {
        if let Some(d) = dpi {
            let [h, n] = (d as u16).to_be_bytes();
            if self.plaetze[HIDPP_DPI_NEU] > 0 {
                // Der Rest des Pakets behält seinen Wert: getrennte Y-Richtung nur, wo es sie gibt, und die Abhebehöhe
                let a = self.frage(l, HIDPP_DPI_NEU, 0x50, &[0])?;
                let y = if a[5..9] == [0; 4] { [0, 0] } else { [h, n] };
                self.frage(l, HIDPP_DPI_NEU, 0x60, &[0, h, n, y[0], y[1], a[9]])?;
            } else if self.plaetze[HIDPP_DPI] > 0 {
                self.frage(l, HIDPP_DPI, 0x30, &[0, h, n])?;
            }
        }
        if let Some(hz) = hz.filter(|hz| self.hz.contains(hz)) {
            if self.plaetze[HIDPP_HZ_NEU] > 0 {
                self.frage(l, HIDPP_HZ_NEU, 0x30, &[(hz / 125).ilog2() as u8])?;
            } else if self.plaetze[HIDPP_HZ] > 0 {
                self.frage(l, HIDPP_HZ, 0x20, &[(1000 / hz) as u8])?;
            }
        }
        Ok(())
    }
}

// ---- Corsair ----

/// Kennung, Name, höchste DPI-Zahl (0 = Tastatur), Funkempfänger
#[rustfmt::skip]
const CORSAIR: &[(u16, &str, i32, bool)] = &[
    (0x1B70, "M55 RGB Pro", 12400, false),
    (0x1B4C, "Ironclaw RGB Wireless", 18000, false), (0x1B66, "Ironclaw RGB Wireless", 18000, true),
    (0x1B80, "Dark Core RGB Pro", 18000, false), (0x1B81, "Dark Core RGB Pro", 18000, true),
    (0x1B7E, "Dark Core RGB Pro SE", 18000, false), (0x1B7F, "Dark Core RGB Pro SE", 18000, true),
    (0x1B5E, "Harpoon RGB Wireless", 10000, false), (0x1B65, "Harpoon RGB Wireless", 10000, true),
    (0x1BAC, "Katar Pro XT", 18000, false), (0x1B93, "Katar Pro", 12400, false), (0x1BE3, "Scimitar RGB Elite", 18000, false),
    (0x1B89, "K95 RGB Platinum XT", 0, false), (0x1B6E, "K57 RGB Wireless", 0, false), (0x1B62, "K57 RGB Wireless", 0, true),
    (0x1BA0, "K60 RGB Pro", 0, false), (0x1BAD, "K60 RGB Pro Low Profile", 0, false), (0x1B8D, "K60 RGB Pro SE", 0, false), (0x1B83, "K60 Pro", 0, false), (0x1BC7, "K60 Pro TKL", 0, false),
    (0x1BA4, "K55 RGB Pro", 0, false), (0x1BA1, "K55 RGB Pro XT", 0, false), (0x1B7C, "K100 RGB", 0, false), (0x1B7D, "K100 RGB", 0, false), (0x1BC5, "K100 RGB", 0, false),
    (0x1BAF, "K65 RGB Mini", 0, false), (0x1B73, "K70 RGB TKL", 0, false), (0x1BB9, "K70 RGB TKL Champion", 0, false), (0x1BB3, "K70 RGB Pro", 0, false), (0x1BD4, "K70 RGB Pro", 0, false),
    (0x2B0A, "K70 Core RGB", 0, false), (0x1BFF, "K70 Core RGB", 0, false), (0x1BFD, "K70 Core RGB", 0, false),
];
const BRAGI_SETZEN: u8 = 1;
const BRAGI_LESEN: u8 = 2;
const BRAGI_HZ: u8 = 0x01;
const BRAGI_AKKU: u8 = 0x0F;
const BRAGI_LADEN: u8 = 0x10;
const BRAGI_DPI: [u8; 2] = [0x21, 0x22];
const BRAGI_HZ_MAX: u8 = 0x96;

/// Ergebnis None: Das Gerät kennt diese Eigenschaft nicht.
fn bragi(l: &dyn Leitung, funk: bool, befehl: u8, was: u8, wert: u16) -> Ergebnis<Option<i32>> {
    let mut p = vec![0u8; l.aus().max(8)];
    let [n, h] = wert.to_le_bytes();
    // Nach der Berichtsnummer; hinter einem Empfänger sitzt das Gerät auf Platz 1
    p[1..7].copy_from_slice(&[8 | funk as u8, befehl, was, 0, n, h]);
    leeren(l)?;
    l.schreiben(&p)?;
    let a = abwarten(l, 400, |a| (a.len() >= 7 && a[0] == 0 && a[2] == befehl).then(|| (a[3], a[4] as i32 | (a[5] as i32) << 8 | (a[6] as i32) << 16)))?;
    match a.ok_or_else(schlaeft)? {
        (0, w) => Ok(Some(w)),
        (5, _) => Ok(None),
        _ => Err(abgelehnt()),
    }
}

fn corsair_lesen(l: &dyn Leitung, g: &(u16, &str, i32, bool)) -> Ergebnis<Werte> {
    let frage = |was| bragi(l, g.3, BRAGI_LESEN, was, 0);
    let mut w = Werte { hz: frage(BRAGI_HZ)?.filter(|i| (1..=7).contains(i)).map(|i| 125 << (i - 1)), ..Default::default() };
    if g.2 > 0 {
        w.dpi = frage(BRAGI_DPI[0])?.filter(|d| *d > 0);
    }
    // Ohne Akku kommt hier „unbekannt“
    if let Some(a) = frage(BRAGI_AKKU).unwrap_or(None).filter(|a| (1..=1000).contains(a)) {
        (w.akku, w.laedt) = (Some(a / 10), frage(BRAGI_LADEN).unwrap_or(None) == Some(1));
    }
    Ok(w)
}

fn corsair_setzen(l: &dyn Leitung, g: &(u16, &str, i32, bool), dpi: Option<i32>, hz: Option<i32>) -> Ergebnis<()> {
    let setzen = |was, wert: i32| bragi(l, g.3, BRAGI_SETZEN, was, wert as u16)?.map(|_| ()).ok_or_else(abgelehnt);
    if let Some(d) = dpi.filter(|_| g.2 > 0) {
        for was in BRAGI_DPI {
            setzen(was, d)?;
        }
    }
    match hz {
        Some(hz) => setzen(BRAGI_HZ, (hz / 125).ilog2() as i32 + 1),
        None => Ok(()),
    }
}

// ---- ASUS ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum Bau {
    Einfach,
    /// Die DPI-Zahl steht halbiert im Speicher
    Doppelt,
    /// Werte an anderer Stelle
    Zwei,
}
/// Kennung, Name, Zahl der DPI-Stufen, kleinste und größte Zahl, Schritt, Bauart
#[rustfmt::skip]
const ASUS: &[(u16, &str, u8, (i32, i32, i32), Bau)] = &[
    (0x1816, "ROG GX860 Buzzard", 2, (100, 8200, 100), Bau::Einfach), (0x1845, "ROG Gladius II", 2, (100, 12000, 100), Bau::Einfach),
    (0x1877, "ROG Gladius II Origin", 2, (100, 12000, 100), Bau::Doppelt), (0x18CD, "ROG Gladius II Origin PNK LTD", 2, (100, 12000, 100), Bau::Doppelt),
    (0x1958, "ROG Chakram Core", 4, (100, 16000, 100), Bau::Doppelt), (0x18E3, "ROG Chakram", 4, (100, 16000, 100), Bau::Doppelt), (0x18E5, "ROG Chakram", 4, (100, 16000, 100), Bau::Doppelt),
    (0x1A18, "ROG Chakram X", 4, (100, 36000, 100), Bau::Doppelt), (0x1A1A, "ROG Chakram X", 4, (100, 36000, 100), Bau::Doppelt),
    (0x1A92, "ROG Harpe Ace", 4, (100, 36000, 50), Bau::Einfach), (0x1A66, "ROG Keris Wireless AimPoint", 4, (100, 36000, 50), Bau::Einfach), (0x1A68, "ROG Keris Wireless AimPoint", 4, (100, 36000, 50), Bau::Einfach),
    (0x195C, "ROG Keris", 4, (100, 16000, 100), Bau::Doppelt), (0x195E, "ROG Keris Wireless", 4, (100, 16000, 100), Bau::Doppelt), (0x1960, "ROG Keris Wireless", 4, (100, 16000, 100), Bau::Doppelt),
    (0x1846, "ROG Pugio", 2, (100, 7200, 100), Bau::Einfach), (0x1977, "ROG Spatha X", 4, (100, 19000, 50), Bau::Einfach), (0x1979, "ROG Spatha X", 4, (100, 19000, 50), Bau::Einfach),
    (0x18B4, "ROG Strix Carry", 2, (100, 7200, 100), Bau::Einfach), (0x1847, "ROG Strix Impact", 2, (100, 5000, 100), Bau::Einfach), (0x18E1, "ROG Strix Impact II", 4, (200, 6200, 100), Bau::Einfach),
    (0x1947, "ROG Strix Impact II Wireless", 4, (100, 16000, 100), Bau::Einfach), (0x1949, "ROG Strix Impact II Wireless", 4, (100, 16000, 100), Bau::Einfach), (0x1A88, "ROG Strix Impact III", 4, (100, 12000, 50), Bau::Zwei),
    (0x1A9B, "TUF Gaming M3 Gen II", 4, (100, 8000, 100), Bau::Einfach), (0x1A03, "TUF Gaming M4 Air", 4, (100, 16000, 100), Bau::Einfach),
];
const RATEN: [i32; 4] = [125, 250, 500, 1000];

fn asus_fragen(l: &dyn Leitung, befehl: u16, daten: &[u8]) -> Ergebnis<Vec<u8>> {
    let mut p = vec![0u8; l.aus().max(65)];
    p[1..3].copy_from_slice(&befehl.to_le_bytes());
    p[3..3 + daten.len()].copy_from_slice(daten);
    leeren(l)?;
    l.schreiben(&p)?;
    let a = abwarten(l, 500, |a| {
        let code = a.get(1..3)?;
        // Die Antwort wiederholt den Befehl; 0xAAFF meldet, dass die Maus schläft
        (a.len() >= 33 && (code == befehl.to_le_bytes() || code == [0xFF, 0xAA])).then(|| a[1..].to_vec())
    })?.ok_or_else(schlaeft)?;
    if a[..2] == [0xFF, 0xAA] { Err(schlaeft()) } else { Ok(a) }
}

/// Welche DPI-Stufe gerade gilt; Mäuse, die es nicht verraten, zählen als erste Stufe.
fn asus_stufe(l: &dyn Leitung, stufen: u8) -> Ergebnis<u8> {
    let a = asus_fragen(l, 0x0012, &[])?;
    Ok(a.get(11).map_or(0, |s| s.saturating_sub(1)).min(stufen - 1))
}

type Asus = (u16, &'static str, u8, (i32, i32, i32), Bau);
fn asus_lesen(l: &dyn Leitung, g: &Asus) -> Ergebnis<Werte> {
    let stufe = asus_stufe(l, g.2)? as usize;
    let a = asus_fragen(l, 0x0412, &[0])?;
    let zahl = |i: usize| u16::from_le_bytes([a[i], a[i + 1]]) as i32;
    let dpi = (zahl(4 + stufe * 2) * 50 + 50) * if g.4 == Bau::Doppelt { 2 } else { 1 };
    let rate = if g.4 == Bau::Zwei { (a[12] & 7) as usize } else { zahl(4 + g.2 as usize * 2) as usize };
    Ok(Werte { dpi: Some(dpi).filter(|d| (g.3 .0..=g.3 .1).contains(d)), hz: RATEN.get(rate).copied(), ..Default::default() })
}

fn asus_setzen(l: &dyn Leitung, g: &Asus, dpi: Option<i32>, hz: Option<i32>) -> Ergebnis<()> {
    let setzen = |feld: u8, wert: i32| asus_fragen(l, 0x3151, &[feld, 0, wert as u8, (wert >> 8) as u8]);
    if let Some(d) = dpi {
        setzen(asus_stufe(l, g.2)?, (if g.4 == Bau::Doppelt { d / 2 } else { d } - 50) / 50)?;
    }
    if let Some(i) = hz.and_then(|hz| RATEN.iter().position(|r| *r == hz)) {
        setzen(g.2, i as i32)?;
    }
    asus_fragen(l, 0x0350, &[]).map(|_| ())
}

// ---- SteelSeries ----

/// Kennung, Name, Fassung der Befehle, DPI: feste Liste oder Bereich mit Schritt
#[rustfmt::skip]
const STEELSERIES: &[(u16, &str, u8, Result<[i32; 8], (i32, i32, i32)>)] = &[
    (0x1388, "Kinzu V3", 1, Ok(RIVAL100)), (0x1366, "Kinzu V2 Pro", 1, Ok(KINZU)), (0x1378, "Kinzu V2", 1, Ok(KINZU)),
    (0x1702, "Rival 100", 1, Ok(RIVAL100)), (0x170A, "Rival 100", 1, Ok(RIVAL100)), (0x170B, "Rival 100", 1, Ok(RIVAL100)), (0x170C, "Rival 100", 1, Ok(RIVAL100)), (0x1814, "Rival 105", 1, Ok(RIVAL100)),
    (0x1384, "Rival", 1, Err((50, 6500, 50))), (0x1392, "Rival", 1, Err((50, 6500, 50))), (0x1394, "Rival", 1, Err((50, 6500, 50))), (0x1710, "Rival 300", 1, Err((50, 6500, 50))), (0x1712, "Rival 300", 1, Err((50, 6500, 50))),
    (0x1714, "Rival 300", 1, Err((50, 6500, 50))), (0x1716, "Rival 300", 1, Err((50, 6500, 50))), (0x1718, "Rival 300", 1, Err((50, 6500, 50))), (0x171A, "Rival 300", 1, Err((50, 6500, 50))), (0x171C, "Rival 300", 1, Err((50, 6500, 50))),
    (0x1369, "Sensei Raw", 1, Err((90, 5670, 90))), (0x1720, "Rival 310", 2, Err((100, 12000, 100))), (0x1722, "Sensei 310", 2, Err((100, 12000, 100))),
    (0x1724, "Rival 600", 3, Err((100, 12000, 100))), (0x172B, "Rival 650", 4, Err((100, 12000, 100))), (0x1726, "Rival 650", 4, Err((100, 12000, 100))),
];
const RIVAL100: [i32; 8] = [250, 500, 1000, 1250, 1500, 1750, 2000, 4000];
/// Vier Stufen; der Rest ist leer
const KINZU: [i32; 8] = [400, 800, 1600, 3200, 0, 0, 0, 0];

type Steel = (u16, &'static str, u8, Result<[i32; 8], (i32, i32, i32)>);
fn steel_stufen(g: &Steel) -> Dpi {
    match &g.3 {
        Ok(l) => Dpi::Liste(l.iter().copied().filter(|d| *d > 0).collect()),
        Err(b) => Dpi::Bereiche(vec![*b]),
    }
}

/// Alle Befehle für die erste DPI-Stufe und die Abtastrate, zuletzt der zum Speichern in der Maus.
fn steel_befehle(g: &Steel, dpi: Option<i32>, hz: Option<i32>) -> Vec<Vec<u8>> {
    let mut v = vec![];
    if let Some(d) = dpi {
        let w = match &g.3 {
            // In der Maus stehen sie von hinten nach vorn
            Ok(l) => l.iter().filter(|x| **x > 0).count() - l.iter().position(|x| *x == d).unwrap_or(0),
            Err((_, _, schritt)) => (d / schritt - 1).max(0) as usize,
        } as u8;
        v.push(match g.2 {
            1 => vec![0x03, 1, w],
            2 => vec![0x53, 0, 1, w, 0, 0, 0x42],
            3 => vec![0x03, 0, 1, w, 0, 0x42],
            _ => vec![0x15, 1, w],
        });
    }
    if let Some(hz) = hz {
        let teiler = (1000 / hz) as u8;
        let stufe = teiler.ilog2() as u8 + 1;
        v.push(match g.2 {
            1 => vec![0x04, 0, stufe],
            2 => vec![0x54, 0, teiler],
            3 => vec![0x04, 0, teiler],
            _ => vec![0x17, 0, stufe],
        });
    }
    if !v.is_empty() {
        v.push(vec![if g.2 == 2 { 0x59 } else { 0x09 }]);
    }
    v
}

fn steel_setzen(l: &dyn Leitung, g: &Steel, dpi: Option<i32>, hz: Option<i32>) -> Ergebnis<()> {
    for b in steel_befehle(g, dpi, hz) {
        let mut p = vec![0u8; l.aus().max(33)];
        p[1..=b.len()].copy_from_slice(&b);
        l.pause(20);
        l.schreiben(&p)?;
    }
    Ok(())
}

// ---- Gemeinsam ----

enum Modell {
    Razer(&'static Razer),
    Logitech { empfaenger: bool, da: Vec<Logi>, gesucht: Option<Instant> },
    Corsair(&'static (u16, &'static str, i32, bool), Option<Vec<i32>>),
    Asus(&'static Asus),
    Steel(&'static Steel),
}

fn modell(vid: u16, pid: u16) -> Option<Modell> {
    Some(match vid {
        0x1532 => Modell::Razer(RAZER.iter().find(|g| g.pid == pid)?),
        0x1B1C => Modell::Corsair(CORSAIR.iter().find(|g| g.0 == pid)?, None),
        0x0B05 => Modell::Asus(ASUS.iter().find(|g| g.0 == pid)?),
        0x1038 => Modell::Steel(STEELSERIES.iter().find(|g| g.0 == pid)?),
        // Hier entscheidet die Schnittstelle, nicht das Modell; das Gerät nennt sich selbst
        0x046D => Modell::Logitech { empfaenger: LOGITECH_EMPFAENGER.contains(&pid), da: vec![], gesucht: None },
        _ => return None,
    })
}

impl Modell {
    /// Taugt diese Schnittstelle für die Befehle? Größer ist besser, 0 = nein.
    fn eignung(&self, a: &HidAngaben) -> u8 {
        let eigene = a.seite >= 0xFF00;
        match self {
            Modell::Razer(_) => if a.merkmal == RAZER_LAENGE { 1 + ((a.seite, a.nutzung) == (1, 2)) as u8 } else { 0 },
            Modell::Logitech { .. } => (matches!((a.seite, a.nutzung & 0xFF), (0xFF00 | 0xFF43, 2)) && a.ein == 20 && a.aus == 20) as u8,
            Modell::Corsair(..) => if a.seite == 0xFF42 && a.aus >= 8 && a.ein >= 7 { 1 + (a.nutzung == 1) as u8 } else { 0 },
            Modell::Asus(_) => (a.seite == 0xFF01 && a.aus >= 64 && a.ein >= 64) as u8,
            Modell::Steel(_) => if a.aus >= 33 { 1 + eigene as u8 } else { 0 },
        }
    }
}

/// Name und Art, wenn sich dieses Gerät ansprechen lässt; das dritte Feld ist wahr, wenn es am Kabel hängt.
pub fn bekannt(vid: u16, pid: u16, teile: &[HidAngaben], art: Option<Art>) -> Option<(String, Art, bool)> {
    let m = modell(vid, pid)?;
    if !teile.iter().any(|t| m.eignung(t) > 0) {
        return None;
    }
    let maus = |ja: bool| if ja { Art::Maus } else { Art::Tastatur };
    Some(match m {
        Modell::Razer(g) => (format!("Razer {}", g.name), maus(g.dpi > 0), g.kabel),
        Modell::Corsair(g, _) => (format!("Corsair {}", g.1), maus(g.2 > 0), !g.3),
        Modell::Asus(g) => (format!("ASUS {}", g.1), Art::Maus, false),
        Modell::Steel(g) => (format!("SteelSeries {}", g.1), Art::Maus, false),
        Modell::Logitech { empfaenger: true, .. } => (tx("Logitech Funkempfänger", "Logitech receiver").into(), art.unwrap_or(Art::Maus), false),
        // Headsets sprechen dieselbe Sprache, sind hier aber nicht gemeint
        Modell::Logitech { .. } => (crate::geraete::benennen("Logitech", teile.iter().map(|t| t.produkt.as_str()).find(|p| !p.trim().is_empty()).unwrap_or(""), crate::geraete::art_name(art?)), art?, false),
    })
}

/// Programm des Herstellers, das dieselben Geräte bedient: seine Prozesse und sein Name.
const PROGRAMME: [(u16, &[&str], &str); 5] = [
    (0x1532, &["RazerAppEngine.exe", "Razer Synapse 3.exe", "Razer Synapse Service.exe"], "Razer Synapse"),
    (0x046D, &["lghub_agent.exe", "lghub.exe"], "Logitech G HUB"),
    (0x1B1C, &["iCUE.exe"], "Corsair iCUE"),
    (0x0B05, &["ArmouryCrate.Service.exe", "ArmouryCrate.UserSessionHelper.exe"], "Armoury Crate"),
    (0x1038, &["SteelSeriesGG.exe", "SteelSeriesEngine.exe"], "SteelSeries GG"),
];
/// Ein Bit je Programm; `erstes` ist die Stelle des ersten
pub fn programm_bit(exe: &str, erstes: u32) -> u32 {
    PROGRAMME.iter().position(|p| p.1.iter().any(|e| e.eq_ignore_ascii_case(exe))).map_or(0, |i| erstes << i)
}
/// Name des laufenden Programms, das diesem Gerät in die Quere käme.
pub fn stoert(id: &str, laufende: u32, erstes: u32) -> Option<&'static str> {
    let vid = id.strip_prefix(VORSATZ).and_then(|k| u16::from_str_radix(k.get(..4)?, 16).ok())?;
    PROGRAMME.iter().enumerate().find(|(i, p)| p.0 == vid && laufende & erstes << i != 0).map(|(_, p)| p.2)
}

/// Wie lange eine Einstellung hält; je Hersteller verschieden.
pub fn haltbarkeit(id: &str, stufen: bool) -> &'static str {
    if stufen {
        return tx("Die Stufen werden in der Maus gespeichert. Mit der DPI-Taste an der Maus schaltest du sie um.", "The stages are stored in the mouse. The DPI button on the mouse switches between them.");
    }
    match id.strip_prefix(VORSATZ).and_then(|k| k.get(..4)) {
        Some("0b05" | "1038") => tx("Die Werte werden in der Maus gespeichert.", "The values are stored in the mouse."),
        Some("1532") => tx("Die DPI-Zahl wird in der Maus abgelegt. Die Taste für DPI-Stufen an der Maus gilt weiter.", "The DPI value is stored in the mouse. The DPI button on the mouse keeps working."),
        _ => tx("Nach dem Aus- und Einschalten kann wieder das gelten, was im Gerät gespeichert ist.", "After switching off and on, the device may return to what is stored in it."),
    }
}

pub struct Eingabe {
    /// Mögliche Schnittstellen, die beste zuerst
    wege: Vec<Box<dyn Leitung>>,
    modell: Modell,
}

impl Eingabe {
    pub fn neu(id: &str, name: &str) -> Ergebnis<Eingabe> {
        let teile: Vec<HidAngaben> = hid_teile(id).collect();
        let modell = teile.first().and_then(|a| modell(a.vid, a.pid)).ok_or_else(|| tf!("{name} ist nicht angeschlossen", "{name} is not connected"))?;
        let mut teile: Vec<(u8, HidAngaben)> = teile.into_iter().map(|a| (modell.eignung(&a), a)).filter(|t| t.0 > 0).collect();
        teile.sort_by_key(|t| std::cmp::Reverse(t.0));
        let (mut wege, mut fehler): (Vec<Box<dyn Leitung>>, _) = (vec![], String::new());
        for (_, a) in &teile {
            let h = if matches!(modell, Modell::Razer(_)) { Hid::nur_merkmale(&a.pfad, name) } else { Hid::pfad(&a.pfad, name) };
            match h {
                Ok(h) => wege.push(Box::new(UeberUsb(h, a.aus))),
                Err(e) => fehler = e,
            }
        }
        if wege.is_empty() { Err(fehler) } else { Ok(Eingabe { wege, modell }) }
    }

    pub fn lesen(&mut self) -> Ergebnis<Vec<Teilgeraet>> {
        // Antwortet eine Schnittstelle, bleibt es bei ihr
        let mut fehler = String::new();
        for i in 0..self.wege.len() {
            match lesen(self.wege[i].as_ref(), &mut self.modell) {
                Ok(v) => {
                    self.wege.swap(0, i);
                    return Ok(v);
                }
                Err(e) => fehler = if fehler.is_empty() { e } else { fehler },
            }
        }
        Err(fehler)
    }

    /// Schreibt die Werte und liest nach, ob das Gerät sie übernommen hat.
    pub fn setzen(&mut self, nr: u8, w: &Wunsch) -> Ergebnis<()> {
        let (dpi, hz) = (w.dpi, w.hz);
        let l = self.wege[0].as_ref();
        match &self.modell {
            Modell::Razer(g) => g.setzen(l, w)?,
            Modell::Logitech { da, .. } => da.iter().find(|g| g.nr == nr).ok_or_else(schlaeft)?.setzen(l, dpi, hz).map_err(profilspeicher)?,
            Modell::Corsair(g, _) => corsair_setzen(l, g, dpi, hz)?,
            Modell::Asus(g) => asus_setzen(l, g, dpi, hz)?,
            Modell::Steel(g) => return steel_setzen(l, g, dpi, hz),
        }
        l.pause(150);
        let logitech = matches!(self.modell, Modell::Logitech { .. });
        let jetzt = self.lesen()?.into_iter().find(|t| t.nr == nr).ok_or_else(schlaeft)?.werte;
        if w.ohne(&jetzt) != Wunsch::default() {
            let e = tx("Das Gerät hat die Werte nicht übernommen", "The device did not take over the values").to_string();
            return Err(if logitech { profilspeicher(e) } else { e });
        }
        Ok(())
    }
}

fn profilspeicher(e: String) -> String {
    tf!("{e}. Logitech-Mäuse mit eigenem Profilspeicher folgen meist diesem; ausschalten lässt er sich in G HUB.", "{e}. Logitech mice with onboard memory usually follow that; it can be switched off in G HUB.")
}

fn lesen(l: &dyn Leitung, modell: &mut Modell) -> Ergebnis<Vec<Teilgeraet>> {
    let eins = |art, werte, dpi, hz| vec![Teilgeraet { nr: 0, name: None, art, werte, dpi, hz, lesbar: true }];
    Ok(match modell {
        Modell::Razer(g) => {
            let w = g.lesen(l)?;
            if g.dpi > 0 { eins(Art::Maus, w, Dpi::Bereiche(vec![(100, g.dpi, 50)]), g.raten()) } else { eins(Art::Tastatur, w, Dpi::Keine, g.raten()) }
        }
        Modell::Corsair(g, raten) => {
            let w = corsair_lesen(l, g)?;
            let raten = raten.get_or_insert_with(|| {
                let max = bragi(l, g.3, BRAGI_LESEN, BRAGI_HZ_MAX, 0).unwrap_or(None).filter(|m| (1..=7).contains(m)).unwrap_or(4);
                if w.hz.is_some() { (0..max).map(|i| 125 << i).collect() } else { vec![] }
            }).clone();
            if g.2 > 0 && w.dpi.is_some() { eins(Art::Maus, w, Dpi::Bereiche(vec![(100, g.2, 50)]), raten) } else { eins(if g.2 > 0 { Art::Maus } else { Art::Tastatur }, w, Dpi::Keine, raten) }
        }
        Modell::Asus(g) => eins(Art::Maus, asus_lesen(l, g)?, Dpi::Bereiche(vec![g.3]), RATEN.to_vec()),
        Modell::Steel(g) => vec![Teilgeraet { nr: 0, name: None, art: Art::Maus, werte: Werte::default(), dpi: steel_stufen(g), hz: RATEN.to_vec(), lesbar: false }],
        Modell::Logitech { empfaenger, da, gesucht } => {
            // Alle Plätze durchzufragen dauert; dazwischen kommen nur die bekannten dran
            if da.is_empty() || gesucht.is_none_or(|t| t.elapsed() > Duration::from_secs(120)) {
                *gesucht = Some(Instant::now());
                for nr in if *empfaenger { 1..=6 } else { 0xFF..=0xFF } {
                    if !da.iter().any(|g| g.nr == nr) {
                        // Ein Gerät, das mittendrin einschläft, kommt beim nächsten Mal dran
                        da.extend(Logi::kennenlernen(l, nr).or_else(|e| if e == schlaeft() || e == abgelehnt() { Ok(None) } else { Err(e) })?);
                    }
                }
            }
            let mut fehler = schlaeft();
            let mut v = vec![];
            for g in da.iter().filter(|g| g.art != Art::Weitere) {
                match g.lesen(l) {
                    Ok(werte) => v.push(Teilgeraet { nr: g.nr, name: g.name.as_ref().map(|n| crate::geraete::benennen("Logitech", n, "")), art: g.art, werte, dpi: g.dpi.clone(), hz: g.hz.clone(), lesbar: true }),
                    Err(e) => fehler = e,
                }
            }
            if v.is_empty() {
                return Err(fehler);
            }
            v
        }
    })
}

/// Beispiele für Bilder der Oberfläche.
pub fn muster() -> Vec<crate::kern::Eingabestand> {
    let eins = |id: &str, name: &str, art, werte, dpi, hz: &[i32], hinweis: Option<String>| crate::kern::Eingabestand {
        id: id.into(),
        name: name.into(),
        teil: Some(Teilgeraet { nr: 0, name: None, art, werte, dpi, hz: hz.to_vec(), lesbar: true }),
        hinweis,
    };
    vec![
        eins("eingabe:1532:00b7", "Razer DeathAdder V3 Pro", Art::Maus, Werte { akku: Some(76), laedt: false, dpi: Some(1600), hz: Some(1000), stufen: Stufen::aus(&[800, 1600, 3200], 1), ruhe: Some(300), warnung: Some(15) }, Dpi::Bereiche(vec![(100, 35000, 50)]), &[125, 500, 1000], None),
        eins("eingabe:1b1c:1b62", "Corsair K57 RGB Wireless", Art::Tastatur, Werte { akku: Some(41), laedt: true, ..Default::default() }, Dpi::Keine, &[], Some(schlaeft())),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::VecDeque, sync::Mutex};

    /// Nachgebautes Gerät: Auf jeden geschriebenen Bericht folgt, was `antwort` liefert.
    struct Attrappe {
        aus: usize,
        geschrieben: Mutex<Vec<Vec<u8>>>,
        bereit: Mutex<VecDeque<Vec<u8>>>,
        antwort: Box<dyn Fn(&[u8]) -> Vec<Vec<u8>> + Send + Sync>,
    }
    impl Attrappe {
        fn neu(aus: usize, antwort: impl Fn(&[u8]) -> Vec<Vec<u8>> + Send + Sync + 'static) -> Attrappe {
            Attrappe { aus, geschrieben: Default::default(), bereit: Default::default(), antwort: Box::new(antwort) }
        }
        fn letzter(&self) -> Vec<u8> {
            self.geschrieben.lock().unwrap().last().unwrap().clone()
        }
    }
    impl Leitung for Attrappe {
        fn aus(&self) -> usize {
            self.aus
        }
        fn schreiben(&self, p: &[u8]) -> Ergebnis<()> {
            self.geschrieben.lock().unwrap().push(p.to_vec());
            self.bereit.lock().unwrap().extend((self.antwort)(p));
            Ok(())
        }
        fn lesen(&self, p: &mut [u8], _: u32) -> Ergebnis<Option<usize>> {
            Ok(self.bereit.lock().unwrap().pop_front().map(|a| {
                p[..a.len()].copy_from_slice(&a);
                a.len()
            }))
        }
        fn merkmal_setzen(&self, p: &[u8]) -> Ergebnis<()> {
            self.schreiben(p)
        }
        fn merkmal_holen(&self, p: &mut [u8]) -> Ergebnis<()> {
            let mut b = self.bereit.lock().unwrap();
            let a = if b.len() > 1 { b.pop_front() } else { b.front().cloned() }.ok_or("leer")?;
            p.copy_from_slice(&a);
            Ok(())
        }
        fn pause(&self, _: u64) {}
    }

    fn razer(pid: u16) -> &'static Razer {
        RAZER.iter().find(|g| g.pid == pid).unwrap()
    }

    #[test]
    fn razer_pakete() {
        let p = razer_paket(0x1F, 0x07, 0x80, 2, &[]);
        assert_eq!((p.len(), p[0], p[1], p[2], p[6], p[7], p[8], p[89], p[90]), (91, 0, 0, 0x1F, 2, 7, 0x80, 0x85, 0));
        // Die Nummer des Vorgangs zählt nicht zur Prüfsumme
        assert_eq!(razer_paket(0xFF, 0x07, 0x80, 2, &[])[89], 0x85);
    }

    #[test]
    fn razer_lesen_und_setzen() {
        let l = Attrappe::neu(0, |p| {
            let mut a = p.to_vec();
            a[1] = 2;
            match (p[7], p[8]) {
                (4, 0x85) => a[10..14].copy_from_slice(&[0x06, 0x40, 0x06, 0x40]),
                (0, 0x85) => a[9] = 2,
                (7, 0x80) => a[10] = 0xFF,
                (7, 0x84) => a[10] = 1,
                (4, 0x86) => a[9..26].copy_from_slice(&[1, 2, 2, 1, 3, 0x20, 3, 0x20, 0, 0, 2, 6, 0x40, 6, 0x40, 0, 0]),
                (7, 0x83) => a[9..11].copy_from_slice(&[1, 0x2C]),
                (7, 0x81) => a[9] = 0x26,
                _ => {}
            }
            // Vorher noch „beschäftigt“ und die Antwort auf die Frage eines anderen Programms
            let (mut fremd, mut warten) = (a.clone(), a.clone());
            (fremd[8], warten[1]) = (0x99, 1);
            vec![fremd, warten, a]
        });
        let g = razer(0x00B7);
        assert_eq!(g.lesen(&l).unwrap(), Werte { akku: Some(100), laedt: true, dpi: Some(1600), hz: Some(500), stufen: Stufen::aus(&[800, 1600], 1), ruhe: Some(300), warnung: Some(15) });
        l.bereit.lock().unwrap().clear();
        g.setzen(&l, &Wunsch { dpi: Some(800), ..Default::default() }).unwrap();
        assert_eq!(l.letzter()[6..16], [7, 4, 5, 1, 3, 0x20, 3, 0x20, 0, 0]);
        l.bereit.lock().unwrap().clear();
        g.setzen(&l, &Wunsch { hz: Some(1000), ..Default::default() }).unwrap();
        assert_eq!(l.letzter()[6..10], [1, 0, 5, 1]);
        l.bereit.lock().unwrap().clear();
        assert!(g.setzen(&l, &Wunsch { hz: Some(4000), ..Default::default() }).is_err());
        l.bereit.lock().unwrap().clear();
        g.setzen(&l, &Wunsch { stufen: Stufen::aus(&[400, 1600, 3200], 2), ..Default::default() }).unwrap();
        assert_eq!(l.letzter()[6..33], [0x26, 4, 6, 1, 3, 3, 0, 1, 0x90, 1, 0x90, 0, 0, 1, 6, 0x40, 6, 0x40, 0, 0, 2, 0x0C, 0x80, 0x0C, 0x80, 0, 0]);
        l.bereit.lock().unwrap().clear();
        g.setzen(&l, &Wunsch { ruhe: Some(600), ..Default::default() }).unwrap();
        assert_eq!(l.letzter()[6..11], [2, 7, 3, 2, 0x58]);
        for (p, roh) in [(5, 0x0C), (15, 0x26), (25, 0x3F)] {
            l.bereit.lock().unwrap().clear();
            g.setzen(&l, &Wunsch { warnung: Some(p), ..Default::default() }).unwrap();
            assert_eq!(l.letzter()[6..10], [1, 7, 1, roh]);
        }
    }

    #[test]
    fn stufen() {
        let s = Stufen::aus(&[800, 1600], 1).unwrap();
        assert_eq!(s.mit_zahl(4, 5000).werte(), [800, 1600, 3200, 5000]);
        assert_eq!(s.mit_zahl(1, 5000), Stufen::aus(&[800], 0).unwrap());
        assert!(Stufen::aus(&[], 0).is_none() && Stufen::aus(&[800, 0], 0).is_none());
        // Zu viele Stufen oder gar keine: lieber nichts zeigen als Unsinn
        let mut a = [0u8; 80];
        assert!(razer_stufen(&a).is_none());
        a[2] = 6;
        assert!(razer_stufen(&a).is_none());
        // So antwortet eine echte DeathAdder V3 Pro; nach dem Schreiben können die Nummern ab 0 zählen
        for ab in [0, 1] {
            a[..24].copy_from_slice(&[1, 2, 3, ab, 1, 0x90, 1, 0x90, 0, 0, ab + 1, 3, 0x20, 3, 0x20, 0, 0, ab + 2, 4, 0xB0, 4, 0xB0, 0, 0]);
            assert_eq!(razer_stufen(&a), Stufen::aus(&[400, 800, 1200], 1));
        }
        for p in WARNUNGEN {
            assert_eq!((p * 255 / 100 * 100 + 127) / 255, p);
        }
        for m in RAZER_MEHR {
            assert!(razer(m.0).dpi > 0);
        }
        let w = Wunsch { stufen: Some(s), hz: Some(500), ..Default::default() };
        assert_eq!(w.ohne(&Werte { stufen: Some(s), ..Default::default() }), Wunsch { hz: Some(500), ..Default::default() });
    }

    /// Nur lesen, an der echten Maus: cargo test echte_razer -- --ignored --nocapture
    #[test]
    #[ignore]
    fn echte_razer() {
        for g in RAZER {
            let id = format!("{VORSATZ}1532:{:04x}", g.pid);
            if hid_teile(&id).next().is_some() {
                println!("{}: {:?}", g.name, Eingabe::neu(&id, g.name).and_then(|mut e| {
                    let w = e.lesen();
                    println!("Stufen roh: {:02x?}", razer_fragen(e.wege[0].as_ref(), g.mehr().0, 0x04, 0x86, 0x26, &[1]).map(|a| a[..40].to_vec()));
                    w
                }));
            }
        }
    }

    /// Ändert an der echten Maus eine gerade nicht aktive DPI-Stufe um 50 und stellt sie wieder her:
    /// cargo test echte_razer_stellen -- --ignored --nocapture
    #[test]
    #[ignore]
    fn echte_razer_stellen() {
        let g = RAZER.iter().find(|g| hid_teile(&format!("{VORSATZ}1532:{:04x}", g.pid)).next().is_some()).expect("keine Maus");
        let mut e = Eingabe::neu(&format!("{VORSATZ}1532:{:04x}", g.pid), g.name).unwrap();
        let alt = e.lesen().unwrap()[0].werte.stufen.unwrap();
        let i = (0..alt.zahl).rev().find(|i| *i != alt.aktiv).expect("nur eine Stufe");
        let mut neu = alt;
        neu.dpi[i] += 50;
        let stellen = |e: &mut Eingabe, s| e.setzen(0, &Wunsch { stufen: Some(s), ..Default::default() });
        let gestellt = stellen(&mut e, neu);
        let danach = e.lesen().map(|t| t[0].werte.stufen);
        let zurueck = stellen(&mut e, alt).or_else(|_| stellen(&mut e, alt));
        let ende = e.lesen().map(|t| t[0].werte.stufen);
        println!("vorher {alt:?}\ngestellt {gestellt:?}\ndanach {danach:?}\nzurück {zurueck:?}\nende {ende:?}");
        assert_eq!((gestellt, danach, zurueck, ende), (Ok(()), Ok(Some(neu)), Ok(()), Ok(Some(alt))));
    }

    #[test]
    fn razer_schlaeft() {
        let l = Attrappe::neu(0, |p| {
            let mut a = p.to_vec();
            a[1] = 4;
            vec![a]
        });
        assert_eq!(razer(0x00B7).lesen(&l), Err(schlaeft()));
    }

    #[test]
    fn razer_liste() {
        for (i, g) in RAZER.iter().enumerate() {
            assert!(RAZER[..i].iter().all(|x| x.pid != g.pid), "{:04x} doppelt", g.pid);
            assert!(g.dpi == 0 || (1000..=50000).contains(&g.dpi), "{}", g.name);
        }
        assert_eq!(razer(0x00B7).raten(), [125, 500, 1000]);
        assert_eq!(razer(0x026C).raten().len(), 7);
    }

    #[test]
    fn dpi_der_logitech_maeuse() {
        // 100 bis 25600 in Schritten von 50, wie bei der G502 X
        assert_eq!(hidpp_dpi(&[0, 100, 0xE0, 50, 0x64, 0, 0, 0]), Dpi::Bereiche(vec![(100, 25600, 50)]));
        assert_eq!(hidpp_dpi(&[1, 0x90, 3, 0x20, 0, 0]), Dpi::Liste(vec![400, 800]));
        // Zwei Bereiche hintereinander; der gemeinsame Wert gehört zu beiden
        let d = hidpp_dpi(&[0, 100, 0xE0, 1, 0, 200, 0xE0, 2, 1, 0xF4, 0, 0]);
        assert_eq!(d.grenzen(), Some((100, 500)));
        assert_eq!((d.passend(151), d.passend(332), d.passend(9000)), (151, 332, 500));
        assert_eq!(hidpp_dpi(&[0, 0]), Dpi::Keine);
    }

    /// Eine Logitech-Maus mit Akku, DPI und Abtastrate, hinter einem Empfänger auf Platz 2
    fn logitech() -> Attrappe {
        Attrappe::neu(20, |p| {
            let mut a = [0u8; 20];
            a[..4].copy_from_slice(&p[..4]);
            if p[1] != 2 {
                return vec![];
            }
            let d: &[u8] = match (p[2], p[3] >> 4) {
                (0, 1) => &[4, 2, p[6]],
                (0, 0) => match u16::from_be_bytes([p[4], p[5]]) { 0x0005 => &[3], 0x1004 => &[4], 0x2201 => &[5], 0x8060 => &[6], _ => &[0] },
                (3, 0) => &[4],
                (3, 1) => b"G305",
                (3, 2) => &[3],
                (4, 1) => &[64, 8, 0],
                (5, 1) => &[0, 0, 200, 0xE0, 50, 0x2E, 0xE0, 0, 0],
                (5, 2) => &[0, 0, 0, 3, 0x20],
                (6, 0) => &[0x8B],
                (6, 1) => &[1],
                (5, 3) | (6, 2) => &[],
                _ => {
                    a[2..5].copy_from_slice(&[0xFF, p[2], p[3]]);
                    return vec![a.to_vec()];
                }
            };
            a[4..4 + d.len()].copy_from_slice(d);
            // Mausbewegungen dazwischen dürfen nicht stören
            vec![vec![0x11, 2, 9, 0, 1], a.to_vec()]
        })
    }

    #[test]
    fn logitech_hinter_empfaenger() {
        let l = logitech();
        let mut m = Modell::Logitech { empfaenger: true, da: vec![], gesucht: None };
        let v = lesen(&l, &mut m).unwrap();
        assert_eq!(v.len(), 1);
        let t = &v[0];
        assert_eq!((t.nr, t.name.as_deref(), t.art, t.hz.as_slice()), (2, Some("Logitech G305"), Art::Maus, &[125, 250, 500, 1000][..]));
        assert_eq!(t.werte, Werte { akku: Some(64), laedt: false, dpi: Some(800), hz: Some(1000), ..Default::default() });
        assert_eq!(t.dpi, Dpi::Bereiche(vec![(200, 12000, 50)]));
        let Modell::Logitech { da, .. } = &m else { unreachable!() };
        da[0].setzen(&l, Some(1600), None).unwrap();
        assert_eq!(l.letzter()[..7], [0x11, 2, 5, 0x3A, 0, 6, 0x40]);
        da[0].setzen(&l, None, Some(500)).unwrap();
        assert_eq!(l.letzter()[..5], [0x11, 2, 6, 0x2A, 2]);
    }

    #[test]
    fn akkuspannung() {
        assert_eq!((akku_aus_spannung(4300), akku_aus_spannung(3811), akku_aus_spannung(3400)), (100, 50, 0));
    }

    #[test]
    fn corsair_bragi() {
        let l = Attrappe::neu(65, |p| {
            let mut a = vec![0u8; 65];
            (a[1], a[2]) = (p[1], p[2]);
            match (p[2], p[3]) {
                (2, 0x01) => a[4] = 4,
                (2, 0x0F) => a[4..6].copy_from_slice(&735u16.to_le_bytes()),
                (2, 0x21) => a[4..6].copy_from_slice(&1500u16.to_le_bytes()),
                (2, 0x10) => a[4] = 2,
                (2, _) => a[3] = 5,
                _ => {}
            }
            // Tastendruck mit anderer Berichtsnummer davor
            vec![vec![1, 0, 0, 0, 0, 0, 0, 0], a]
        });
        let g = CORSAIR.iter().find(|g| g.0 == 0x1B66).unwrap();
        assert_eq!(corsair_lesen(&l, g).unwrap(), Werte { akku: Some(73), laedt: false, dpi: Some(1500), hz: Some(1000), ..Default::default() });
        corsair_setzen(&l, g, Some(1600), None).unwrap();
        assert_eq!(l.letzter()[..7], [0, 9, 1, 0x22, 0, 0x40, 6]);
        corsair_setzen(&l, g, None, Some(500)).unwrap();
        assert_eq!(l.letzter()[1..6], [9, 1, 1, 0, 3]);
    }

    #[test]
    fn asus_maeuse() {
        let l = Attrappe::neu(65, |p| {
            let mut a = vec![0u8; 65];
            a[1..3].copy_from_slice(&p[1..3]);
            match p[1..3] {
                // Zweite Stufe aktiv
                [0x12, 0] => a[12] = 2,
                [0x12, 4] => {
                    a[5..13].copy_from_slice(&[7, 0, 15, 0, 31, 0, 63, 0]);
                    a[13] = 3;
                }
                _ => {}
            }
            vec![a]
        });
        let einfach = ASUS.iter().find(|g| g.0 == 0x1A03).unwrap();
        assert_eq!(asus_lesen(&l, einfach).unwrap(), Werte { dpi: Some(800), hz: Some(1000), ..Default::default() });
        let doppelt = ASUS.iter().find(|g| g.0 == 0x1958).unwrap();
        assert_eq!(asus_lesen(&l, doppelt).unwrap().dpi, Some(1600));
        asus_setzen(&l, doppelt, Some(3200), Some(500)).unwrap();
        let g = l.geschrieben.lock().unwrap();
        let ende: Vec<&[u8]> = g[g.len() - 3..].iter().map(|p| &p[..7]).collect();
        assert_eq!(ende, [&[0, 0x51, 0x31, 1, 0, 31, 0][..], &[0, 0x51, 0x31, 4, 0, 2, 0], &[0, 0x50, 3, 0, 0, 0, 0]]);
    }

    #[test]
    fn steelseries_befehle() {
        let g = |pid| STEELSERIES.iter().find(|g| g.0 == pid).unwrap();
        // In der Liste der Rival 100 steht die größte Zahl vorn
        assert_eq!(steel_befehle(g(0x1702), Some(4000), Some(1000)), [vec![3, 1, 1], vec![4, 0, 1], vec![9]]);
        assert_eq!(steel_befehle(g(0x1366), Some(400), None), [vec![3, 1, 4], vec![9]]);
        assert_eq!(steel_befehle(g(0x1720), Some(1600), Some(250)), [vec![0x53, 0, 1, 15, 0, 0, 0x42], vec![0x54, 0, 4], vec![0x59]]);
        assert_eq!(steel_befehle(g(0x1724), Some(1600), Some(125)), [vec![3, 0, 1, 15, 0, 0x42], vec![4, 0, 8], vec![9]]);
        assert_eq!(steel_befehle(g(0x1726), Some(100), Some(125)), [vec![0x15, 1, 0], vec![0x17, 0, 4], vec![9]]);
        assert!(steel_befehle(g(0x1726), None, None).is_empty());
        // Jeder Wert muss in ein Byte passen
        for g in STEELSERIES {
            let (min, max) = steel_stufen(g).grenzen().unwrap();
            assert!(min > 0 && matches!(g.3, Ok(_)) || (max / g.3.unwrap_err().2 - 1) < 256, "{}", g.1);
        }
    }

    #[test]
    fn erkennung() {
        let teil = |seite, nutzung, ein, aus, merkmal| HidAngaben { seite, nutzung, ein, aus, merkmal, ..Default::default() };
        let maus = [teil(1, 6, 9, 0, 0), teil(1, 2, 9, 0, 91)];
        assert_eq!(bekannt(0x1532, 0x00B7, &maus, Some(Art::Maus)), Some(("Razer DeathAdder V3 Pro".into(), Art::Maus, false)));
        assert_eq!(bekannt(0x1532, 0xFFFF, &maus, Some(Art::Maus)), None);
        assert_eq!(bekannt(0x1532, 0x00B7, &maus[..1], Some(Art::Maus)), None);
        // Ein Headset von Logitech ist weder Maus noch Tastatur
        let lang = [teil(0xFF00, 2, 20, 20, 0)];
        assert!(bekannt(0x046D, 0x0AB5, &lang, None).is_none() && bekannt(0x046D, 0xC539, &lang, None).is_some());
        assert_eq!(stoert("eingabe:1532:00b7", programm_bit("razerappengine.exe", 64), 64), Some("Razer Synapse"));
        assert_eq!(stoert("eingabe:046d:c539", programm_bit("RazerAppEngine.exe", 64), 64), None);
    }
}

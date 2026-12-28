//! Grafikkarte: Messwerte, Lüfter und Leistungsgrenze.
//!
//! NVIDIA über NVML, die Bibliothek, die mit jedem Treiber kommt; die Marke der Karte spielt dabei keine Rolle. Bei AMD
//! und Intel liest Frostwave die Werte, die auch der Task-Manager zeigt (D3DKMT), und stellt nichts.
//! Takt und Spannung bleiben mit Absicht außen vor.

use crate::{konfig::{kurvenwert, Grafik, Luefterart}, sprache::{tf, tx}, system::{Bibliothek, Ergebnis}};
use std::{ffi::c_void, ptr::null_mut, sync::Mutex};

type Griff = *mut c_void;

/// Alles, was sich gerade messen lässt.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Werte {
    pub temperatur: Option<i32>,
    pub auslastung: Option<i32>,
    /// MHz
    pub takt: Option<i32>,
    pub watt: Option<i32>,
    /// Anteil der vorgesehenen Leistung, wo es keine Watt gibt
    pub leistung: Option<i32>,
    /// Belegt und vorhanden in MB
    pub speicher: Option<(i32, i32)>,
    pub luefter: Option<i32>,
    pub upm: Option<i32>,
}

/// Was sich an dieser Karte stellen lässt.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Grenzen {
    pub luefter: u32,
    /// Kleinster und größter Wert in Prozent, den die Karte annimmt
    pub prozent: (i32, i32),
    /// Vorgabe, kleinste und größte Leistungsgrenze in Milliwatt
    pub leistung: Option<(u32, u32, u32)>,
}
impl Grenzen {
    /// Leistungsgrenze in Prozent der Vorgabe: kleinster und größter Wert
    pub fn leistung_prozent(&self) -> Option<(i32, i32)> {
        let (normal, min, max) = self.leistung.filter(|l| l.0 > 0 && l.1 < l.2)?;
        let p = |w: u32| (w as f64 * 100.0 / normal as f64) as i32;
        // Nach unten aufrunden, damit der Wert nie außerhalb liegt
        Some((((min as f64 * 100.0 / normal as f64).ceil() as i32).min(100), p(max).max(100)))
    }
    pub fn milliwatt(&self, prozent: i32) -> Option<u32> {
        let (normal, min, max) = self.leistung?;
        Some(((normal as f64 * prozent as f64 / 100.0) as u32).clamp(min, max))
    }
}

// ---- Regeln ----

/// Ab hier kühlt Frostwave, egal was eingestellt ist: Ein zu kleiner fester Wert oder eine flache Kurve soll die Karte
/// nicht überhitzen. Es zählt die ungeglättete Temperatur.
const NOTKURVE: [(i32, i32); 4] = [(70, 0), (75, 40), (83, 70), (88, 100)];

/// Lüfterleistung in Prozent; None = die Karte regelt selbst. Ohne Temperatur regelt immer die Karte.
pub fn ziel(g: &Grafik, temperatur: Option<i32>, geglaettet: f64, grenzen: (i32, i32)) -> Option<i32> {
    let t = temperatur?;
    let gewuenscht = match g.luefter {
        Luefterart::Automatik => return None,
        Luefterart::Fest => g.prozent,
        Luefterart::Kurve => kurvenwert(&g.kurve, geglaettet).round() as i32,
    };
    let not = kurvenwert(&NOTKURVE, t as f64).round() as i32;
    Some(gewuenscht.max(not).clamp(grenzen.0, grenzen.1.max(grenzen.0)))
}

// ---- NVIDIA ----

type Rueck = u32;
type Frage<T> = unsafe extern "C" fn(Griff, *mut T) -> Rueck;

#[repr(C)]
struct Drehzahl {
    version: u32,
    luefter: u32,
    upm: u32,
}

struct Nvml {
    karte: Griff,
    schluss: unsafe extern "C" fn() -> Rueck,
    temperatur: unsafe extern "C" fn(Griff, u32, *mut u32) -> Rueck,
    auslastung: Frage<[u32; 2]>,
    takt: unsafe extern "C" fn(Griff, u32, *mut u32) -> Rueck,
    name: Option<unsafe extern "C" fn(Griff, *mut u8, u32) -> Rueck>,
    watt: Option<Frage<u32>>,
    speicher: Option<Frage<[u64; 3]>>,
    luefter_zahl: Option<Frage<u32>>,
    luefter: Option<unsafe extern "C" fn(Griff, u32, *mut u32) -> Rueck>,
    upm: Option<Frage<Drehzahl>>,
    luefter_grenzen: Option<unsafe extern "C" fn(Griff, *mut u32, *mut u32) -> Rueck>,
    luefter_setzen: Option<unsafe extern "C" fn(Griff, u32, u32) -> Rueck>,
    luefter_frei: Option<unsafe extern "C" fn(Griff, u32) -> Rueck>,
    grenze: Option<Frage<u32>>,
    grenze_normal: Option<Frage<u32>>,
    grenze_bereich: Option<unsafe extern "C" fn(Griff, *mut u32, *mut u32) -> Rueck>,
    grenze_setzen: Option<unsafe extern "C" fn(Griff, u32) -> Rueck>,
}
impl Drop for Nvml {
    fn drop(&mut self) {
        // NVML zählt mit; andere Nutzer in diesem Programm bleiben verbunden
        unsafe { (self.schluss)() };
    }
}

fn nvml_fehler(was: &str, f: Rueck) -> String {
    let grund = match f {
        3 => tx("die Karte oder ihr Treiber kann das nicht", "the card or its driver does not support this").into(),
        4 => tx("Windows erlaubt es nicht", "Windows does not allow it").into(),
        15 => tx("die Karte ist nicht erreichbar", "the card is not reachable").into(),
        n => tf!("Fehler {n}", "error {n}"),
    };
    format!("{was}: {grund}")
}

impl Nvml {
    fn neu() -> Option<Nvml> {
        let dll = Bibliothek::laden("nvml.dll")?;
        // Die Typen stehen so in nvml.h von NVIDIA
        unsafe {
            macro_rules! f {
                ($n:literal) => {
                    dll.funktion($n).map(|f| std::mem::transmute(f))
                };
            }
            let start: unsafe extern "C" fn() -> Rueck = f!(c"nvmlInit_v2")?;
            let finden: unsafe extern "C" fn(u32, *mut Griff) -> Rueck = f!(c"nvmlDeviceGetHandleByIndex_v2")?;
            let (schluss, temperatur, auslastung, takt) = (f!(c"nvmlShutdown")?, f!(c"nvmlDeviceGetTemperature")?, f!(c"nvmlDeviceGetUtilizationRates")?, f!(c"nvmlDeviceGetClockInfo")?);
            if start() != 0 {
                return None;
            }
            let mut n = Nvml {
                karte: null_mut(), schluss, temperatur, auslastung, takt,
                name: f!(c"nvmlDeviceGetName"),
                watt: f!(c"nvmlDeviceGetPowerUsage"),
                speicher: f!(c"nvmlDeviceGetMemoryInfo"),
                luefter_zahl: f!(c"nvmlDeviceGetNumFans"),
                luefter: f!(c"nvmlDeviceGetFanSpeed_v2"),
                upm: f!(c"nvmlDeviceGetFanSpeedRPM"),
                luefter_grenzen: f!(c"nvmlDeviceGetMinMaxFanSpeed"),
                luefter_setzen: f!(c"nvmlDeviceSetFanSpeed_v2"),
                luefter_frei: f!(c"nvmlDeviceSetDefaultFanSpeed_v2"),
                grenze: f!(c"nvmlDeviceGetPowerManagementLimit"),
                grenze_normal: f!(c"nvmlDeviceGetPowerManagementDefaultLimit"),
                grenze_bereich: f!(c"nvmlDeviceGetPowerManagementLimitConstraints"),
                grenze_setzen: f!(c"nvmlDeviceSetPowerManagementLimit"),
            };
            (finden(0, &mut n.karte) == 0).then_some(n)
        }
    }

    fn zahl(&self, f: Option<Frage<u32>>) -> Option<u32> {
        let mut w = 0;
        (unsafe { f?(self.karte, &mut w) } == 0).then_some(w)
    }

    fn werte(&self) -> Werte {
        let k = self.karte;
        let (mut t, mut last, mut takt, mut sp) = (0, [0; 2], 0, [0u64; 3]);
        unsafe {
            Werte {
                temperatur: ((self.temperatur)(k, 0, &mut t) == 0).then_some(t as i32).filter(|t| (1..=130).contains(t)),
                auslastung: ((self.auslastung)(k, &mut last) == 0).then_some(last[0] as i32),
                takt: ((self.takt)(k, 0, &mut takt) == 0).then_some(takt as i32),
                watt: self.zahl(self.watt).map(|w| (w as i32 + 500) / 1000),
                leistung: None,
                speicher: self.speicher.filter(|f| f(k, &mut sp) == 0).map(|_| ((sp[2] >> 20) as i32, (sp[0] >> 20) as i32)),
                luefter: self.luefter.and_then(|f| {
                    let mut w = 0;
                    (f(k, 0, &mut w) == 0).then_some(w as i32)
                }),
                upm: self.upm.and_then(|f| {
                    let mut d = Drehzahl { version: size_of::<Drehzahl>() as u32 | 1 << 24, luefter: 0, upm: 0 };
                    (f(k, &mut d) == 0).then_some(d.upm as i32)
                }),
            }
        }
    }

    fn grenzen(&self) -> Grenzen {
        let (mut min, mut max) = (0, 0);
        // Ohne den Rückweg zur Automatik stellt Frostwave die Lüfter gar nicht erst
        let stellbar = self.luefter_setzen.is_some() && self.luefter_frei.is_some() && self.luefter_grenzen.is_some_and(|f| unsafe { f(self.karte, &mut min, &mut max) } == 0) && max > min && max <= 100;
        let leistung = self.grenze_setzen.and(self.zahl(self.grenze_normal)).and_then(|normal| {
            let (mut a, mut b) = (0, 0);
            self.grenze_bereich.filter(|f| unsafe { f(self.karte, &mut a, &mut b) } == 0).map(|_| (normal, a, b))
        });
        Grenzen { luefter: if stellbar { self.zahl(self.luefter_zahl).unwrap_or(0) } else { 0 }, prozent: (min as i32, max as i32), leistung }
    }
}

// ---- Andere Hersteller ----

/// D3DKMT_ADAPTER_PERFDATA aus d3dkmthk.h
#[repr(C)]
#[derive(Default)]
struct Kartenwerte {
    nummer: u32,
    speichertakt: [u64; 3],
    _bandbreite: [u64; 2],
    upm: u32,
    /// Zehntel Prozent
    leistung: u32,
    /// Zehntel Grad
    temperatur: u32,
    _zustand: u8,
}

/// D3DKMT_NODE_PERFDATA
#[repr(C)]
#[derive(Default)]
struct Einheitwerte {
    einheit: u32,
    nummer: u32,
    /// Hertz: jetzt, höchstens, übertaktet
    takt: [u64; 3],
    _spannung: [u32; 3],
    _wechsel: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Adapter {
    griff: u32,
    _luid: [u32; 2],
    _quellen: u32,
    _bereiche: i32,
}
#[repr(C)]
struct Adapterliste {
    zahl: u32,
    adapter: *mut Adapter,
}
#[repr(C)]
struct Adapterfrage {
    griff: u32,
    art: u32,
    daten: *mut c_void,
    laenge: u32,
}

struct Kernelwerte {
    griff: u32,
    frage: unsafe extern "system" fn(*mut Adapterfrage) -> i32,
    zu: unsafe extern "system" fn(*const u32) -> i32,
}
impl Drop for Kernelwerte {
    fn drop(&mut self) {
        unsafe { (self.zu)(&self.griff) };
    }
}
impl Kernelwerte {
    fn holen<T: Default>(&self, art: u32) -> Option<T> {
        self.holen_in(art, T::default())
    }
    fn holen_in<T>(&self, art: u32, mut daten: T) -> Option<T> {
        let mut f = Adapterfrage { griff: self.griff, art, daten: (&mut daten as *mut T).cast(), laenge: size_of::<T>() as u32 };
        (unsafe { (self.frage)(&mut f) } == 0).then_some(daten)
    }

    /// Die Karte mit dem meisten eigenen Speicher, also nicht die Grafik im Prozessor, wenn es eine bessere gibt.
    fn neu() -> Option<(Kernelwerte, String)> {
        let dll = Bibliothek::laden("gdi32.dll")?;
        unsafe {
            let liste: unsafe extern "system" fn(*mut Adapterliste) -> i32 = std::mem::transmute(dll.funktion(c"D3DKMTEnumAdapters2")?);
            let frage = std::mem::transmute(dll.funktion(c"D3DKMTQueryAdapterInfo")?);
            let zu = std::mem::transmute(dll.funktion(c"D3DKMTCloseAdapter")?);
            let mut adapter = [Adapter::default(); 32];
            let mut l = Adapterliste { zahl: adapter.len() as u32, adapter: adapter.as_mut_ptr() };
            if liste(&mut l) != 0 {
                return None;
            }
            const SPEICHER: u32 = 3;
            const NAMEN: u32 = 8;
            // Schon hier in Kernelwerte verpackt, damit jeder Griff wieder geschlossen wird
            let alle: Vec<Kernelwerte> = adapter[..(l.zahl as usize).min(32)].iter().map(|a| Kernelwerte { griff: a.griff, frage, zu }).collect();
            alle.into_iter().filter_map(|k| {
                let w = k.werte();
                // Reine Anzeigetreiber und Karten ohne Sensoren melden hier nichts
                (w.temperatur.is_some() || w.upm.is_some()).then_some(())?;
                let speicher = k.holen::<[u64; 3]>(SPEICHER).map_or(0, |s| s[0]);
                let name = k.holen_in(NAMEN, [0u16; 4 * 260]).map(|n| String::from_utf16_lossy(n[..260].split(|&c| c == 0).next().unwrap_or(&[]))).unwrap_or_default();
                Some((speicher, k, name))
            }).max_by_key(|k| k.0).map(|(_, k, name)| (k, name))
        }
    }

    fn werte(&self) -> Werte {
        const KARTE: u32 = 62;
        const EINHEIT: u32 = 61;
        let mut w = self.holen::<Kartenwerte>(KARTE).map_or(Werte::default(), |k| kernel_umrechnen(&k));
        w.takt = self.holen::<Einheitwerte>(EINHEIT).map(|e| (e.takt[0] / 1_000_000) as i32).filter(|t| *t > 0);
        w
    }
}

/// Null heißt in diesen Werten „nicht vorhanden“, nur bei der Drehzahl kann der Lüfter auch stehen.
fn kernel_umrechnen(k: &Kartenwerte) -> Werte {
    let temperatur = Some((k.temperatur as i32 + 5) / 10).filter(|t| (1..=130).contains(t));
    Werte {
        temperatur,
        leistung: Some((k.leistung.min(5000) as i32 + 5) / 10).filter(|l| *l > 0),
        upm: Some(k.upm.min(20_000) as i32).filter(|u| *u > 0 || temperatur.is_some()),
        ..Default::default()
    }
}

// ---- Gemeinsam ----

enum Quelle {
    Nvidia(Nvml),
    Kernel(Kernelwerte),
}

pub struct Karte {
    quelle: Quelle,
    pub name: String,
    pub grenzen: Grenzen,
}

impl Karte {
    /// Die erste NVIDIA-Karte, sonst die beste andere.
    pub fn neu() -> Option<Karte> {
        if let Some(n) = Nvml::neu() {
            let mut p = [0u8; 96];
            let name = n.name.filter(|f| unsafe { f(n.karte, p.as_mut_ptr(), p.len() as u32) } == 0).map(|_| String::from_utf8_lossy(p.split(|&b| b == 0).next().unwrap_or(&[])).into_owned());
            let grenzen = n.grenzen();
            let name = name.map_or("NVIDIA".into(), |n| if n.contains("NVIDIA") { n } else { format!("NVIDIA {n}") });
            return Some(Karte { quelle: Quelle::Nvidia(n), name, grenzen });
        }
        let (k, name) = Kernelwerte::neu()?;
        Some(Karte { quelle: Quelle::Kernel(k), name: if name.is_empty() { tx("Grafikkarte", "Graphics card").into() } else { name }, grenzen: Default::default() })
    }

    pub fn nvidia(&self) -> bool {
        matches!(self.quelle, Quelle::Nvidia(_))
    }

    pub fn werte(&self) -> Werte {
        match &self.quelle {
            Quelle::Nvidia(n) => n.werte(),
            Quelle::Kernel(k) => k.werte(),
        }
    }

    /// Alle Lüfter der Karte auf denselben Wert.
    pub fn luefter_setzen(&self, prozent: i32) -> Ergebnis<()> {
        let Quelle::Nvidia(n) = &self.quelle else { return Ok(()) };
        let (Some(setzen), Some(frei)) = (n.luefter_setzen, n.luefter_frei) else { return Ok(()) };
        // Vor dem ersten Befehl, damit der Weg zurück auf jeden Fall bekannt ist
        *NOTFALL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Notfall { karte: n.karte as usize, frei, luefter: self.grenzen.luefter });
        let p = prozent.clamp(self.grenzen.prozent.0, self.grenzen.prozent.1) as u32;
        for i in 0..self.grenzen.luefter {
            match unsafe { setzen(n.karte, i, p) } {
                0 => {}
                f => return Err(nvml_fehler(tx("Die Lüfter der Grafikkarte lassen sich nicht stellen", "The graphics card fans cannot be set"), f)),
            }
        }
        Ok(())
    }

    /// Ab jetzt regelt wieder die Karte.
    pub fn luefter_freigeben(&self) -> Ergebnis<()> {
        let Quelle::Nvidia(n) = &self.quelle else { return Ok(()) };
        let Some(frei) = n.luefter_frei else { return Ok(()) };
        // Alle versuchen, auch wenn einer scheitert
        let fehler = (0..self.grenzen.luefter).map(|i| unsafe { frei(n.karte, i) }).fold(0, |a, f| if a == 0 { f } else { a });
        if fehler != 0 {
            return Err(nvml_fehler(tx("Die Grafikkarte übernimmt ihre Lüfter nicht wieder selbst", "The graphics card does not take its fans back"), fehler));
        }
        *NOTFALL.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }

    /// Leistungsgrenze in Prozent der Vorgabe. Ergebnis: Wurde etwas geändert?
    pub fn leistung_setzen(&self, prozent: i32) -> Ergebnis<bool> {
        let Quelle::Nvidia(n) = &self.quelle else { return Ok(false) };
        let (Some(setzen), Some(mw)) = (n.grenze_setzen, self.grenzen.milliwatt(prozent)) else { return Ok(false) };
        if n.zahl(n.grenze) == Some(mw) {
            return Ok(false);
        }
        match unsafe { setzen(n.karte, mw) } {
            0 => Ok(true),
            f => Err(nvml_fehler(tx("Die Leistungsgrenze lässt sich nicht stellen", "The power limit cannot be set"), f)),
        }
    }
}

struct Notfall {
    karte: usize,
    frei: unsafe extern "C" fn(Griff, u32) -> Rueck,
    luefter: u32,
}
static NOTFALL: Mutex<Option<Notfall>> = Mutex::new(None);

/// Stürzt Frostwave ab, würde niemand mehr nachregeln. Deshalb bekommt die Karte ihre Lüfter dann sofort zurück.
pub fn notfall_einrichten() {
    let sonst = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(Some(n)) = NOTFALL.try_lock().map(|mut n| n.take()) {
            for i in 0..n.luefter {
                unsafe { (n.frei)(n.karte as Griff, i) };
            }
        }
        sonst(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luefter_nach_wunsch_und_not() {
        let g = |luefter, prozent| Grafik { luefter, prozent, ..Default::default() };
        let voll = (30, 100);
        assert_eq!(ziel(&g(Luefterart::Automatik, 80), Some(60), 60.0, voll), None);
        assert_eq!(ziel(&g(Luefterart::Fest, 45), Some(60), 60.0, voll), Some(45));
        // Unter dem kleinsten Wert der Karte geht es nicht
        assert_eq!(ziel(&g(Luefterart::Fest, 10), Some(40), 40.0, voll), Some(30));
        // Ohne Temperatur darf nie ein fester Wert stehen bleiben
        assert_eq!(ziel(&g(Luefterart::Fest, 45), None, 60.0, voll), None);
        // Bei Hitze zählt der Schutz, auch gegen die eigene Einstellung und bevor die Glättung nachkommt
        assert_eq!(ziel(&g(Luefterart::Fest, 30), Some(88), 50.0, voll), Some(100));
        assert_eq!(ziel(&g(Luefterart::Kurve, 30), Some(95), 50.0, voll), Some(100));
        let mut k = g(Luefterart::Kurve, 0);
        k.kurve = vec![(40, 30), (80, 70)];
        assert_eq!(ziel(&k, Some(60), 60.0, voll), Some(50));
        assert_eq!(ziel(&k, Some(60), 90.0, (0, 60)), Some(60));
    }

    #[test]
    fn leistungsgrenze() {
        // Werte einer RTX 3090: 350 W, erlaubt 100 bis 400 W
        let g = Grenzen { leistung: Some((350_000, 100_000, 400_000)), ..Default::default() };
        let (min, max) = g.leistung_prozent().unwrap();
        assert_eq!((min, max), (29, 114));
        assert_eq!(g.milliwatt(100), Some(350_000));
        assert_eq!((g.milliwatt(1), g.milliwatt(200)), (Some(100_000), Some(400_000)));
        // Karten im Notebook erlauben oft nur einen einzigen Wert
        assert_eq!(Grenzen { leistung: Some((80_000, 80_000, 80_000)), ..Default::default() }.leistung_prozent(), None);
    }

    #[test]
    fn werte_anderer_hersteller() {
        // So lang müssen die Strukturen aus d3dkmthk.h sein, sonst lehnt Windows die Abfrage ab
        assert_eq!((size_of::<Kartenwerte>(), size_of::<Einheitwerte>(), size_of::<Adapter>(), size_of::<Adapterfrage>()), (64, 56, 20, 24));
        let w = kernel_umrechnen(&Kartenwerte { temperatur: 634, upm: 0, leistung: 455, ..Default::default() });
        assert_eq!((w.temperatur, w.upm, w.leistung), (Some(63), Some(0), Some(46)));
        assert_eq!(kernel_umrechnen(&Kartenwerte::default()), Werte::default());
    }
}

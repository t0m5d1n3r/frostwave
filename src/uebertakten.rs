//! Übertakten: Kern- und Speichertakt, Spannung, Temperaturgrenze und Höchsttakt.
//!
//! Nur über Schnittstellen, die der Hersteller der Karte selbst veröffentlicht: NVML bei NVIDIA (siehe `grafik`),
//! ADL mit Overdrive 8 bei AMD, IGCL bei Intel. Erlaubt ist, was der Treiber als Bereich nennt. Die Spannung einer
//! NVIDIA-Karte lässt sich nur über nicht dokumentierte Befehle stellen und fehlt deshalb.
//!
//! Alle Werte zählen ab der Vorgabe der Karte; 0 heißt also immer „wie ab Werk“.

use crate::{grafik::Grenzen, konfig::Taktung, sprache::{tf, tx}, system::{Bibliothek, Ergebnis}};
use std::{ffi::c_void, ptr::null_mut, sync::Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stell {
    Kern,
    Speicher,
    Spannung,
    Temperatur,
}
pub const STELLEN: [Stell; 4] = [Stell::Kern, Stell::Speicher, Stell::Spannung, Stell::Temperatur];
impl Stell {
    pub fn name(self) -> &'static str {
        match self {
            Stell::Kern => tx("Kerntakt", "Core clock"),
            Stell::Speicher => tx("Speichertakt", "Memory clock"),
            Stell::Spannung => tx("Spannung", "Voltage"),
            Stell::Temperatur => tx("Temperaturgrenze", "Temperature limit"),
        }
    }
}

/// Was der Treiber für einen Wert erlaubt, gezählt ab der Vorgabe
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spielraum {
    pub min: i32,
    pub max: i32,
    pub schritt: i32,
    /// Die Vorgabe selbst; 0, wenn der Treiber nur den Abstand kennt
    pub normal: i32,
    pub einheit: &'static str,
}
impl Spielraum {
    /// Aus festen Grenzen; None, wenn es nichts zu stellen gibt
    fn aus(min: i32, max: i32, normal: i32, schritt: i32, einheit: &'static str) -> Option<Spielraum> {
        (min < max && (min..=max).contains(&normal)).then(|| Spielraum { min: min - normal, max: max - normal, schritt, normal, einheit })
    }
}

/// Der Teil einer Karte, an dem sich etwas stellen lässt.
pub trait Stellwerk {
    fn bereich(&self, s: Stell) -> Option<Spielraum>;
    /// Abstand zur Vorgabe, wie er gerade in der Karte steht
    fn lesen(&self, s: Stell) -> Option<i32>;
    /// 0 stellt die Vorgabe wieder her
    fn setzen(&self, s: Stell, wert: i32) -> Ergebnis<()>;
    /// Kleinster und größter Kerntakt in MHz, auf den sich die Karte begrenzen lässt
    fn hoechstens_bereich(&self) -> Option<(i32, i32)> {
        None
    }
    fn hoechstens(&self, _mhz: Option<i32>) -> Ergebnis<()> {
        Ok(())
    }
    /// Vorgabe, kleinste und größte Leistungsgrenze; in Milliwatt oder Tausendstel Prozent
    fn leistung_bereich(&self) -> Option<(u32, u32, u32)>;
    fn leistung_lesen(&self) -> Option<u32>;
    fn leistung_setzen(&self, wert: u32) -> Ergebnis<()>;
}

impl Taktung {
    pub fn wert(&self, s: Stell) -> i32 {
        match s {
            Stell::Kern => self.kern,
            Stell::Speicher => self.speicher,
            Stell::Spannung => self.spannung,
            Stell::Temperatur => self.temperatur,
        }
    }
    pub fn wert_mut(&mut self, s: Stell) -> &mut i32 {
        match s {
            Stell::Kern => &mut self.kern,
            Stell::Speicher => &mut self.speicher,
            Stell::Spannung => &mut self.spannung,
            Stell::Temperatur => &mut self.temperatur,
        }
    }
    /// Nur, was diese Karte kann, und nie außerhalb dessen, was der Treiber erlaubt
    pub fn passend(mut self, g: &Grenzen) -> Taktung {
        for (s, b) in STELLEN.into_iter().zip(g.takt) {
            let w = self.wert_mut(s);
            *w = b.map_or(0, |b| (*w).clamp(b.min, b.max));
        }
        self.hoechstens = g.hoechstens.filter(|_| self.hoechstens > 0).map_or(0, |(min, max)| self.hoechstens.clamp(min, max));
        self
    }
}

// ---- AMD ----

const OD8_ZAHL: usize = 77;
const FMAX: usize = 0;
const FMIN: usize = 1;
const FREQ3: usize = 6;
const SPEICHER_MAX: usize = 8;
const LEISTUNG: usize = 9;
const TEMPERATUR_MAX: usize = 13;
const SPEICHER_MIN: usize = 34;
const SPARMODUS: usize = 36;
const SPANNUNG: usize = 37;

const KANN_GRENZEN: i32 = 1;
const KANN_KURVE: i32 = 1 << 1;
const KANN_SPARMODUS: i32 = 1 << 16;

fn od8_nummer(s: Stell) -> (usize, i32, i32, &'static str) {
    // Nummer, nötige Fähigkeit, Schritt und Einheit
    match s {
        Stell::Kern => (FMAX, KANN_GRENZEN | KANN_KURVE, 5, "MHz"),
        Stell::Speicher => (SPEICHER_MAX, 1 << 2, 5, "MHz"),
        Stell::Spannung => (SPANNUNG, 1 << 17, 5, "mV"),
        Stell::Temperatur => (TEMPERATUR_MAX, 1 << 7, 1, "°C"),
    }
}

/// ADLOD8SingleInitSetting
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Od8Grenze {
    faehigkeit: i32,
    min: i32,
    max: i32,
    normal: i32,
}
/// ADLOD8SingleSetSetting
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Od8Wert {
    wert: i32,
    gewuenscht: i32,
    vorgabe: i32,
}
#[repr(C)]
struct Od8Befehl {
    zahl: i32,
    werte: [Od8Wert; OD8_ZAHL],
}
#[repr(C)]
struct Od8Stand {
    zahl: i32,
    werte: [i32; OD8_ZAHL],
}
/// AdapterInfo
#[repr(C)]
#[derive(Clone, Copy)]
struct AdlKarte {
    _groesse: i32,
    nummer: i32,
    _udid: [u8; 256],
    bus: i32,
    _geraet: [i32; 3],
    _namen: [u8; 512],
    da: i32,
    _rest: [u8; 4 + 3 * 256 + 4],
}

/// Der Befehl für einen Wert, zusammengestellt wie im Beispiel von AMD: Zusammengehörige Werte gehen immer gemeinsam
/// an den Treiber. None stellt die Vorgabe her.
fn od8_befehl(kann: i32, grenzen: &[Od8Grenze], jetzt: &[i32], nr: usize, wert: Option<i32>) -> Od8Befehl {
    let mut b = Od8Befehl { zahl: OD8_ZAHL as i32, werte: [Od8Wert::default(); OD8_ZAHL] };
    let neuere = kann & KANN_GRENZEN != 0 && kann & KANN_KURVE == 0;
    let paar: &[usize] = match nr {
        FMAX if neuere => &[FMAX, FMIN],
        SPEICHER_MAX if neuere => &[SPEICHER_MAX, SPEICHER_MIN],
        _ => &[],
    };
    for &i in paar {
        b.werte[i] = Od8Wert { wert: jetzt.get(i).copied().unwrap_or(0), gewuenscht: 1, vorgabe: 0 };
    }
    let normal = |i: usize| grenzen.get(i).map_or(0, |g| g.normal);
    let eins = |i| Od8Wert { wert: wert.unwrap_or(normal(i)), gewuenscht: 1, vorgabe: wert.is_none() as i32 };
    b.werte[nr] = eins(nr);
    if nr == FMAX && !neuere {
        // Ältere Karten: Der letzte Punkt der Kurve trägt den höchsten Takt
        b.werte[FREQ3] = eins(FREQ3);
    }
    b
}

extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}
unsafe extern "system" fn adl_speicher(n: i32) -> *mut c_void {
    malloc(n.max(0) as usize)
}

/// Leistungsmodus einer AMD-Karte, bevor Frostwave ihn auf „von Hand“ stellte
static VORHERIGER_MODUS: Mutex<Option<i32>> = Mutex::new(None);

type Kontext = *mut c_void;
pub struct Adl {
    kontext: Kontext,
    karte: i32,
    kann: i32,
    grenzen: Vec<Od8Grenze>,
    schluss: unsafe extern "C" fn(Kontext) -> i32,
    jetzt: unsafe extern "C" fn(Kontext, i32, *mut i32, *mut *mut i32) -> i32,
    setzen: unsafe extern "C" fn(Kontext, i32, *mut Od8Befehl, *mut Od8Stand) -> i32,
}
impl Drop for Adl {
    fn drop(&mut self) {
        unsafe { (self.schluss)(self.kontext) };
    }
}
impl Adl {
    /// `bus` sagt, welche Karte gemeint ist
    pub fn neu(bus: u32) -> Option<Adl> {
        let dll = Bibliothek::laden("atiadlxx.dll")?;
        // Die Typen stehen so in adl_sdk.h und im Beispiel Overdrive8 von AMD
        unsafe {
            macro_rules! f {
                ($n:literal) => {
                    std::mem::transmute(dll.funktion($n)?)
                };
            }
            let start: unsafe extern "C" fn(unsafe extern "system" fn(i32) -> *mut c_void, i32, *mut Kontext) -> i32 = f!(c"ADL2_Main_Control_Create");
            let zahl: unsafe extern "C" fn(Kontext, *mut i32) -> i32 = f!(c"ADL2_Adapter_NumberOfAdapters_Get");
            let liste: unsafe extern "C" fn(Kontext, *mut AdlKarte, i32) -> i32 = f!(c"ADL2_Adapter_AdapterInfo_Get");
            let art: unsafe extern "C" fn(Kontext, i32, *mut i32, *mut i32, *mut i32) -> i32 = f!(c"ADL2_Overdrive_Caps");
            let grenzen: unsafe extern "C" fn(Kontext, i32, *mut i32, *mut i32, *mut *mut Od8Grenze) -> i32 = f!(c"ADL2_Overdrive8_Init_SettingX2_Get");
            let (schluss, jetzt, setzen) = (f!(c"ADL2_Main_Control_Destroy"), f!(c"ADL2_Overdrive8_Current_SettingX2_Get"), f!(c"ADL2_Overdrive8_Setting_Set"));
            let mut a = Adl { kontext: null_mut(), karte: 0, kann: 0, grenzen: vec![], schluss, jetzt, setzen };
            if start(adl_speicher, 1, &mut a.kontext) != 0 {
                // Ohne Kontext gibt es auch nichts zu schließen
                std::mem::forget(a);
                return None;
            }
            let mut n = 0;
            if zahl(a.kontext, &mut n) != 0 || !(1..=256).contains(&n) {
                return None;
            }
            let mut karten = vec![std::mem::zeroed::<AdlKarte>(); n as usize];
            if liste(a.kontext, karten.as_mut_ptr(), n * size_of::<AdlKarte>() as i32) != 0 {
                return None;
            }
            // Je Bildschirmausgang steht dieselbe Karte noch einmal in der Liste
            a.karte = karten.iter().find(|k| k.bus == bus as i32 && k.da != 0)?.nummer;
            let (mut geht, mut an, mut version) = (0, 0, 0);
            if art(a.kontext, a.karte, &mut geht, &mut an, &mut version) != 0 || version != 8 {
                return None;
            }
            let (mut n, mut p) = (OD8_ZAHL as i32, null_mut());
            let gut = grenzen(a.kontext, a.karte, &mut a.kann, &mut n, &mut p) == 0;
            if !p.is_null() {
                if gut {
                    a.grenzen = std::slice::from_raw_parts(p, (n.max(0) as usize).min(OD8_ZAHL)).to_vec();
                }
                free(p.cast());
            }
            (!a.grenzen.is_empty()).then_some(a)
        }
    }

    fn stand(&self) -> Option<Vec<i32>> {
        let (mut n, mut p) = (OD8_ZAHL as i32, null_mut());
        unsafe {
            let gut = (self.jetzt)(self.kontext, self.karte, &mut n, &mut p) == 0;
            let v = (gut && !p.is_null()).then(|| std::slice::from_raw_parts(p, (n.max(0) as usize).min(OD8_ZAHL)).to_vec());
            if !p.is_null() {
                free(p.cast());
            }
            v
        }
    }

    fn senden(&self, nr: usize, wert: Option<i32>) -> Ergebnis<()> {
        let fehler = |f: i32| tf!("Der AMD-Treiber lehnt den Wert ab (Fehler {f})", "The AMD driver rejects the value (error {f})");
        let jetzt = self.stand().ok_or_else(|| tx("Der AMD-Treiber antwortet nicht", "The AMD driver does not respond").to_string())?;
        let ab = |mut b: Od8Befehl| {
            let mut stand = Od8Stand { zahl: OD8_ZAHL as i32, werte: [0; OD8_ZAHL] };
            match unsafe { (self.setzen)(self.kontext, self.karte, &mut b, &mut stand) } {
                0 => Ok(()),
                f => Err(fehler(f)),
            }
        };
        const VON_HAND: i32 = 3;
        let mut vorher = VORHERIGER_MODUS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(modus) = jetzt.get(SPARMODUS).copied().filter(|m| wert.is_some() && self.kann & KANN_SPARMODUS != 0 && *m != VON_HAND) {
            // In den fertigen Leistungsmodi gälten eigene Werte nicht
            ab(od8_befehl(self.kann, &self.grenzen, &jetzt, SPARMODUS, Some(VON_HAND)))?;
            *vorher = Some(modus);
        }
        ab(od8_befehl(self.kann, &self.grenzen, &jetzt, nr, wert))?;
        // Steht alles wieder auf Vorgabe, gilt auch wieder der Modus von vorher
        if let (None, Some(modus), Some(jetzt)) = (wert, *vorher, self.stand()) {
            if [FMAX, SPEICHER_MAX, SPANNUNG, TEMPERATUR_MAX, LEISTUNG].iter().all(|i| jetzt.get(*i).copied() == self.grenzen.get(*i).map(|g| g.normal)) {
                ab(od8_befehl(self.kann, &self.grenzen, &jetzt, SPARMODUS, Some(modus)))?;
                *vorher = None;
            }
        }
        Ok(())
    }
}
fn od8_bereich(kann: i32, grenzen: &[Od8Grenze], s: Stell) -> Option<Spielraum> {
    let (nr, noetig, schritt, einheit) = od8_nummer(s);
    let g = grenzen.get(nr).filter(|_| kann & noetig != 0)?;
    Spielraum::aus(g.min, g.max, g.normal, schritt, einheit)
}
impl Stellwerk for Adl {
    fn bereich(&self, s: Stell) -> Option<Spielraum> {
        od8_bereich(self.kann, &self.grenzen, s)
    }
    fn lesen(&self, s: Stell) -> Option<i32> {
        let nr = od8_nummer(s).0;
        Some(self.stand()?.get(nr)? - self.grenzen.get(nr)?.normal)
    }
    fn setzen(&self, s: Stell, wert: i32) -> Ergebnis<()> {
        let nr = od8_nummer(s).0;
        let normal = self.grenzen.get(nr).map_or(0, |g| g.normal);
        self.senden(nr, (wert != 0).then_some(normal + wert))
    }
    fn leistung_bereich(&self) -> Option<(u32, u32, u32)> {
        // Der Treiber zählt in Prozent ab der Vorgabe
        let g = self.grenzen.get(LEISTUNG).filter(|g| self.kann & 1 << 3 != 0 && g.normal == 0 && g.min > -100 && g.min < g.max)?;
        Some((100_000, ((100 + g.min) * 1000) as u32, ((100 + g.max) * 1000) as u32))
    }
    fn leistung_lesen(&self) -> Option<u32> {
        Some(((100 + self.stand()?.get(LEISTUNG)?).max(0) * 1000) as u32)
    }
    fn leistung_setzen(&self, wert: u32) -> Ergebnis<()> {
        let p = wert as i32 / 1000 - 100;
        self.senden(LEISTUNG, (p != 0).then_some(p))
    }
}

// ---- Intel ----

/// ctl_oc_control_info_t
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct IntelGrenze {
    geht: u8,
    _relativ: [u8; 2],
    einheit: u32,
    min: f64,
    max: f64,
    schritt: f64,
    normal: f64,
    _bezug: f64,
}
/// ctl_oc_properties_t
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct IntelGrenzen {
    groesse: u32,
    version: u8,
    geht: u8,
    kern: IntelGrenze,
    spannung: IntelGrenze,
    _alt: [IntelGrenze; 2],
    leistung: IntelGrenze,
    temperatur: IntelGrenze,
    speicher: IntelGrenze,
    _kurve: [IntelGrenze; 2],
}
/// ctl_init_args_t
#[repr(C)]
#[derive(Default)]
struct IntelStart {
    groesse: u32,
    version: u8,
    gebaut_fuer: u32,
    _schalter: u32,
    _kann: u32,
    _programm: [u32; 4],
}
/// ctl_device_adapter_properties_t
#[repr(C, align(8))]
struct IntelKarte([u8; 320]);

/// Faktor für ganze Zahlen und Einheit, wie Frostwave sie zeigt
fn intel_einheit(e: u32) -> Option<(f64, &'static str)> {
    match e {
        0 => Some((1.0, "MHz")),
        1 | 12 => Some((1000.0, "MT/s")),
        2 => Some((1.0, "MT/s")),
        3 => Some((1000.0, "mV")),
        13 => Some((1.0, "mV")),
        5 => Some((1.0, "°C")),
        11 => Some((1.0, "%")),
        _ => None,
    }
}
fn intel_bereich(g: &IntelGrenze) -> Option<Spielraum> {
    let (f, einheit) = intel_einheit(g.einheit).filter(|_| g.geht != 0)?;
    let z = |x: f64| (x * f).round() as i32;
    Spielraum::aus(z(g.min), z(g.max), z(g.normal), z(g.schritt).max(1), einheit)
}

type IntelLesen = unsafe extern "C" fn(*mut c_void, *mut f64) -> u32;
type IntelSetzen = unsafe extern "C" fn(*mut c_void, f64) -> u32;
pub struct Igcl {
    api: *mut c_void,
    karte: *mut c_void,
    grenzen: IntelGrenzen,
    schluss: unsafe extern "C" fn(*mut c_void) -> u32,
    einverstanden: unsafe extern "C" fn(*mut c_void) -> u32,
    /// Kern, Speicher, Spannung, Temperatur, Leistung
    befehle: [(Option<IntelLesen>, Option<IntelSetzen>); 5],
}
impl Drop for Igcl {
    fn drop(&mut self) {
        unsafe { (self.schluss)(self.api) };
    }
}
impl Igcl {
    pub fn neu(bus: u32) -> Option<Igcl> {
        let dll = Bibliothek::laden("ControlLib.dll")?;
        // Die Typen stehen so in igcl_api.h von Intel
        unsafe {
            macro_rules! f {
                ($n:literal) => {
                    std::mem::transmute(dll.funktion($n)?)
                };
            }
            macro_rules! paar {
                ($l:literal, $s:literal) => {
                    (dll.funktion($l).map(|f| std::mem::transmute::<*const c_void, IntelLesen>(f)), dll.funktion($s).map(|f| std::mem::transmute::<*const c_void, IntelSetzen>(f)))
                };
            }
            let start: unsafe extern "C" fn(*mut IntelStart, *mut *mut c_void) -> u32 = f!(c"ctlInit");
            let liste: unsafe extern "C" fn(*mut c_void, *mut u32, *mut *mut c_void) -> u32 = f!(c"ctlEnumerateDevices");
            let ueber: unsafe extern "C" fn(*mut c_void, *mut IntelKarte) -> u32 = f!(c"ctlGetDeviceProperties");
            let grenzen: unsafe extern "C" fn(*mut c_void, *mut IntelGrenzen) -> u32 = f!(c"ctlOverclockGetProperties");
            let mut i = Igcl {
                api: null_mut(), karte: null_mut(), grenzen: IntelGrenzen { groesse: size_of::<IntelGrenzen>() as u32, version: 1, ..Default::default() },
                schluss: f!(c"ctlClose"),
                einverstanden: f!(c"ctlOverclockWaiverSet"),
                befehle: [
                    paar!(c"ctlOverclockGpuFrequencyOffsetGetV2", c"ctlOverclockGpuFrequencyOffsetSetV2"),
                    paar!(c"ctlOverclockVramMemSpeedLimitGetV2", c"ctlOverclockVramMemSpeedLimitSetV2"),
                    paar!(c"ctlOverclockGpuMaxVoltageOffsetGetV2", c"ctlOverclockGpuMaxVoltageOffsetSetV2"),
                    paar!(c"ctlOverclockTemperatureLimitGetV2", c"ctlOverclockTemperatureLimitSetV2"),
                    paar!(c"ctlOverclockPowerLimitGetV2", c"ctlOverclockPowerLimitSetV2"),
                ],
            };
            let mut s = IntelStart { groesse: size_of::<IntelStart>() as u32, gebaut_fuer: 1 << 16 | 1, ..Default::default() };
            if start(&mut s, &mut i.api) != 0 {
                std::mem::forget(i);
                return None;
            }
            let mut n = 0;
            if liste(i.api, &mut n, null_mut()) != 0 || !(1..=64).contains(&n) {
                return None;
            }
            let mut karten = vec![null_mut(); n as usize];
            if liste(i.api, &mut n, karten.as_mut_ptr()) != 0 {
                return None;
            }
            i.karte = karten.into_iter().take(n as usize).find(|k| {
                let mut luid = 0u64;
                let mut p = IntelKarte([0; 320]);
                p.0[..4].copy_from_slice(&320u32.to_le_bytes());
                p.0[8..16].copy_from_slice(&(&raw mut luid as u64).to_le_bytes());
                p.0[16..20].copy_from_slice(&8u32.to_le_bytes());
                // Hersteller bei 64, Bus bei 200
                ueber(*k, &mut p) == 0 && p.0[64..66] == [0x86, 0x80] && p.0[200] as u32 == bus
            })?;
            (grenzen(i.karte, &mut i.grenzen) == 0 && i.grenzen.geht != 0).then_some(i)
        }
    }

    fn teil(&self, s: Stell) -> (&IntelGrenze, (Option<IntelLesen>, Option<IntelSetzen>)) {
        let g = &self.grenzen;
        (match s { Stell::Kern => &g.kern, Stell::Speicher => &g.speicher, Stell::Spannung => &g.spannung, Stell::Temperatur => &g.temperatur }, self.befehle[s as usize])
    }

    fn senden(&self, setzen: Option<IntelSetzen>, wert: f64) -> Ergebnis<()> {
        const NEUSTART: [u32; 2] = [0x4000_0024, 0x4000_0025];
        let Some(setzen) = setzen else { return Ok(()) };
        // Intel verlangt die Zustimmung des Benutzers; ohne sie bietet Frostwave das Übertakten gar nicht an
        match unsafe { (self.einverstanden)(self.karte); setzen(self.karte, wert) } {
            0 => Ok(()),
            f if NEUSTART.contains(&f) => Err(tx("Diese Karte übernimmt den Wert erst nach einem Neustart; das unterstützt Frostwave nicht", "This card only applies the value after a restart, which Frostwave does not support").into()),
            f => Err(tf!("Der Intel-Treiber lehnt den Wert ab (Fehler {f:x})", "The Intel driver rejects the value (error {f:x})")),
        }
    }
    /// Tausendstel der Einheit des Treibers: Milliwatt oder Tausendstel Prozent
    fn leistung_faktor(&self) -> Option<f64> {
        match self.grenzen.leistung.einheit {
            4 | 11 => Some(1000.0),
            10 => Some(1.0),
            _ => None,
        }.filter(|_| self.grenzen.leistung.geht != 0)
    }
    pub fn in_watt(&self) -> bool {
        self.grenzen.leistung.einheit != 11
    }
}
impl Stellwerk for Igcl {
    fn bereich(&self, s: Stell) -> Option<Spielraum> {
        let (g, befehle) = self.teil(s);
        intel_bereich(g).filter(|_| befehle.0.is_some() && befehle.1.is_some())
    }
    fn lesen(&self, s: Stell) -> Option<i32> {
        let (g, (lesen, _)) = self.teil(s);
        let mut w = 0.0;
        (unsafe { lesen?(self.karte, &mut w) } == 0).then_some(())?;
        Some(((w - g.normal) * intel_einheit(g.einheit)?.0).round() as i32)
    }
    fn setzen(&self, s: Stell, wert: i32) -> Ergebnis<()> {
        let (g, (_, setzen)) = self.teil(s);
        let f = intel_einheit(g.einheit).map_or(1.0, |e| e.0);
        self.senden(setzen, if wert == 0 { g.normal } else { (g.normal + wert as f64 / f).clamp(g.min, g.max) })
    }
    fn leistung_bereich(&self) -> Option<(u32, u32, u32)> {
        let (f, g) = (self.leistung_faktor()?, &self.grenzen.leistung);
        // Hier nur feste Werte; 0 hieße bei Intel „gar keine Grenze“
        (g.normal > 0.0 && g.min > 0.0 && self.befehle[4].0.is_some() && self.befehle[4].1.is_some()).then(|| ((g.normal * f) as u32, (g.min * f) as u32, (g.max * f) as u32))
    }
    fn leistung_lesen(&self) -> Option<u32> {
        let mut w = 0.0;
        (unsafe { self.befehle[4].0?(self.karte, &mut w) } == 0).then_some((w * self.leistung_faktor()?).round() as u32)
    }
    fn leistung_setzen(&self, wert: u32) -> Ergebnis<()> {
        let Some(f) = self.leistung_faktor() else { return Ok(()) };
        self.senden(self.befehle[4].1, wert as f64 / f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strukturen_wie_beim_hersteller() {
        // Mit den Headern von AMD und Intel übersetzt und nachgemessen
        assert_eq!((size_of::<AdlKarte>(), std::mem::offset_of!(AdlKarte, bus), std::mem::offset_of!(AdlKarte, da)), (1572, 264, 792));
        assert_eq!((size_of::<Od8Befehl>(), size_of::<Od8Stand>(), size_of::<Od8Grenze>()), (928, 312, 16));
        assert_eq!((size_of::<IntelStart>(), size_of::<IntelGrenze>(), size_of::<IntelGrenzen>(), std::mem::offset_of!(IntelGrenzen, kern)), (36, 48, 440, 8));
    }

    #[test]
    fn befehle_fuer_amd() {
        let mut g = [Od8Grenze::default(); OD8_ZAHL];
        g[FMAX] = Od8Grenze { faehigkeit: 1, min: 500, max: 2800, normal: 2500 };
        g[SPEICHER_MAX] = Od8Grenze { faehigkeit: 4, min: 1000, max: 1200, normal: 1000 };
        let mut jetzt = [0; OD8_ZAHL];
        (jetzt[FMAX], jetzt[FMIN]) = (2500, 500);
        // Neuere Karten: kleinster und größter Takt gehen zusammen hinaus
        let b = od8_befehl(KANN_GRENZEN, &g, &jetzt, FMAX, Some(2600));
        assert_eq!((b.werte[FMAX], b.werte[FMIN].wert, b.werte[FREQ3].gewuenscht), (Od8Wert { wert: 2600, gewuenscht: 1, vorgabe: 0 }, 500, 0));
        assert_eq!(b.werte.iter().filter(|w| w.gewuenscht != 0).count(), 2);
        // Ältere Karten mit Kurve
        let b = od8_befehl(KANN_GRENZEN | KANN_KURVE, &g, &jetzt, FMAX, Some(2600));
        assert_eq!((b.werte[FMAX].wert, b.werte[FREQ3].wert, b.werte[FMIN].gewuenscht), (2600, 2600, 0));
        // Zurück zur Vorgabe
        assert_eq!(od8_befehl(KANN_GRENZEN, &g, &jetzt, FMAX, None).werte[FMAX], Od8Wert { wert: 2500, gewuenscht: 1, vorgabe: 1 });

        assert_eq!(od8_bereich(KANN_GRENZEN | 4, &g, Stell::Kern), Some(Spielraum { min: -2000, max: 300, schritt: 5, normal: 2500, einheit: "MHz" }));
        assert_eq!(od8_bereich(KANN_GRENZEN, &g, Stell::Speicher), None);
        // Eine kürzere Liste von einem älteren Treiber
        assert_eq!(od8_bereich(-1, &g[..20], Stell::Spannung), None);
    }

    #[test]
    fn einheiten_von_intel() {
        let g = |einheit, min, max, normal, schritt| intel_bereich(&IntelGrenze { geht: 1, einheit, min, max, normal, schritt, ..Default::default() });
        assert_eq!(g(12, 17.5, 25.0, 17.5, 0.25), Some(Spielraum { min: 0, max: 7500, schritt: 250, normal: 17500, einheit: "MT/s" }));
        assert_eq!(g(3, 0.0, 0.234, 0.0, 0.001), Some(Spielraum { min: 0, max: 234, schritt: 1, normal: 0, einheit: "mV" }));
        assert_eq!(g(99, 0.0, 1.0, 0.0, 1.0), None);
        assert_eq!(intel_bereich(&IntelGrenze { max: 100.0, ..Default::default() }), None);
    }

    #[test]
    fn nur_was_der_treiber_erlaubt() {
        let b = |min, max| Some(Spielraum { min, max, schritt: 5, normal: 0, einheit: "MHz" });
        let g = Grenzen { takt: [b(-200, 200), None, None, b(-20, 8)], hoechstens: Some((600, 2100)), ..Default::default() };
        let t = Taktung { kern: 900, speicher: 500, spannung: 50, temperatur: -40, hoechstens: 9000 };
        assert_eq!(t.passend(&g), Taktung { kern: 200, speicher: 0, spannung: 0, temperatur: -20, hoechstens: 2100 });
        assert_eq!(Taktung::default().passend(&g), Taktung::default());
    }
}

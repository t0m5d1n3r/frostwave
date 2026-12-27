//! Dünne Schicht über den benötigten Windows-Funktionen: Geräte, Warten, Uhr, Prozesse, BIOS-Zugriff.

use crate::sprache::{tf, tx};
use std::{ffi::c_void, io, ptr::null, ptr::null_mut, sync::atomic::{AtomicU64, Ordering}, time::Instant};

pub type Ergebnis<T> = Result<T, String>;
type Handle = *mut c_void;
const UNGUELTIG: Handle = -1isize as Handle;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);
const KLASSE_HID: Guid = Guid(0x4d1e55b2, 0xf16f, 0x11cf, [0x88, 0xcb, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30]);

#[repr(C)]
struct Overlapped {
    intern: usize,
    intern_hoch: usize,
    versatz: u64,
    ereignis: Handle,
}

#[repr(C)]
struct Prozesseintrag {
    groesse: u32,
    _benutzt: u32,
    pid: u32,
    _heap: usize,
    _modul: u32,
    _threads: u32,
    _eltern: u32,
    _prio: i32,
    _flags: u32,
    exe: [u16; 260],
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn CreateFileW(name: *const u16, zugriff: u32, teilen: u32, sicherheit: *const c_void, modus: u32, flags: u32, vorlage: Handle) -> Handle;
    fn ReadFile(h: Handle, p: *mut u8, n: u32, gelesen: *mut u32, o: *mut Overlapped) -> i32;
    fn WriteFile(h: Handle, p: *const u8, n: u32, geschrieben: *mut u32, o: *mut Overlapped) -> i32;
    fn GetOverlappedResult(h: Handle, o: *mut Overlapped, n: *mut u32, warten: i32) -> i32;
    fn CancelIoEx(h: Handle, o: *mut Overlapped) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn CreateEventW(s: *const c_void, manuell: i32, an: i32, name: *const u16) -> Handle;
    fn SetEvent(h: Handle) -> i32;
    fn ResetEvent(h: Handle) -> i32;
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn WaitForMultipleObjects(n: u32, h: *const Handle, alle: i32, ms: u32) -> u32;
    fn CreateWaitableTimerExW(s: *const c_void, name: *const u16, flags: u32, rechte: u32) -> Handle;
    fn SetWaitableTimer(h: Handle, wann: *const i64, periode: i32, f: *const c_void, a: *const c_void, aufwecken: i32) -> i32;
    fn CreateMutexW(s: *const c_void, meins: i32, name: *const u16) -> Handle;
    fn ReleaseMutex(h: Handle) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Process32FirstW(h: Handle, e: *mut Prozesseintrag) -> i32;
    fn Process32NextW(h: Handle, e: *mut Prozesseintrag) -> i32;
    fn OpenProcess(rechte: u32, erben: i32, pid: u32) -> Handle;
    fn QueryFullProcessImageNameW(h: Handle, flags: u32, name: *mut u16, n: *mut u32) -> i32;
    fn GetLastError() -> u32;
    fn GetLocalTime(t: *mut [u16; 8]);
    fn GlobalMemoryStatusEx(s: *mut [u32; 16]) -> i32;
    fn LoadLibraryExW(name: *const u16, h: Handle, flags: u32) -> Handle;
    fn GetProcAddress(h: Handle, name: *const u8) -> *const c_void;
    fn GetSystemFirmwareTable(art: u32, tabelle: u32, p: *mut u8, n: u32) -> u32;
}
#[link(name = "pdh", kind = "raw-dylib")]
extern "system" {
    fn PdhOpenQueryW(quelle: *const u16, nutzer: usize, abfrage: *mut Handle) -> u32;
    fn PdhAddEnglishCounterW(abfrage: Handle, pfad: *const u16, nutzer: usize, zaehler: *mut Handle) -> u32;
    fn PdhCollectQueryData(abfrage: Handle) -> u32;
    fn PdhGetFormattedCounterValue(zaehler: Handle, format: u32, art: *mut u32, wert: *mut ZaehlerWert) -> u32;
    fn PdhCloseQuery(abfrage: Handle) -> u32;
}
#[link(name = "hid", kind = "raw-dylib")]
extern "system" {
    fn HidD_GetAttributes(h: Handle, a: *mut HidKennung) -> u8;
    fn HidD_GetProductString(h: Handle, p: *mut u16, bytes: u32) -> u8;
    fn HidD_GetManufacturerString(h: Handle, p: *mut u16, bytes: u32) -> u8;
    fn HidD_GetPreparsedData(h: Handle, daten: *mut Handle) -> u8;
    fn HidD_FreePreparsedData(daten: Handle) -> u8;
    fn HidD_GetFeature(h: Handle, p: *mut u8, n: u32) -> u8;
    fn HidD_SetFeature(h: Handle, p: *const u8, n: u32) -> u8;
    fn HidP_GetCaps(daten: Handle, c: *mut [u16; 32]) -> i32;
    fn HidP_GetValueCaps(art: i32, c: *mut HidWert, n: *mut u16, daten: Handle) -> i32;
}

#[repr(C)]
struct HidKennung {
    groesse: u32,
    vid: u16,
    pid: u16,
    version: u16,
}

/// HIDP_VALUE_CAPS, soweit gebraucht
#[repr(C)]
#[derive(Clone, Copy)]
struct HidWert {
    seite: u16,
    bericht: u8,
    _alias: u8,
    _felder: [u16; 2],
    gruppe: u16,
    _gruppenseite: u16,
    _arten: [u8; 6],
    bits: u16,
    anzahl: u16,
    _rest: [u16; 5],
    _grenzen: [u32; 6],
    nutzung: u16,
    _ende: [u16; 7],
}

/// CM_NOTIFY_FILTER für alle Geräteschnittstellen
#[repr(C)]
struct Filter {
    groesse: u32,
    flags: u32,
    art: u32,
    _frei: u32,
    _auswahl: [u32; 100],
}
#[link(name = "cfgmgr32", kind = "raw-dylib")]
extern "system" {
    fn CM_Get_Device_Interface_List_SizeW(n: *mut u32, klasse: *const Guid, id: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_Interface_ListW(klasse: *const Guid, id: *const u16, puffer: *mut u16, n: u32, flags: u32) -> u32;
    fn CM_Get_Device_ID_List_SizeW(n: *mut u32, filter: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_ID_ListW(filter: *const u16, puffer: *mut u16, n: u32, flags: u32) -> u32;
    fn CM_Register_Notification(f: *const Filter, zusatz: *const c_void, ruf: extern "system" fn(Handle, *const c_void, u32, *const c_void, u32) -> u32, h: *mut Handle) -> u32;
}
#[link(name = "winusb", kind = "raw-dylib")]
extern "system" {
    fn WinUsb_Initialize(datei: Handle, usb: *mut Handle) -> i32;
    fn WinUsb_Free(usb: Handle) -> i32;
    fn WinUsb_FlushPipe(usb: Handle, rohr: u8) -> i32;
    fn WinUsb_SetPipePolicy(usb: Handle, rohr: u8, typ: u32, n: u32, wert: *const u32) -> i32;
    fn WinUsb_WritePipe(usb: Handle, rohr: u8, p: *const u8, n: u32, fertig: *mut u32, o: *mut Overlapped) -> i32;
    fn WinUsb_ReadPipe(usb: Handle, rohr: u8, p: *mut u8, n: u32, fertig: *mut u32, o: *mut Overlapped) -> i32;
}
#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    fn WmiOpenBlock(klasse: *const Guid, zugriff: u32, block: *mut Handle) -> u32;
    fn WmiCloseBlock(block: Handle) -> u32;
    fn WmiExecuteMethodW(block: Handle, instanz: *const u16, methode: u32, ein: u32, eindaten: *const u8, aus: *mut u32, ausdaten: *mut u8) -> u32;
    fn RegGetValueW(h: isize, pfad: *const u16, name: *const u16, flags: u32, typ: *mut u32, p: *mut u16, n: *mut u32) -> u32;
    fn RegOpenKeyExW(h: isize, pfad: *const u16, o: u32, rechte: u32, aus: *mut isize) -> u32;
    fn RegEnumKeyExW(h: isize, i: u32, name: *mut u16, n: *mut u32, r: *mut u32, k: *mut u16, kn: *mut u32, z: *mut u64) -> u32;
    fn RegCloseKey(h: isize) -> u32;
}
#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn EnumWindows(f: extern "system" fn(Handle, isize) -> i32, p: isize) -> i32;
    fn IsWindowVisible(h: Handle) -> i32;
    fn GetWindowThreadProcessId(h: Handle, pid: *mut u32) -> u32;
}

pub fn weit(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn fehler(text: &str) -> String {
    format!("{text} ({})", io::Error::last_os_error())
}

struct Griff(Handle);
unsafe impl Send for Griff {}
unsafe impl Sync for Griff {}
impl Drop for Griff {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != UNGUELTIG {
            unsafe { CloseHandle(self.0) };
        }
    }
}

// ---- Warten ----

/// Ereignis, auf das mehrere Threads warten können. Mit Namen gilt es auch für andere Prozesse.
pub struct Ereignis(Griff);
impl Ereignis {
    pub fn neu(bleibt: bool) -> Ereignis {
        Ereignis(Griff(unsafe { CreateEventW(null(), bleibt as i32, 0, null()) }))
    }
    pub fn benannt(name: &str) -> Ereignis {
        Ereignis(Griff(unsafe { CreateEventW(null(), 0, 0, weit(name).as_ptr()) }))
    }
    pub fn setzen(&self) {
        unsafe { SetEvent(self.0 .0) };
    }
    pub fn loeschen(&self) {
        unsafe { ResetEvent(self.0 .0) };
    }
    pub fn warten(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0 .0, ms) == 0 }
    }
    /// Nummer des ersten eingetretenen Ereignisses.
    pub fn eines(alle: &[&Ereignis], ms: u32) -> Option<usize> {
        let h: Vec<Handle> = alle.iter().map(|e| e.0 .0).collect();
        let n = unsafe { WaitForMultipleObjects(h.len() as u32, h.as_ptr(), 0, ms) } as usize;
        (n < h.len()).then_some(n)
    }
}

/// Wartet genau, ohne die Uhr des ganzen Systems zu beschleunigen und ohne den Prozessor zu belegen.
pub struct Wecker(Ereignis);
impl Wecker {
    pub fn neu() -> Wecker {
        const HOHE_AUFLOESUNG: u32 = 2;
        Wecker(Ereignis(Griff(unsafe { CreateWaitableTimerExW(null(), null(), HOHE_AUFLOESUNG, 0x1F0003) })))
    }
    fn stellen(&self, us: u64) {
        let wann = -(us as i64 * 10).max(1);
        unsafe { SetWaitableTimer(self.0 .0 .0, &wann, 0, null(), null(), 0) };
    }
    pub fn pause(&self, us: u64) {
        self.stellen(us);
        self.0.warten(1000);
    }
    /// Ergebnis: Ist das Ereignis eingetreten?
    pub fn warten(&self, ereignis: &Ereignis, us: u64) -> bool {
        self.stellen(us);
        Ereignis::eines(&[ereignis, &self.0], (us / 1000) as u32 + 1000) == Some(0)
    }
}

/// Systemweite Sperre, die sich mehrere Programme teilen.
pub struct Sperre(Griff);
pub struct Gesperrt<'a>(&'a Sperre);
impl Sperre {
    pub fn neu(name: &str) -> Sperre {
        Sperre(Griff(unsafe { CreateMutexW(null(), 0, weit(name).as_ptr()) }))
    }
    pub fn nehmen(&self, ms: u32) -> Option<Gesperrt<'_>> {
        // 0x80 = der vorige Besitzer wurde beendet, die Sperre gehört trotzdem uns
        matches!(unsafe { WaitForSingleObject(self.0 .0, ms) }, 0 | 0x80).then(|| Gesperrt(self))
    }
}
impl Drop for Gesperrt<'_> {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.0 .0 .0) };
    }
}

/// None, wenn das Programm schon läuft.
pub fn einmal(name: &str) -> Option<Sperre> {
    let (h, schon_da) = unsafe { (CreateMutexW(null(), 1, weit(name).as_ptr()), GetLastError() == 183) };
    let s = Sperre(Griff(h));
    (!schon_da && !h.is_null()).then_some(s)
}

// ---- Gemeinsamer Takt aller Animationen ----

/// Folgt der Uhr des Lian-Li-Controllers, nach der auch die Lüfter ihre Bilder abspielen; ohne ihn läuft er allein weiter.
pub struct Takt {
    start: Instant,
    versatz: AtomicU64,
}
impl Takt {
    pub fn neu() -> Takt {
        Takt { start: Instant::now(), versatz: AtomicU64::new(0f64.to_bits()) }
    }
    pub fn ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0 + f64::from_bits(self.versatz.load(Ordering::Relaxed))
    }
    pub fn abgleichen(&self, controller_ms: f64) {
        let abweichung = controller_ms - self.ms();
        // Einzelne Messungen schwanken um die USB-Laufzeit, deshalb nur sanft nachziehen
        let schritt = if abweichung.abs() > 100.0 { abweichung } else { abweichung * 0.1 };
        let alt = f64::from_bits(self.versatz.load(Ordering::Relaxed));
        self.versatz.store((alt + schritt).to_bits(), Ordering::Relaxed);
    }
    /// Nummer des Bildes, das gerade zu sehen sein soll, und Millisekunden bis zum nächsten.
    pub fn bild(&self, bilder: usize, ms: f64, versatz: f64) -> (usize, f64) {
        let t = (self.ms() + versatz).rem_euclid(bilder as f64 * ms);
        let n = ((t / ms) as usize).min(bilder - 1);
        (n, (n + 1) as f64 * ms - t)
    }
}

/// Jahr, Monat, Tag, Stunde, Minute, Sekunde
pub fn ortszeit() -> [u16; 6] {
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(&mut t) };
    [t[0], t[1], t[3], t[4], t[5], t[6]]
}

// ---- Geräte ----

/// Pfade aller angeschlossenen Geräteschnittstellen einer Klasse.
fn schnittstellen(klasse: &Guid) -> Vec<Vec<u16>> {
    unsafe {
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, klasse, null(), 0) != 0 || n <= 1 {
            return vec![];
        }
        let mut puffer = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(klasse, null(), puffer.as_mut_ptr(), n, 0) != 0 {
            return vec![];
        }
        puffer.split(|&c| c == 0).filter(|p| !p.is_empty()).map(|p| [p, &[0]].concat()).collect()
    }
}

/// Pfad der ersten angeschlossenen Geräteschnittstelle, deren Name den Text enthält.
fn geraet_finden(klasse: &Guid, teil: &str) -> Option<Vec<u16>> {
    schnittstellen(klasse).into_iter().find(|p| String::from_utf16_lossy(p).to_ascii_lowercase().contains(teil))
}
pub fn angeschlossen(klasse: &Guid, teil: &str) -> bool {
    geraet_finden(klasse, teil).is_some()
}

/// Ruft die Funktion auf, sobald ein Gerät dazukommt oder verschwindet; bis zum Ende des Programms.
pub fn geraetewechsel_melden(f: fn()) {
    extern "system" fn ruf(_: Handle, f: *const c_void, _: u32, _: *const c_void, _: u32) -> u32 {
        let f: fn() = unsafe { std::mem::transmute(f) };
        f();
        0
    }
    const ALLE_KLASSEN: u32 = 1;
    let filter = Filter { groesse: size_of::<Filter>() as u32, flags: ALLE_KLASSEN, art: 0, _frei: 0, _auswahl: [0; 100] };
    let mut h = null_mut();
    unsafe { CM_Register_Notification(&filter, f as *const c_void, ruf, &mut h) };
}

/// Kennungen aller angeschlossenen Geräte an einem Bus, etwa „USB“ oder „PCI“.
pub fn geraete_kennungen(bus: &str) -> Vec<String> {
    const VORHANDEN_AM_BUS: u32 = 0x101;
    let (bus, mut n) = (weit(bus), 0);
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut n, bus.as_ptr(), VORHANDEN_AM_BUS) != 0 {
            return vec![];
        }
        let mut puffer = vec![0u16; n as usize];
        if CM_Get_Device_ID_ListW(bus.as_ptr(), puffer.as_mut_ptr(), n, VORHANDEN_AM_BUS) != 0 { vec![] } else { texte(&puffer) }
    }
}

/// SMBIOS-Tabellen des BIOS, leer, wenn es keine gibt.
pub fn firmware_tabelle() -> Vec<u8> {
    let rsmb = u32::from_be_bytes(*b"RSMB");
    unsafe {
        let n = GetSystemFirmwareTable(rsmb, 0, null_mut(), 0);
        let mut p = vec![0u8; n as usize];
        let n = GetSystemFirmwareTable(rsmb, 0, p.as_mut_ptr(), n) as usize;
        // Davor stehen acht Bytes mit Version und Länge
        if n > 8 && n <= p.len() { p[8..n].to_vec() } else { vec![] }
    }
}

fn oeffnen(pfad: &[u16]) -> Result<Griff, io::Error> {
    const UEBERLAPPEND: u32 = 0x4000_0000;
    oeffnen_mit(pfad, 0xC000_0000, UEBERLAPPEND)
}
fn oeffnen_mit(pfad: &[u16], zugriff: u32, flags: u32) -> Result<Griff, io::Error> {
    let h = unsafe { CreateFileW(pfad.as_ptr(), zugriff, 3, null(), 3, flags, null_mut()) };
    if h == UNGUELTIG { Err(io::Error::last_os_error()) } else { Ok(Griff(h)) }
}

/// Ein Wert in einem Feature-Bericht, wie ihn das Gerät selbst beschreibt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HidFeld {
    pub seite: u16,
    pub bericht: u8,
    /// Nutzung der umgebenden Gruppe
    pub gruppe: u16,
    pub nutzung: u16,
    pub bits: u16,
    pub anzahl: u16,
}

/// Was Windows über eine HID-Schnittstelle weiß.
#[derive(Clone, Default, Debug)]
pub struct HidAngaben {
    pub pfad: Vec<u16>,
    pub vid: u16,
    pub pid: u16,
    pub hersteller: String,
    pub produkt: String,
    pub seite: u16,
    pub nutzung: u16,
    /// Längen der Eingabe-, Ausgabe- und Feature-Berichte einschließlich ihrer Nummer
    pub ein: usize,
    pub aus: usize,
    pub merkmal: usize,
    pub felder: Vec<HidFeld>,
}

pub fn hid_liste() -> Vec<Vec<u16>> {
    schnittstellen(&KLASSE_HID)
}

pub fn hid_angaben(pfad: &[u16]) -> Option<HidAngaben> {
    // Ohne Lese- und Schreibrecht geöffnet; so geht es auch bei Tastatur und Maus, die Windows für sich beansprucht
    let datei = oeffnen_mit(pfad, 0, 0).ok()?;
    let mut a = HidAngaben { pfad: pfad.to_vec(), ..Default::default() };
    unsafe {
        let mut k = HidKennung { groesse: size_of::<HidKennung>() as u32, vid: 0, pid: 0, version: 0 };
        if HidD_GetAttributes(datei.0, &mut k) == 0 {
            return None;
        }
        (a.vid, a.pid) = (k.vid, k.pid);
        let mut p = [0u16; 127];
        if HidD_GetProductString(datei.0, p.as_mut_ptr(), 252) != 0 {
            a.produkt = text(&p);
        }
        p = [0; 127];
        if HidD_GetManufacturerString(datei.0, p.as_mut_ptr(), 252) != 0 {
            a.hersteller = text(&p);
        }
        let mut daten = null_mut();
        if HidD_GetPreparsedData(datei.0, &mut daten) == 0 {
            return None;
        }
        const OK: i32 = 0x0011_0000;
        let mut c = [0u16; 32];
        if HidP_GetCaps(daten, &mut c) == OK {
            (a.nutzung, a.seite, a.ein, a.aus, a.merkmal) = (c[0], c[1], c[2] as usize, c[3] as usize, c[4] as usize);
            let mut n = c[30];
            let mut werte = vec![std::mem::zeroed::<HidWert>(); n as usize];
            if n > 0 && HidP_GetValueCaps(2, werte.as_mut_ptr(), &mut n, daten) == OK {
                a.felder = werte[..(n as usize).min(werte.len())].iter().map(|w| HidFeld { seite: w.seite, bericht: w.bericht, gruppe: w.gruppe, nutzung: w.nutzung, bits: w.bits, anzahl: w.anzahl }).collect();
            }
        }
        HidD_FreePreparsedData(daten);
    }
    Some(a)
}

/// HID-Gerät mit Zeitgrenzen beim Lesen und Schreiben.
pub struct Hid {
    datei: Griff,
    ereignis: Ereignis,
}
impl Hid {
    pub fn neu(teil: &str, bezeichnung: &str) -> Ergebnis<Hid> {
        let pfad = geraet_finden(&KLASSE_HID, teil).ok_or_else(|| tf!("{bezeichnung} ist nicht angeschlossen", "{bezeichnung} is not connected"))?;
        Hid::pfad(&pfad, bezeichnung)
    }
    pub fn pfad(pfad: &[u16], bezeichnung: &str) -> Ergebnis<Hid> {
        let datei = oeffnen(pfad).map_err(|e| tf!("{bezeichnung} lässt sich nicht öffnen ({e})", "{bezeichnung} cannot be opened ({e})"))?;
        Ok(Hid { datei, ereignis: Ereignis::neu(true) })
    }

    /// Feature-Bericht; das erste Byte ist seine Nummer.
    pub fn merkmal_holen(&self, p: &mut [u8]) -> Ergebnis<()> {
        if unsafe { HidD_GetFeature(self.datei.0, p.as_mut_ptr(), p.len() as u32) } != 0 { Ok(()) } else { Err(fehler(tx("USB-Übertragung fehlgeschlagen", "USB transfer failed"))) }
    }
    pub fn merkmal_setzen(&self, p: &[u8]) -> Ergebnis<()> {
        if unsafe { HidD_SetFeature(self.datei.0, p.as_ptr(), p.len() as u32) } != 0 { Ok(()) } else { Err(fehler(tx("USB-Übertragung fehlgeschlagen", "USB transfer failed"))) }
    }

    fn auftrag(&self) -> Overlapped {
        Overlapped { intern: 0, intern_hoch: 0, versatz: 0, ereignis: self.ereignis.0 .0 }
    }

    /// Ergebnis: Zahl der Bytes oder None, wenn die Zeit abgelaufen ist.
    fn abschliessen(&self, o: &mut Overlapped, sofort: i32, ms: u32) -> Ergebnis<Option<usize>> {
        const LAEUFT: i32 = 997;
        const ABGEBROCHEN: i32 = 995;
        if sofort == 0 && io::Error::last_os_error().raw_os_error() != Some(LAEUFT) {
            return Err(fehler(tx("USB-Übertragung fehlgeschlagen", "USB transfer failed")));
        }
        if !self.ereignis.warten(ms) {
            unsafe { CancelIoEx(self.datei.0, o) };
        }
        // Wartet auch nach einem Abbruch, bis Windows Puffer und Struktur nicht mehr benutzt
        let mut n = 0;
        if unsafe { GetOverlappedResult(self.datei.0, o, &mut n, 1) } != 0 {
            return Ok(Some(n as usize));
        }
        if io::Error::last_os_error().raw_os_error() == Some(ABGEBROCHEN) { Ok(None) } else { Err(fehler(tx("USB-Übertragung fehlgeschlagen", "USB transfer failed"))) }
    }

    pub fn schreiben(&self, daten: &[u8]) -> Ergebnis<()> {
        let mut o = self.auftrag();
        let sofort = unsafe { WriteFile(self.datei.0, daten.as_ptr(), daten.len() as u32, null_mut(), &mut o) };
        self.abschliessen(&mut o, sofort, 1000)?.map(|_| ()).ok_or_else(|| tx("Das USB-Gerät nimmt keine Daten an", "The USB device does not accept data").into())
    }

    pub fn lesen(&self, puffer: &mut [u8], ms: u32) -> Ergebnis<Option<usize>> {
        let mut o = self.auftrag();
        let sofort = unsafe { ReadFile(self.datei.0, puffer.as_mut_ptr(), puffer.len() as u32, null_mut(), &mut o) };
        self.abschliessen(&mut o, sofort, ms)
    }
}

/// USB-Gerät am Microsoft-Treiber WinUSB, Endpunkt 1 in beide Richtungen, 64-Byte-Pakete.
pub struct WinUsb {
    usb: Handle,
    _datei: Griff,
}
unsafe impl Send for WinUsb {}
impl WinUsb {
    pub fn neu(klasse: &Guid, teil: &str, bezeichnung: &str) -> Ergebnis<WinUsb> {
        let pfad = geraet_finden(klasse, teil).ok_or_else(|| tf!("{bezeichnung} ist nicht angeschlossen", "{bezeichnung} is not connected"))?;
        let datei = oeffnen(&pfad).map_err(|e| tf!("{bezeichnung} lässt sich nicht öffnen, läuft L-Connect noch? ({e})", "{bezeichnung} cannot be opened, is L-Connect still running? ({e})"))?;
        let mut usb = null_mut();
        if unsafe { WinUsb_Initialize(datei.0, &mut usb) } == 0 {
            return Err(fehler(&tf!("{bezeichnung} lässt sich nicht öffnen, läuft L-Connect noch?", "{bezeichnung} cannot be opened, is L-Connect still running?")));
        }
        for (rohr, ms) in [(0x01u8, 200u32), (0x81, 60)] {
            unsafe { WinUsb_SetPipePolicy(usb, rohr, 3, 4, &ms) };
        }
        Ok(WinUsb { usb, _datei: datei })
    }

    pub fn senden(&self, paket: &[u8; 64]) -> Ergebnis<()> {
        let mut n = 0;
        if unsafe { WinUsb_WritePipe(self.usb, 0x01, paket.as_ptr(), 64, &mut n, null_mut()) } == 0 { Err(fehler(tx("USB-Senden fehlgeschlagen", "USB send failed"))) } else { Ok(()) }
    }

    /// Verwirft Altes, sendet die Anfrage und liest bis zur gewünschten Länge oder bis nichts mehr kommt.
    pub fn fragen(&self, anfrage: &[u8; 64], laenge: usize) -> Ergebnis<Vec<u8>> {
        unsafe { WinUsb_FlushPipe(self.usb, 0x81) };
        self.senden(anfrage)?;
        let mut antwort = Vec::with_capacity(laenge + 64);
        while antwort.len() < laenge {
            let (mut paket, mut n) = ([0u8; 64], 0);
            if unsafe { WinUsb_ReadPipe(self.usb, 0x81, paket.as_mut_ptr(), 64, &mut n, null_mut()) } == 0 || n == 0 {
                break;
            }
            antwort.extend(&paket[..n as usize]);
        }
        antwort.resize(laenge, 0);
        Ok(antwort)
    }
}
impl Drop for WinUsb {
    fn drop(&mut self) {
        unsafe { WinUsb_Free(self.usb) };
    }
}

// ---- Messwerte für das Display der Tastatur ----

#[repr(C)]
struct ZaehlerWert {
    zustand: u32,
    wert: f64,
}

/// Belegter Arbeitsspeicher in Prozent.
pub fn speicher_belegt() -> Option<i32> {
    let mut s = [0u32; 16];
    s[0] = size_of_val(&s) as u32;
    (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then_some(s[1] as i32)
}

/// Auslastung und Takt des Prozessors aus den Leistungszählern von Windows.
pub struct Prozessorwerte {
    abfrage: Handle,
    zaehler: [Handle; 3],
    zuletzt: Option<(Instant, Option<(i32, i32)>)>,
}
impl Prozessorwerte {
    pub fn neu() -> Option<Prozessorwerte> {
        let mut p = Prozessorwerte { abfrage: null_mut(), zaehler: [null_mut(); 3], zuletzt: None };
        unsafe {
            if PdhOpenQueryW(null(), 0, &mut p.abfrage) != 0 {
                return None;
            }
            for (z, name) in p.zaehler.iter_mut().zip(["% Processor Utility", "Processor Frequency", "% Processor Performance"]) {
                if PdhAddEnglishCounterW(p.abfrage, weit(&format!(r"\Processor Information(_Total)\{name}")).as_ptr(), 0, z) != 0 {
                    return None;
                }
            }
            // Die erste Messung ist nur der Anfang des Zeitraums, über den gemittelt wird
            PdhCollectQueryData(p.abfrage);
        }
        Some(p)
    }

    /// Prozent und Megahertz; beide Werte stammen aus derselben Messung.
    pub fn lesen(&mut self) -> Option<(i32, i32)> {
        if let Some((_, w)) = self.zuletzt.filter(|z| z.0.elapsed().as_millis() < 900) {
            return w;
        }
        let ergebnis = (|| unsafe {
            if PdhCollectQueryData(self.abfrage) != 0 {
                return None;
            }
            let mut w = [0.0; 3];
            for (w, z) in w.iter_mut().zip(self.zaehler) {
                let mut roh = ZaehlerWert { zustand: 0, wert: 0.0 };
                if PdhGetFormattedCounterValue(z, 0x200, null_mut(), &mut roh) != 0 {
                    return None;
                }
                *w = roh.wert;
            }
            Some((w[0].round().clamp(0.0, 100.0) as i32, (w[1] * w[2] / 100.0).round() as i32))
        })();
        self.zuletzt = Some((Instant::now(), ergebnis));
        ergebnis
    }
}
impl Drop for Prozessorwerte {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.abfrage) };
    }
}

/// Erste NVIDIA-Grafikkarte über die Bibliothek, die mit deren Treiber kommt.
pub struct Grafikkarte {
    karte: Handle,
    temperatur: unsafe extern "C" fn(Handle, u32, *mut u32) -> u32,
    auslastung: unsafe extern "C" fn(Handle, *mut [u32; 2]) -> u32,
    takt: unsafe extern "C" fn(Handle, u32, *mut u32) -> u32,
}
impl Grafikkarte {
    pub fn neu() -> Option<Grafikkarte> {
        const NUR_SYSTEM32: u32 = 0x800;
        unsafe {
            let dll = LoadLibraryExW(weit("nvml.dll").as_ptr(), null_mut(), NUR_SYSTEM32);
            if dll.is_null() {
                return None;
            }
            let f = |name: &std::ffi::CStr| Some(GetProcAddress(dll, name.as_ptr().cast())).filter(|f| !f.is_null());
            let start: unsafe extern "C" fn() -> u32 = std::mem::transmute(f(c"nvmlInit_v2")?);
            let finden: unsafe extern "C" fn(u32, *mut Handle) -> u32 = std::mem::transmute(f(c"nvmlDeviceGetHandleByIndex_v2")?);
            let mut karte = null_mut();
            if start() != 0 || finden(0, &mut karte) != 0 {
                return None;
            }
            Some(Grafikkarte {
                karte,
                temperatur: std::mem::transmute(f(c"nvmlDeviceGetTemperature")?),
                auslastung: std::mem::transmute(f(c"nvmlDeviceGetUtilizationRates")?),
                takt: std::mem::transmute(f(c"nvmlDeviceGetClockInfo")?),
            })
        }
    }

    /// 0 = Temperatur, 1 = Auslastung, 2 = Takt
    pub fn lesen(&self, was: usize) -> Option<i32> {
        let mut w = [0u32; 2];
        let fehler = unsafe {
            match was {
                0 => (self.temperatur)(self.karte, 0, &mut w[0]),
                1 => (self.auslastung)(self.karte, &mut w),
                _ => (self.takt)(self.karte, 0, &mut w[0]),
            }
        };
        (fehler == 0).then_some(w[0] as i32)
    }
}

// ---- BIOS-Schnittstelle ----

/// Nur auf diesem Mainboard ist die Belegung des Lüfterchips bekannt
pub const MAINBOARD: &str = "ROG CROSSHAIR VIII DARK HERO";

/// Ports und Lüfterchip über die WMI-Schnittstelle des ASUS-BIOS, ohne Umweg über den WMI-Dienst.
/// Braucht Adminrechte, aber weder Treiber noch ASUS-Software.
pub struct Bios {
    block: Handle,
    instanz: Vec<u16>,
}
unsafe impl Send for Bios {}
impl Bios {
    /// Zum Steuern, nur auf dem Mainboard, an dem das erprobt ist.
    pub fn neu() -> Ergebnis<Bios> {
        if registry_text(HKLM, r"HARDWARE\DESCRIPTION\System\BIOS", "BaseBoardProduct").as_deref() != Some(MAINBOARD) {
            return Err(tf!("Diese Steuerung ist nur für das {MAINBOARD} gedacht", "This control only works with the {MAINBOARD}"));
        }
        Bios::oeffnen()
    }

    /// Ohne Prüfung des Mainboards; der Aufrufer darf damit auf fremden Mainboards nur den Lüfterchip lesen.
    pub fn oeffnen() -> Ergebnis<Bios> {
        let klasse = Guid(0x466747A0, 0x70EC, 0x11DE, [0x8A, 0x39, 0x08, 0x00, 0x20, 0x0C, 0x9A, 0x66]);
        let mut block = null_mut();
        match unsafe { WmiOpenBlock(&klasse, 0x10, &mut block) } {
            0 => Ok(Bios { block, instanz: weit(r"ACPI\PNP0C14\ASUSWMI_0") }),
            f => Err(tf!("Die BIOS-Schnittstelle lässt sich nicht öffnen (Fehler {f})", "The BIOS interface cannot be opened (error {f})")),
        }
    }

    fn aufruf(&self, methode: &[u8; 4], ein: &[u8]) -> Ergebnis<u8> {
        let (mut aus, mut n) = ([0u8; 16], 16);
        match unsafe { WmiExecuteMethodW(self.block, self.instanz.as_ptr(), u32::from_le_bytes(*methode), ein.len() as u32, ein.as_ptr(), &mut n, aus.as_mut_ptr()) } {
            0 => Ok(aus[0]),
            f => Err(tf!("BIOS-Aufruf fehlgeschlagen (Fehler {f})", "BIOS call failed (error {f})")),
        }
    }

    pub fn port_lesen(&self, port: u16) -> Ergebnis<u8> {
        self.aufruf(b"BOIR", &port.to_le_bytes())
    }
    pub fn port_schreiben(&self, port: u16, wert: u8) -> Ergebnis<()> {
        let p = port.to_le_bytes();
        self.aufruf(b"BOIW", &[p[0], p[1], wert]).map(|_| ())
    }
    pub fn chip_lesen(&self, bank: u8, register: u8) -> Ergebnis<u8> {
        self.aufruf(b"MWHR", &[bank, register])
    }
    pub fn chip_schreiben(&self, bank: u8, register: u8, wert: u8) -> Ergebnis<()> {
        self.aufruf(b"MWHW", &[bank, register, wert]).map(|_| ())
    }
}
impl Drop for Bios {
    fn drop(&mut self) {
        unsafe { WmiCloseBlock(self.block) };
    }
}

/// Alle Angaben zur HID-Schnittstelle eines Geräts, auf die die Bedingung passt.
pub fn hid_suchen(kennung: &str, passt: impl Fn(&HidAngaben) -> bool) -> Option<HidAngaben> {
    let (vid, pid) = kennung.strip_prefix("hid:")?.split_once(':')?;
    let teil = format!("vid_{vid}&pid_{pid}");
    hid_liste().iter().filter(|p| String::from_utf16_lossy(p).to_ascii_lowercase().contains(&teil)).filter_map(|p| hid_angaben(p)).find(|a| passt(a))
}

// ---- Registry und Prozesse ----

pub const HKCU: isize = 0x8000_0001u32 as i32 as isize;
pub const HKLM: isize = 0x8000_0002u32 as i32 as isize;

pub fn registry_text(wurzel: isize, pfad: &str, name: &str) -> Option<String> {
    let (mut p, mut n) = ([0u16; 1024], 2048u32);
    let f = unsafe { RegGetValueW(wurzel, weit(pfad).as_ptr(), weit(name).as_ptr(), 2, null_mut(), p.as_mut_ptr(), &mut n) };
    (f == 0).then(|| text(&p))
}

/// Mehrzeiliger Eintrag (REG_MULTI_SZ), leer, wenn es ihn nicht gibt.
pub fn registry_liste(wurzel: isize, pfad: &str, name: &str) -> Vec<String> {
    let (mut p, mut n) = ([0u16; 2048], 4096u32);
    let f = unsafe { RegGetValueW(wurzel, weit(pfad).as_ptr(), weit(name).as_ptr(), 0x20, null_mut(), p.as_mut_ptr(), &mut n) };
    if f == 0 { texte(&p) } else { vec![] }
}

pub fn registry_schluessel(wurzel: isize, pfad: &str) -> Vec<String> {
    let mut namen = vec![];
    unsafe {
        let mut h = 0;
        if RegOpenKeyExW(wurzel, weit(pfad).as_ptr(), 0, 0x20019, &mut h) != 0 {
            return namen;
        }
        for i in 0.. {
            let (mut p, mut n) = ([0u16; 256], 256);
            if RegEnumKeyExW(h, i, p.as_mut_ptr(), &mut n, null_mut(), null_mut(), null_mut(), null_mut()) != 0 {
                break;
            }
            namen.push(text(&p));
        }
        RegCloseKey(h);
    }
    namen
}

fn text(p: &[u16]) -> String {
    String::from_utf16_lossy(p.split(|&c| c == 0).next().unwrap_or(&[]))
}

/// Mehrere Texte hintereinander, jeder mit einer Null am Ende
fn texte(p: &[u16]) -> Vec<String> {
    p.split(|&c| c == 0).filter(|t| !t.is_empty()).map(String::from_utf16_lossy).collect()
}

/// Ruft die Funktion mit Name und Nummer jedes laufenden Prozesses auf.
pub fn prozesse(mut f: impl FnMut(&str, u32)) {
    unsafe {
        let schnappschuss = Griff(CreateToolhelp32Snapshot(2, 0));
        if schnappschuss.0 == UNGUELTIG {
            return;
        }
        let mut e: Prozesseintrag = std::mem::zeroed();
        e.groesse = std::mem::size_of::<Prozesseintrag>() as u32;
        let mut weiter = Process32FirstW(schnappschuss.0, &mut e);
        while weiter != 0 {
            f(&text(&e.exe), e.pid);
            weiter = Process32NextW(schnappschuss.0, &mut e);
        }
    }
}

pub fn prozesspfad(pid: u32) -> Option<String> {
    // Diese eingeschränkte Abfrage reicht auch bei Spielen mit Anti-Cheat
    let h = Griff(unsafe { OpenProcess(0x1000, 0, pid) });
    let (mut p, mut n) = ([0u16; 1024], 1024);
    (!h.0.is_null() && unsafe { QueryFullProcessImageNameW(h.0, 0, p.as_mut_ptr(), &mut n) } != 0).then(|| text(&p))
}

/// Prozesse mit sichtbarem Fenster.
pub fn fensterprozesse() -> Vec<u32> {
    extern "system" fn jedes(h: Handle, p: isize) -> i32 {
        unsafe {
            if IsWindowVisible(h) != 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(h, &mut pid);
                (*(p as *mut Vec<u32>)).push(pid);
            }
        }
        1
    }
    let mut pids: Vec<u32> = vec![];
    unsafe { EnumWindows(jedes, &mut pids as *mut _ as isize) };
    pids.sort_unstable();
    pids.dedup();
    pids
}

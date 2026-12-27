//! Installation und Deinstallation. Beides steckt im Programm selbst: Heißt die Datei „…Setup….exe“, öffnet sie statt
//! des Programms diesen Installer. So gibt es nur eine Datei, und sie braucht keinen fremden Setup-Baukasten.

use crate::{skins, system::{self, weit, Ereignis}, ui::*, zeichen};
use std::{cell::RefCell, path::{Path, PathBuf}, sync::mpsc::{channel, Receiver}, time::{Duration, Instant}};
use windows::{
    core::{w, Interface, BOOL, BSTR, GUID, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::ID2D1Bitmap, Dwm::*, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*, TaskScheduler::*, Threading::*, Variant::VARIANT},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const NAME: &str = "Frostwave";
const SCHLUESSEL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Frostwave";
const SEITE: &str = env!("CARGO_PKG_REPOSITORY");
const MELDUNG: u32 = WM_APP + 1;
const BREITE: f32 = 620.0;
const HOEHE: f32 = 470.0;

#[derive(Clone, Copy)]
pub struct Wahl {
    autostart: bool,
    startmenue: bool,
    desktop: bool,
    daten_behalten: bool,
}

// ---- Orte ----

fn ordner(id: &GUID) -> PathBuf {
    unsafe {
        let Ok(p) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) else { return PathBuf::new() };
        let text = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        PathBuf::from(text)
    }
}
fn ziel() -> PathBuf {
    ordner(&FOLDERID_ProgramFiles).join(NAME)
}
fn exe() -> PathBuf {
    ziel().join("Frostwave.exe")
}
fn im_startmenue() -> PathBuf {
    ordner(&FOLDERID_CommonPrograms).join("Frostwave.lnk")
}
fn auf_desktop() -> PathBuf {
    ordner(&FOLDERID_PublicDesktop).join("Frostwave.lnk")
}
fn daten() -> PathBuf {
    ordner(&FOLDERID_ProgramData).join(NAME)
}

impl Wahl {
    /// Beim Aktualisieren gilt, was schon eingerichtet ist.
    fn neu() -> Wahl {
        let da = exe().exists();
        Wahl {
            autostart: !da || aufgaben().and_then(|o| unsafe { o.GetTask(&BSTR::from(NAME)) }).is_ok(),
            startmenue: !da || im_startmenue().exists(),
            desktop: da && auf_desktop().exists(),
            daten_behalten: true,
        }
    }
}

// ---- Arbeitsschritte ----

type Ergebnis<T> = Result<T, String>;

fn kontext<T, E: std::fmt::Display>(e: Result<T, E>, was: &str) -> Ergebnis<T> {
    e.map_err(|e| format!("{was}: {e}"))
}

fn aufgaben() -> windows::core::Result<ITaskFolder> {
    unsafe {
        let dienst: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let leer = VARIANT::default();
        dienst.Connect(&leer, &leer, &leer, &leer)?;
        dienst.GetFolder(&BSTR::from("\\"))
    }
}

/// Start bei der Anmeldung mit Administratorrechten, ohne dass Windows jedes Mal nachfragt.
fn autostart_einrichten() -> windows::core::Result<()> {
    let sicher = |t: String| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let umgebung = |n: &str| std::env::var(n).unwrap_or_default();
    let ich = sicher(format!("{}\\{}", umgebung("USERDOMAIN"), umgebung("USERNAME")));
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>{NAME}</Author><Description>Startet {NAME} bei der Anmeldung.</Description></RegistrationInfo>
<Triggers><LogonTrigger><UserId>{ich}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Ich"><UserId>{ich}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><Priority>5</Priority></Settings>
<Actions Context="Ich"><Exec><Command>{}</Command><Arguments>--tray</Arguments></Exec></Actions>
</Task>"#,
        sicher(exe().display().to_string())
    );
    let leer = VARIANT::default();
    unsafe { aufgaben()?.RegisterTask(&BSTR::from(NAME), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &leer, &leer, TASK_LOGON_INTERACTIVE_TOKEN, &leer)? };
    Ok(())
}
fn aufgabe_loeschen() {
    if let Ok(o) = aufgaben() {
        let _ = unsafe { o.DeleteTask(&BSTR::from(NAME), 0) };
    }
}

fn verknuepfen(wo: &Path) -> windows::core::Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe().as_path()))?;
        l.SetWorkingDirectory(&HSTRING::from(ziel().as_path()))?;
        l.SetDescription(w!("Lüfter, Pumpe und Beleuchtung steuern"))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(wo), true)
    }
}

/// Eintrag unter Einstellungen > Apps, von dort wird auch deinstalliert.
fn anmelden() -> windows::core::Result<()> {
    let exe = exe().display().to_string();
    let kb = std::fs::metadata(&exe).map_or(0, |m| m.len() / 1024) as u32;
    unsafe {
        let mut h = HKEY::default();
        RegCreateKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(SCHLUESSEL), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut h, None).ok()?;
        for (name, wert) in [
            ("DisplayName", NAME.into()),
            ("DisplayVersion", env!("CARGO_PKG_VERSION").into()),
            ("Publisher", NAME.into()),
            ("DisplayIcon", exe.clone()),
            ("InstallLocation", ziel().display().to_string()),
            ("UninstallString", format!("\"{exe}\" --deinstallieren")),
            ("QuietUninstallString", format!("\"{exe}\" --deinstallieren --still")),
            ("URLInfoAbout", String::from(SEITE)),
        ] {
            let b: Vec<u8> = weit(&wert).iter().flat_map(|v| v.to_le_bytes()).collect();
            let _ = RegSetValueExW(h, &HSTRING::from(name), None, REG_SZ, Some(&b));
        }
        for (name, wert) in [("NoModify", 1u32), ("NoRepair", 1), ("EstimatedSize", kb)] {
            let _ = RegSetValueExW(h, &HSTRING::from(name), None, REG_DWORD, Some(&wert.to_le_bytes()));
        }
        let _ = RegCloseKey(h);
    }
    Ok(())
}

/// Beendet das laufende Programm. Es stellt dabei Lüfter, Pumpe und Licht auf die normalen Werte zurück.
fn beenden() -> Ergebnis<()> {
    let laufende = || {
        let mut pids = vec![];
        system::prozesse(|name, pid| {
            if name.eq_ignore_ascii_case("Frostwave.exe") && pid != std::process::id() {
                pids.push(pid);
            }
        });
        pids
    };
    let warten = |s: u64| {
        let zeit = Instant::now();
        while !laufende().is_empty() {
            if zeit.elapsed() > Duration::from_secs(s) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        true
    };
    if !laufende().is_empty() {
        Ereignis::benannt(&format!("{NAME}.Beenden")).setzen();
        if !warten(20) {
            for pid in laufende() {
                unsafe {
                    if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                        let _ = TerminateProcess(p, 1);
                        let _ = CloseHandle(p);
                    }
                }
            }
            if !warten(5) {
                return Err("Das laufende Programm lässt sich nicht beenden. Bitte den PC neu starten und es noch einmal versuchen.".into());
            }
        }
    }
    Ok(())
}

fn starten(autostart: bool) {
    let leer = VARIANT::default();
    let ueber_aufgabe = autostart && aufgaben().and_then(|o| unsafe { o.GetTask(&BSTR::from(NAME))?.Run(&leer) }).is_ok();
    if !ueber_aufgabe {
        let _ = std::process::Command::new(exe()).arg("--tray").current_dir(ziel()).spawn();
    }
}

fn installieren(w: Wahl, melden: &dyn Fn(&str)) -> Ergebnis<()> {
    // Erst alles bereitlegen, dann das laufende Programm anhalten: So sind die Lüfter nur kurz ohne Steuerung.
    melden("Dateien werden kopiert …");
    let ich = kontext(std::env::current_exe(), "Eigene Datei")?;
    let selbst = ich == exe();
    let neu = ziel().join("Frostwave.neu");
    if !selbst {
        kontext(std::fs::create_dir_all(ziel()), "Programmordner")?;
        // Inhalt statt Datei kopieren, sonst käme die Markierung „aus dem Internet“ mit
        kontext(std::fs::read(&ich).and_then(|d| std::fs::write(&neu, d)), "Programmdatei")?;
    }
    melden("Laufende Version wird beendet …");
    beenden()?;
    let rest = || -> Ergebnis<()> {
        melden("Frostwave wird eingerichtet …");
        if !selbst {
            // Virenscanner halten eine frische Datei manchmal noch kurz fest
            let mut e = std::fs::rename(&neu, exe());
            for _ in 0..20 {
                if e.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
                e = std::fs::rename(&neu, exe());
            }
            kontext(e, "Programmdatei")?;
        }
        if w.autostart {
            kontext(autostart_einrichten(), "Autostart")?;
        } else {
            aufgabe_loeschen();
        }
        for (an, wo) in [(w.startmenue, im_startmenue()), (w.desktop, auf_desktop())] {
            if an {
                kontext(verknuepfen(&wo), "Verknüpfung")?;
            } else {
                let _ = std::fs::remove_file(&wo);
            }
        }
        kontext(anmelden(), "Eintrag in den Apps")
    };
    let e = rest();
    // Auch nach einem Fehler soll wieder etwas die Lüfter steuern
    melden("Frostwave wird gestartet …");
    if exe().exists() {
        starten(w.autostart && e.is_ok());
    }
    e
}

fn entfernen(w: Wahl, melden: &dyn Fn(&str)) -> Ergebnis<()> {
    melden("Frostwave wird beendet …");
    beenden()?;
    melden("Frostwave wird entfernt …");
    aufgabe_loeschen();
    let _ = std::fs::remove_file(im_startmenue());
    let _ = std::fs::remove_file(auf_desktop());
    let _ = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, &HSTRING::from(SCHLUESSEL)) };
    if !w.daten_behalten && daten().exists() {
        kontext(std::fs::remove_dir_all(daten()), "Einstellungen löschen")?;
    }
    Ok(())
}

/// Ein Programm kann seine eigene Datei nicht löschen; das übernimmt gleich danach die Eingabeaufforderung.
fn datei_loeschen() {
    use std::os::windows::process::CommandExt;
    let (exe, ziel) = (exe(), ziel());
    if std::env::current_exe().ok().as_ref() != Some(&exe) {
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_dir(&ziel);
        return;
    }
    let system = ordner(&FOLDERID_System);
    let befehl = format!("/d /c \"ping -n 3 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"\"", exe.display(), ziel.display());
    const OHNE_FENSTER: u32 = 0x0800_0000;
    let _ = std::process::Command::new(system.join("cmd.exe")).raw_arg(befehl).current_dir(&system).creation_flags(OHNE_FENSTER).spawn();
}

// ---- Fenster ----

enum Stand {
    Frage,
    Arbeit(String),
    Fertig,
    Fehler(String),
}

pub struct Ansicht {
    weg: bool,
    wahl: Wahl,
    neuer: bool,
    stand: Stand,
    mainboard: Option<String>,
    bilder: Option<(ID2D1Bitmap, ID2D1Bitmap)>,
    los: bool,
    zu: bool,
    oeffnen: bool,
}

impl Ansicht {
    fn neu(weg: bool) -> Ansicht {
        let mainboard = system::registry_text(system::HKLM, r"HARDWARE\DESCRIPTION\System\BIOS", "BaseBoardProduct");
        Ansicht { weg, wahl: Wahl::neu(), neuer: exe().exists(), stand: Stand::Frage, mainboard, bilder: None, los: false, zu: false, oeffnen: false }
    }

    /// Für Bilder der einzelnen Zustände, ohne dass etwas installiert wird.
    pub fn muster(n: usize) -> Ansicht {
        let mut a = Ansicht::neu(n >= 4);
        a.wahl = Wahl { autostart: true, startmenue: true, desktop: false, daten_behalten: true };
        a.neuer = false;
        a.stand = match n % 4 {
            0 => Stand::Frage,
            1 => Stand::Arbeit("Frostwave wird eingerichtet …".into()),
            2 => Stand::Fertig,
            _ => Stand::Fehler("Programmdatei: Zugriff verweigert (os error 5)".into()),
        };
        a
    }

    pub fn zeichnen(&mut self, ui: &mut Ui, pixel: (u32, u32), massstab: f32) {
        let s = ui.skin;
        if self.bilder.is_none() {
            let (b, h) = (pixel.0 as usize, pixel.1 as usize);
            let p = skins::hintergrund(s, b, h, massstab);
            ui.z.milch_setzen(Some(&skins::milchglas(&p, b, h, massstab, s.karte)), pixel, massstab);
            ui.z.schatten_setzen(s.radius, s.hell);
            let n = (96.0 * massstab) as usize;
            self.bilder = ui.z.bild_erzeugen(&p, b, h).zip(ui.z.bild_durchsichtig(&zeichen::punkte(n, zeichen::EIS, true), n));
        }
        ui.beginnen();
        ui.grenze = r(0.0, 0.0, BREITE, HOEHE);
        if let Some((grund, logo)) = &self.bilder {
            ui.z.bild(grund, r(0.0, 0.0, pixel.0 as f32 / massstab, pixel.1 as f32 / massstab));
            ui.z.bild(logo, r(36.0, 32.0, 96.0, 96.0));
        }
        ui.titel(NAME, r(152.0, 38.0, 420.0, 50.0), 38.0, s.text);
        let zeile = if self.weg { "Deinstallation".into() } else { format!("Lüfter, Pumpe und Licht in einem Programm  ·  {}", env!("CARGO_PKG_VERSION")) };
        ui.leise(&zeile, r(153.0, 90.0, 430.0, 24.0), 14.0, Lage::Links);

        let a = r(36.0, 154.0, BREITE - 72.0, 210.0);
        ui.karte(a);
        let zeile = |n: usize| r(a.x + 24.0, a.y + 18.0 + n as f32 * 44.0, a.b - 48.0, 36.0);
        match &self.stand {
            Stand::Frage if self.weg => {
                ui.fett("Frostwave von diesem PC entfernen?", zeile(0), 16.0, Lage::Links);
                ui.absatz("Lüfter, Pumpe und Beleuchtung laufen danach wieder mit den Einstellungen von Mainboard und Geräten.", r(a.x + 24.0, a.y + 58.0, a.b - 48.0, 60.0), 14.0);
                ui.schalter(id("daten", 0), zeile(3), "Meine Einstellungen behalten", &mut self.wahl.daten_behalten);
            }
            Stand::Frage => {
                ui.schalter(id("wahl", 0), zeile(0), "Bei der Anmeldung starten (empfohlen)", &mut self.wahl.autostart);
                ui.schalter(id("wahl", 1), zeile(1), "Eintrag im Startmenü", &mut self.wahl.startmenue);
                ui.schalter(id("wahl", 2), zeile(2), "Verknüpfung auf dem Desktop", &mut self.wahl.desktop);
                let passt = self.mainboard.as_deref() == Some(system::MAINBOARD);
                let text = match &self.mainboard {
                    _ if passt => "Mainboard erkannt: ROG Crosshair VIII Dark Hero".into(),
                    Some(m) => format!("{m}: Die Pumpe wird hier nicht gesteuert."),
                    None => "Mainboard nicht erkannt: Die Pumpe wird hier nicht gesteuert.".into(),
                };
                let y = zeile(3);
                ui.symbol(if passt { '\u{E73E}' } else { '\u{E7BA}' }, r(y.x, y.y, 22.0, y.h), 15.0, s.akzent);
                ui.leise(&text, r(y.x + 30.0, y.y, y.b - 30.0, y.h), 13.0, Lage::Links);
            }
            Stand::Arbeit(text) => {
                ui.symbol('\u{E895}', r(a.x, a.y + 46.0, a.b, 48.0), 34.0, s.akzent);
                ui.fett(text, r(a.x, a.y + 110.0, a.b, 30.0), 16.0, Lage::Mitte);
            }
            Stand::Fertig => {
                ui.symbol('\u{E930}', r(a.x, a.y + 34.0, a.b, 48.0), 38.0, s.akzent);
                ui.fett(if self.weg { "Frostwave ist entfernt." } else { "Fertig. Frostwave läuft." }, r(a.x, a.y + 98.0, a.b, 30.0), 18.0, Lage::Mitte);
                let text = if self.weg { "Danke fürs Ausprobieren." } else { "Du findest es als Symbol neben der Uhr." };
                ui.leise(text, r(a.x, a.y + 132.0, a.b, 26.0), 14.0, Lage::Mitte);
            }
            Stand::Fehler(text) => {
                ui.fett("Das hat nicht geklappt", zeile(0), 16.0, Lage::Links);
                ui.absatz(text, r(a.x + 24.0, a.y + 58.0, a.b - 48.0, 120.0), 14.0);
            }
        }

        let rechts = r(BREITE - 36.0 - 190.0, 396.0, 190.0, 42.0);
        let links = r(rechts.x - 142.0, 396.0, 130.0, 42.0);
        match &self.stand {
            Stand::Frage | Stand::Fehler(_) => {
                self.zu |= ui.knopf(id("zu", 0), links, "Abbrechen", false);
                let text = match (&self.stand, self.weg, self.neuer) {
                    (Stand::Fehler(_), ..) => "Noch einmal versuchen",
                    (_, true, _) => "Entfernen",
                    (_, _, true) => "Aktualisieren",
                    _ => "Installieren",
                };
                self.los |= ui.knopf(id("los", 0), rechts, text, true);
            }
            Stand::Fertig if self.weg => self.zu |= ui.knopf(id("zu", 0), rechts, "Schließen", true),
            Stand::Fertig => {
                self.zu |= ui.knopf(id("zu", 0), links, "Schließen", false);
                self.oeffnen |= ui.knopf(id("auf", 0), rechts, "Frostwave öffnen", true);
            }
            Stand::Arbeit(_) => {}
        }
        ui.beenden();
    }
}

enum Nachricht {
    Schritt(String),
    Ende(Ergebnis<()>),
}

struct Fenster {
    hwnd: HWND,
    ui: Ui,
    ansicht: Ansicht,
    dpi: f32,
    heiss: u64,
    post: Option<Receiver<Nachricht>>,
}

thread_local! {
    static FENSTER: RefCell<Option<Fenster>> = const { RefCell::new(None) };
}
fn mit<T>(f: impl FnOnce(&mut Fenster) -> T) -> Option<T> {
    FENSTER.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn erledigen(weg: bool, w: Wahl, melden: &dyn Fn(&str)) -> Ergebnis<()> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if weg { entfernen(w, melden) } else { installieren(w, melden) }
}

impl Fenster {
    fn pixel(&self) -> (u32, u32) {
        let mut c = RECT::default();
        unsafe { drop(GetClientRect(self.hwnd, &mut c)) };
        (c.right.max(1) as u32, c.bottom.max(1) as u32)
    }
    fn zeichnen(&mut self) {
        let pixel = self.pixel();
        for _ in 0..3 {
            unsafe { self.ui.z.ziel.BeginDraw() };
            self.ansicht.zeichnen(&mut self.ui, pixel, self.dpi / 96.0);
            if unsafe { self.ui.z.ziel.EndDraw(None, None) }.is_err() {
                self.ansicht.bilder = None;
                if let Ok(z) = Zeichner::neu(Some(self.hwnd), pixel.0, pixel.1, self.dpi) {
                    self.ui.z = z;
                }
            } else if !self.ui.nochmal {
                break;
            }
        }
        if std::mem::take(&mut self.ansicht.los) {
            self.arbeiten();
        }
        if std::mem::take(&mut self.ansicht.oeffnen) {
            // Frostwave selbst öffnet das Fenster; dafür muss es nach vorn dürfen
            let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
            Ereignis::benannt(&format!("{NAME}.Zeigen")).setzen();
            self.ansicht.zu = true;
        }
        if self.ansicht.zu {
            let _ = unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }

    fn arbeiten(&mut self) {
        let (sender, post) = channel();
        self.post = Some(post);
        self.ansicht.stand = Stand::Arbeit("Einen Moment …".into());
        let (h, weg, wahl) = (self.hwnd.0 as isize, self.ansicht.weg, self.ansicht.wahl);
        std::thread::spawn(move || {
            let senden = |n| {
                let _ = sender.send(n);
                let _ = unsafe { PostMessageW(Some(HWND(h as _)), MELDUNG, WPARAM(0), LPARAM(0)) };
            };
            let e = erledigen(weg, wahl, &|t| senden(Nachricht::Schritt(t.into())));
            senden(Nachricht::Ende(e));
        });
        unsafe { drop(InvalidateRect(Some(self.hwnd), None, false)) };
    }
}

unsafe extern "system" fn fenster_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let neu = || drop(InvalidateRect(Some(h), None, false));
    let maus = |f: &mut Fenster| {
        let s = f.dpi / 96.0;
        f.ui.e.maus = ((lp.0 & 0xFFFF) as i16 as f32 / s, (lp.0 >> 16 & 0xFFFF) as i16 as f32 / s);
    };
    match m {
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
            mit(|f| f.zeichnen());
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            mit(|f| {
                maus(f);
                let heiss = f.ui.unter(f.ui.e.maus);
                if heiss != f.heiss {
                    f.heiss = heiss;
                    neu();
                }
            });
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
        }
        WM_MOUSELEAVE => {
            mit(|f| (f.ui.e.maus, f.heiss) = ((-1.0, -1.0), 0));
            neu();
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP => {
            let unten = m != WM_LBUTTONUP;
            if unten {
                SetCapture(h);
            } else {
                let _ = ReleaseCapture();
            }
            mit(|f| {
                maus(f);
                (f.ui.e.druck, f.ui.e.los) = (unten, !unten);
                f.zeichnen();
            });
        }
        WM_KEYDOWN => match wp.0 as u16 {
            taste::ESC => drop(PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0))),
            t @ (taste::TAB | taste::ENTER | taste::LEER) => drop(mit(|f| {
                f.ui.e.taste = t;
                f.ui.e.umschalt = GetKeyState(VK_SHIFT.0 as i32) < 0;
                f.zeichnen();
            })),
            _ => {}
        },
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            mit(|f| f.dpi = (wp.0 & 0xFFFF) as f32);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_SIZE => {
            mit(|f| {
                let (b, h) = f.pixel();
                f.ansicht.bilder = None;
                f.ui.z.groesse(b, h, f.dpi);
            });
            neu();
        }
        MELDUNG => {
            mit(|f| {
                while let Some(n) = f.post.as_ref().and_then(|p| p.try_recv().ok()) {
                    f.ansicht.stand = match n {
                        Nachricht::Schritt(t) => Stand::Arbeit(t),
                        Nachricht::Ende(Ok(())) => Stand::Fertig,
                        Nachricht::Ende(Err(e)) => Stand::Fehler(e),
                    };
                }
            });
            neu();
        }
        WM_CLOSE => {
            // Mittendrin schließen hinterließe eine halbe Installation
            if mit(|f| matches!(f.ansicht.stand, Stand::Arbeit(_))) != Some(true) {
                let _ = DestroyWindow(h);
            }
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

/// Installer oder Deinstaller. `still` = ohne Fenster, mit den üblichen Einstellungen.
pub fn ausfuehren(weg: bool, still: bool) {
    let fertig = if still {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let e = erledigen(weg, Wahl::neu(), &|_| {});
        if let Err(e) = &e {
            let _ = std::fs::write(std::env::temp_dir().join("Frostwave-Setup.txt"), e);
            std::process::exit(1);
        }
        true
    } else {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let _ = unsafe { fenster_zeigen(weg) };
        FENSTER.with(|f| f.borrow_mut().take()).is_some_and(|f| matches!(f.ansicht.stand, Stand::Fertig))
    };
    if weg && fertig {
        datei_loeschen();
    }
}

unsafe fn fenster_zeigen(weg: bool) -> windows::core::Result<()> {
    let modul: HINSTANCE = GetModuleHandleW(None)?.into();
    let klasse = w!("FrostwaveSetup");
    let symbol = |n| LoadImageW(Some(modul), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(n), GetSystemMetrics(n), LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
    RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(fenster_proc), hInstance: modul, lpszClassName: klasse, hIcon: symbol(SM_CXICON), hIconSm: symbol(SM_CXSMICON), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(monitor, &mut i);
    let (mut dpi, mut dpi_y) = (96, 96);
    let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    let stil = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut a = RECT { left: 0, top: 0, right: (BREITE * dpi as f32 / 96.0) as i32, bottom: (HOEHE * dpi as f32 / 96.0) as i32 };
    let _ = AdjustWindowRectExForDpi(&mut a, stil, false, WINDOW_EX_STYLE(0), dpi);
    let (b, h) = (a.right - a.left, a.bottom - a.top);
    let titel = if weg { w!("Frostwave entfernen") } else { w!("Frostwave Setup") };
    let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), klasse, titel, stil, (i.rcWork.left + i.rcWork.right - b) / 2, (i.rcWork.top + i.rcWork.bottom - h) / 2, b, h, None, None, Some(modul), None)?;
    let skin = skins::skin(skins::SETUP);
    let (dunkel, rahmen) = (BOOL::from(true), COLORREF(skin.rahmen >> 16 & 0xFF | skin.rahmen & 0xFF00 | (skin.rahmen & 0xFF) << 16));
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dunkel as *const BOOL).cast(), 4);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, (&rahmen as *const COLORREF).cast(), 4);
    let mut c = RECT::default();
    let _ = GetClientRect(hwnd, &mut c);
    let z = Zeichner::neu(Some(hwnd), c.right as u32, c.bottom as u32, dpi as f32)?;
    let mut f = Fenster { hwnd, ui: Ui::neu(z, skin), ansicht: Ansicht::neu(weg), dpi: dpi as f32, heiss: 0, post: None };
    f.zeichnen();
    FENSTER.with(|x| *x.borrow_mut() = Some(f));
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    Ok(())
}

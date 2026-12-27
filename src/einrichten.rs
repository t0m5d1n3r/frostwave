//! Installation und Deinstallation. Beides steckt im Programm selbst: Heißt die Datei „…Setup….exe“, öffnet sie statt
//! des Programms diesen Installer. So gibt es nur eine Datei, und sie braucht keinen fremden Setup-Baukasten.

use crate::{geraete::{self, Geraet}, konfig::Konfig, seiten::geraetezeile, skins, sprache::{self, tf, tx, Sprache}, system::{self, weit, Ereignis}, ui::*, zeichen};
use std::{cell::RefCell, collections::BTreeMap, path::{Path, PathBuf}, sync::mpsc::{channel, Receiver}, time::{Duration, Instant}};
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
const HOEHE: f32 = 600.0;
pub const GROESSE: (usize, usize) = (BREITE as usize, HOEHE as usize);

#[derive(Clone)]
pub struct Wahl {
    autostart: bool,
    startmenue: bool,
    desktop: bool,
    daten_behalten: bool,
    /// Nur gesetzt, wenn sie im Installer umgestellt wurde
    sprache: Option<Sprache>,
    /// Gewählte und abgewählte Geräte; None, solange nichts erkannt ist
    geraete: Option<BTreeMap<String, bool>>,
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
fn einstellungen() -> PathBuf {
    daten().join("config.json")
}

/// Übernimmt Sprache und Geräte aus dem Installer. Unlesbare Einstellungen bleiben, wie sie sind.
fn auswahl_merken(datei: &Path, s: Option<Sprache>, geraete: Option<BTreeMap<String, bool>>) {
    if s.is_none() && geraete.is_none() {
        return;
    }
    if let Ok(mut k) = Konfig::laden(datei) {
        k.sprache = s.unwrap_or(k.sprache);
        // Gerade nicht angeschlossene Geräte behalten ihre bisherige Wahl
        k.geraete.extend(geraete.unwrap_or_default());
        let _ = datei.parent().map(std::fs::create_dir_all);
        let _ = k.speichern(datei);
    }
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
            sprache: None,
            geraete: None,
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
    let beschreibung = tf!("Startet {NAME} bei der Anmeldung.", "Starts {NAME} when you sign in.");
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>{NAME}</Author><Description>{beschreibung}</Description></RegistrationInfo>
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
        l.SetDescription(&HSTRING::from(tx("Lüfter, Pumpe und Beleuchtung steuern", "Control fans, pump and lighting")))?;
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
                return Err(tx("Das laufende Programm lässt sich nicht beenden. Bitte den PC neu starten und es noch einmal versuchen.", "The running app cannot be closed. Please restart the PC and try again.").into());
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
    melden(tx("Dateien werden kopiert …", "Copying files …"));
    let ich = kontext(std::env::current_exe(), tx("Eigene Datei", "Setup file"))?;
    let selbst = ich == exe();
    let neu = ziel().join("Frostwave.neu");
    if !selbst {
        kontext(std::fs::create_dir_all(ziel()), tx("Programmordner", "Program folder"))?;
        // Inhalt statt Datei kopieren, sonst käme die Markierung „aus dem Internet“ mit
        kontext(std::fs::read(&ich).and_then(|d| std::fs::write(&neu, d)), tx("Programmdatei", "Program file"))?;
    }
    melden(tx("Laufende Version wird beendet …", "Closing the running version …"));
    beenden()?;
    let rest = || -> Ergebnis<()> {
        melden(tx("Frostwave wird eingerichtet …", "Setting up Frostwave …"));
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
            kontext(e, tx("Programmdatei", "Program file"))?;
        }
        auswahl_merken(&einstellungen(), w.sprache, w.geraete.clone());
        if w.autostart {
            kontext(autostart_einrichten(), tx("Autostart", "Autostart"))?;
        } else {
            aufgabe_loeschen();
        }
        for (an, wo) in [(w.startmenue, im_startmenue()), (w.desktop, auf_desktop())] {
            if an {
                kontext(verknuepfen(&wo), tx("Verknüpfung", "Shortcut"))?;
            } else {
                let _ = std::fs::remove_file(&wo);
            }
        }
        kontext(anmelden(), tx("Eintrag in den Apps", "Entry in Apps"))
    };
    let e = rest();
    // Auch nach einem Fehler soll wieder etwas die Lüfter steuern
    melden(tx("Frostwave wird gestartet …", "Starting Frostwave …"));
    if exe().exists() {
        starten(w.autostart && e.is_ok());
    }
    e
}

fn entfernen(w: Wahl, melden: &dyn Fn(&str)) -> Ergebnis<()> {
    melden(tx("Frostwave wird beendet …", "Closing Frostwave …"));
    beenden()?;
    melden(tx("Frostwave wird entfernt …", "Removing Frostwave …"));
    aufgabe_loeschen();
    let _ = std::fs::remove_file(im_startmenue());
    let _ = std::fs::remove_file(auf_desktop());
    let _ = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, &HSTRING::from(SCHLUESSEL)) };
    if !w.daten_behalten && daten().exists() {
        kontext(std::fs::remove_dir_all(daten()), tx("Einstellungen löschen", "Delete settings"))?;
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
    /// Erkannte Geräte zur Auswahl
    Geraete,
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
    /// None, solange die Erkennung läuft
    gefunden: Option<Vec<Geraet>>,
    suchen: bool,
    bilder: Option<(ID2D1Bitmap, ID2D1Bitmap)>,
    los: bool,
    zu: bool,
    oeffnen: bool,
}

impl Ansicht {
    fn neu(weg: bool) -> Ansicht {
        let stand = if weg { Stand::Frage } else { Stand::Geraete };
        Ansicht { weg, wahl: Wahl::neu(), neuer: exe().exists(), stand, gefunden: None, suchen: !weg, bilder: None, los: false, zu: false, oeffnen: false }
    }

    /// Ergebnis der Erkennung. Was schon einmal gewählt oder in diesem Fenster umgeschaltet wurde, bleibt so.
    fn eintragen(&mut self, liste: Vec<Geraet>) {
        let mut wahl = self.wahl.geraete.take().unwrap_or_else(|| Konfig::laden(&einstellungen()).map(|k| k.geraete).unwrap_or_default());
        for g in liste.iter().filter(|g| g.steuerbar()) {
            let an = g.gewaehlt(&wahl);
            wahl.insert(g.id.clone(), an);
        }
        (self.wahl.geraete, self.gefunden) = (Some(wahl), Some(liste));
    }

    /// Für Bilder der einzelnen Zustände, ohne dass etwas installiert wird.
    pub fn muster(n: usize) -> Ansicht {
        let mut a = Ansicht::neu((4..8).contains(&n));
        a.wahl = Wahl { autostart: true, startmenue: true, desktop: false, daten_behalten: true, sprache: None, geraete: Some(Default::default()) };
        a.neuer = false;
        if n == 9 {
            a.eintragen(geraete::muster());
        }
        a.stand = match n % 4 {
            _ if n >= 8 => Stand::Geraete,
            0 => Stand::Frage,
            1 => Stand::Arbeit(tx("Frostwave wird eingerichtet …", "Setting up Frostwave …").into()),
            2 => Stand::Fertig,
            _ => Stand::Fehler(tx("Programmdatei: Zugriff verweigert (os error 5)", "Program file: Access denied (os error 5)").into()),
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
        let zeile = if self.weg { tx("Deinstallation", "Uninstall").into() } else { tf!("Lüfter, Pumpe und Licht in einem Programm  ·  {}", "Fans, pump and lights in one app  ·  {}", env!("CARGO_PKG_VERSION")) };
        ui.leise(&zeile, r(153.0, 90.0, 430.0, 24.0), 14.0, Lage::Links);

        if matches!(self.stand, Stand::Frage | Stand::Geraete) {
            if let Some(n) = ui.auswahl("sprache", r(BREITE - 36.0 - 92.0, 38.0, 98.0, 32.0), &["DE", "EN"], sprache::englisch() as usize) {
                let neu = [Sprache::Deutsch, Sprache::Englisch][n];
                sprache::setzen(neu);
                (self.wahl.sprache, ui.nochmal) = (Some(neu), true);
            }
        }

        let a = r(36.0, 154.0, BREITE - 72.0, 346.0);
        ui.karte(a);
        // Kurze Meldungen stehen in der Mitte der Karte
        let mitte = a.y + 68.0;
        let zeile = |n: usize| r(a.x + 24.0, a.y + 18.0 + n as f32 * 44.0, a.b - 48.0, 36.0);
        match &self.stand {
            Stand::Geraete => {
                ui.fett(tx("Erkannte Geräte", "Detected devices"), r(a.x + 24.0, a.y + 12.0, 300.0, 34.0), 16.0, Lage::Links);
                if self.gefunden.is_none() {
                    ui.symbol('\u{E721}', r(a.x, mitte + 30.0, a.b, 48.0), 34.0, s.akzent);
                    ui.fett(tx("Geräte werden gesucht …", "Looking for devices …"), r(a.x, mitte + 94.0, a.b, 30.0), 16.0, Lage::Mitte);
                }
                if let Some(liste) = &self.gefunden {
                    self.suchen |= ui.knopf(id("suchen", 0), r(a.x + a.b - 24.0 - 120.0, a.y + 13.0, 120.0, 32.0), tx("Neu suchen", "Search again"), false);
                    const Z: f32 = 35.0;
                    let f = r(a.x + 20.0, a.y + 56.0, a.b - 40.0, 7.0 * Z);
                    let hoch = liste.len() as f32 * Z;
                    ui.scroll = ui.scroll.clamp(0.0, (hoch - f.h).max(0.0));
                    let (alles, y) = (ui.grenze, f.y - ui.scroll);
                    ui.grenze = f;
                    ui.z.ausschnitt(Some(r(f.x - 6.0, f.y, f.b + 12.0, f.h)));
                    let wahl = self.wahl.geraete.get_or_insert_default();
                    for (i, g) in liste.iter().enumerate() {
                        geraetezeile(ui, i, r(f.x + 4.0, y + i as f32 * Z, f.b - 8.0, Z), g, wahl);
                    }
                    ui.z.ausschnitt(None);
                    ui.grenze = alles;
                    if hoch > f.h {
                        let l = f.h * f.h / hoch;
                        ui.z.flaeche(r(a.x + a.b - 10.0, f.y + (f.h - l) * ui.scroll / (hoch - f.h), 4.0, l), 2.0, s.text.mit(0.4));
                    }
                    ui.leise(tx("Später änderbar auf der Seite System. Fehlt ein Gerät, kannst du es dort melden.", "You can change this later on the System page, and report a missing device there."), r(a.x + 24.0, a.y + a.h - 38.0, a.b - 48.0, 26.0), 12.5, Lage::Links);
                }
            }
            Stand::Frage if self.weg => {
                ui.fett(tx("Frostwave von diesem PC entfernen?", "Remove Frostwave from this PC?"), zeile(0), 16.0, Lage::Links);
                ui.absatz(tx("Lüfter, Pumpe und Beleuchtung laufen danach wieder mit den Einstellungen von Mainboard und Geräten.", "Fans, pump and lighting will then use the settings of the motherboard and devices again."), r(a.x + 24.0, a.y + 58.0, a.b - 48.0, 60.0), 14.0);
                ui.schalter(id("daten", 0), zeile(3), tx("Meine Einstellungen behalten", "Keep my settings"), &mut self.wahl.daten_behalten);
            }
            Stand::Frage => {
                ui.schalter(id("wahl", 0), zeile(0), tx("Bei der Anmeldung starten (empfohlen)", "Start when I sign in (recommended)"), &mut self.wahl.autostart);
                ui.schalter(id("wahl", 1), zeile(1), tx("Eintrag im Startmenü", "Start menu entry"), &mut self.wahl.startmenue);
                ui.schalter(id("wahl", 2), zeile(2), tx("Verknüpfung auf dem Desktop", "Desktop shortcut"), &mut self.wahl.desktop);
                if self.gefunden.is_some() {
                    let wahl = self.wahl.geraete.clone().unwrap_or_default();
                    let steuerbar = || self.gefunden.iter().flatten().filter(|g| g.steuerbar());
                    let (an, alle) = (steuerbar().filter(|g| g.gewaehlt(&wahl)).count(), steuerbar().count());
                    let y = zeile(3);
                    ui.symbol('\u{E73E}', r(y.x + 6.0, y.y, 26.0, y.h), 15.0, s.akzent);
                    ui.leise(&tf!("{an} von {alle} steuerbaren Geräten ausgewählt", "{an} of {alle} controllable devices selected"), r(y.x + 54.0, y.y, y.b - 54.0, y.h), 13.5, Lage::Links);
                }
            }
            Stand::Arbeit(text) => {
                ui.symbol('\u{E895}', r(a.x, mitte + 46.0, a.b, 48.0), 34.0, s.akzent);
                ui.fett(text, r(a.x, mitte + 110.0, a.b, 30.0), 16.0, Lage::Mitte);
            }
            Stand::Fertig => {
                ui.symbol('\u{E930}', r(a.x, mitte + 34.0, a.b, 48.0), 38.0, s.akzent);
                ui.fett(if self.weg { tx("Frostwave ist entfernt.", "Frostwave has been removed.") } else { tx("Fertig. Frostwave läuft.", "Done. Frostwave is running.") }, r(a.x, mitte + 98.0, a.b, 30.0), 18.0, Lage::Mitte);
                let text = if self.weg { tx("Danke fürs Ausprobieren.", "Thanks for trying it out.") } else { tx("Du findest es als Symbol neben der Uhr.", "You will find its icon next to the clock.") };
                ui.leise(text, r(a.x, mitte + 132.0, a.b, 26.0), 14.0, Lage::Mitte);
            }
            Stand::Fehler(text) => {
                ui.fett(tx("Das hat nicht geklappt", "That did not work"), zeile(0), 16.0, Lage::Links);
                ui.absatz(text, r(a.x + 24.0, a.y + 58.0, a.b - 48.0, 120.0), 14.0);
            }
        }

        let rechts = r(BREITE - 36.0 - 190.0, HOEHE - 70.0, 190.0, 42.0);
        let links = r(rechts.x - 142.0, HOEHE - 70.0, 130.0, 42.0);
        match &self.stand {
            Stand::Geraete => {
                self.zu |= ui.knopf(id("zu", 0), links, tx("Abbrechen", "Cancel"), false);
                if ui.knopf(id("weiter", 0), rechts, tx("Weiter", "Next"), true) {
                    self.stand = Stand::Frage;
                }
            }
            Stand::Frage if !self.weg => {
                if ui.knopf(id("zurueck", 0), links, tx("Zurück", "Back"), false) {
                    self.stand = Stand::Geraete;
                }
                self.los |= ui.knopf(id("los", 0), rechts, if self.neuer { tx("Aktualisieren", "Update") } else { tx("Installieren", "Install") }, true);
            }
            Stand::Frage | Stand::Fehler(_) => {
                self.zu |= ui.knopf(id("zu", 0), links, tx("Abbrechen", "Cancel"), false);
                let text = if matches!(self.stand, Stand::Fehler(_)) { tx("Noch einmal versuchen", "Try again") } else { tx("Entfernen", "Remove") };
                self.los |= ui.knopf(id("los", 0), rechts, text, true);
            }
            Stand::Fertig if self.weg => self.zu |= ui.knopf(id("zu", 0), rechts, tx("Schließen", "Close"), true),
            Stand::Fertig => {
                self.zu |= ui.knopf(id("zu", 0), links, tx("Schließen", "Close"), false);
                self.oeffnen |= ui.knopf(id("auf", 0), rechts, tx("Frostwave öffnen", "Open Frostwave"), true);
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
    suche: Option<Receiver<Vec<Geraet>>>,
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
        if std::mem::take(&mut self.ansicht.suchen) {
            self.suchen();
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

    /// Sucht neben der Bedienung her; manche Geräte antworten langsam.
    fn suchen(&mut self) {
        let (sender, suche) = channel();
        (self.suche, self.ansicht.gefunden) = (Some(suche), None);
        let h = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let _ = sender.send(geraete::alle());
            let _ = unsafe { PostMessageW(Some(HWND(h as _)), MELDUNG, WPARAM(0), LPARAM(0)) };
        });
        unsafe { drop(InvalidateRect(Some(self.hwnd), None, false)) };
    }

    fn arbeiten(&mut self) {
        let (sender, post) = channel();
        self.post = Some(post);
        self.ansicht.stand = Stand::Arbeit(tx("Einen Moment …", "One moment …").into());
        let (h, weg, wahl) = (self.hwnd.0 as isize, self.ansicht.weg, self.ansicht.wahl.clone());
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
        WM_MOUSEWHEEL => {
            mit(|f| f.ui.scroll = (f.ui.scroll - (wp.0 >> 16) as i16 as f32 * 0.6).max(0.0));
            neu();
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
                if let Some(liste) = f.suche.as_ref().and_then(|s| s.try_recv().ok()) {
                    f.suche = None;
                    f.ansicht.eintragen(liste);
                }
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
    sprache::setzen(Konfig::laden(&einstellungen()).map_or(Sprache::Automatisch, |k| k.sprache));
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
    let titel = HSTRING::from(if weg { tx("Frostwave entfernen", "Remove Frostwave") } else { "Frostwave Setup" });
    let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), klasse, &titel, stil, (i.rcWork.left + i.rcWork.right - b) / 2, (i.rcWork.top + i.rcWork.bottom - h) / 2, b, h, None, None, Some(modul), None)?;
    let skin = skins::skin(skins::SETUP);
    let (dunkel, rahmen) = (BOOL::from(true), COLORREF(skin.rahmen >> 16 & 0xFF | skin.rahmen & 0xFF00 | (skin.rahmen & 0xFF) << 16));
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dunkel as *const BOOL).cast(), 4);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, (&rahmen as *const COLORREF).cast(), 4);
    let mut c = RECT::default();
    let _ = GetClientRect(hwnd, &mut c);
    let z = Zeichner::neu(Some(hwnd), c.right as u32, c.bottom as u32, dpi as f32)?;
    let mut f = Fenster { hwnd, ui: Ui::neu(z, skin), ansicht: Ansicht::neu(weg), dpi: dpi as f32, heiss: 0, post: None, suche: None };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprache_aendert_sonst_nichts() {
        let ordner = std::env::temp_dir().join(format!("frostwave-sprache-{}", std::process::id()));
        let datei = ordner.join("config.json");
        auswahl_merken(&datei, Some(Sprache::Englisch), None); // Neuinstallation: noch keine Datei da
        let mut k = Konfig::laden(&datei).unwrap();
        assert_eq!(k, Konfig { sprache: Sprache::Englisch, ..Default::default() });
        k.pumpe_prozent = 25;
        k.speichern(&datei).unwrap();
        auswahl_merken(&datei, Some(Sprache::Deutsch), None);
        assert_eq!(Konfig::laden(&datei).unwrap(), Konfig { sprache: Sprache::Deutsch, ..k });
        let wahl = |id: &str, an| Some(BTreeMap::from([(id.to_string(), an)]));
        auswahl_merken(&datei, None, wahl("ram", false));
        auswahl_merken(&datei, None, wahl("aura", true));
        auswahl_merken(&datei, None, None);
        let k = Konfig::laden(&datei).unwrap();
        assert!(k.sprache == Sprache::Deutsch && k.pumpe_prozent == 25 && k.geraete == BTreeMap::from([("aura".into(), true), ("ram".into(), false)]));
        std::fs::write(&datei, "kaputt").unwrap();
        auswahl_merken(&datei, Some(Sprache::Englisch), None);
        assert_eq!(std::fs::read_to_string(&datei).unwrap(), "kaputt");
        std::fs::remove_dir_all(ordner).unwrap();
    }
}
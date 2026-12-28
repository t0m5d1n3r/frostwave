//! Hardware-Bericht für Geräte, die Frostwave noch nicht kennt. Er entsteht nur auf Wunsch und nur auf diesem PC: Der
//! Nutzer sieht ihn vollständig, kann Zeilen löschen und verschickt ihn selbst. Seriennummern, Namen und Pfade bleiben weg.

use crate::{
    eingabe,
    geraete::{self, Art, Geraet, Weg},
    luefter,
    sprache::{self, tx},
    system::*,
};
use std::collections::BTreeMap;
use windows::{
    core::{Interface, BSTR, HSTRING},
    Win32::{
        Foundation::{HANDLE, HWND},
        System::{Com::*, DataExchange::*, Memory::*, Variant::VARIANT},
        UI::{Shell::*, WindowsAndMessaging::AllowSetForegroundWindow},
    },
};

pub const DATEI: &str = "hardware-bericht.txt";
const FORMULAR: &str = "https://github.com/t0m5d1n3r/frostwave/issues/new";
/// GitHub nimmt höchstens 65536 Zeichen an, und im Formular steht noch mehr
const HOECHSTENS: usize = 50_000;
/// Genau so heißen die Möglichkeiten im Formular
const ERGEBNISSE: [&str; 2] = ["Detected, no control / Erkannt, aber nicht steuerbar", "Not detected / Wird nicht erkannt"];

/// Etwas, das gefunden wurde, sich aber noch nicht steuern lässt.
#[derive(Clone, PartialEq, Debug)]
pub struct Offen {
    pub art: Art,
    pub name: String,
    /// USB-Kennung, leer bei Mainboard, RAM und Grafikkarte
    pub kennung: String,
    pub grafik: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Teil {
    /// Nummer der Schnittstelle, etwa „mi_02 col01“
    ort: String,
    seite: u16,
    nutzung: u16,
    ein: usize,
    aus: usize,
    merkmal: usize,
    berichte: Vec<u8>,
}

/// Ein USB- oder Bluetooth-Gerät mit allen seinen Schnittstellen.
#[derive(Clone, Default, Debug)]
pub struct Usb {
    vid: u16,
    pid: u16,
    firma: String,
    name: String,
    art: Option<Art>,
    teile: Vec<Teil>,
    /// Schnittstellen ohne HID: Treiber und Bezeichnung
    treiber: Vec<String>,
}
impl Usb {
    fn kennung(&self) -> String {
        format!("{:04x}:{:04x}", self.vid, self.pid)
    }
    fn bezeichnung(&self) -> String {
        geraete::benennen(&self.firma, &self.name, tx("Gerät ohne Namen", "unnamed device"))
    }
}

/// Alles, was Windows über die Hardware weiß und was beim Einbauen hilft.
#[derive(Clone, Default, Debug)]
pub struct Hardware {
    system: Vec<(&'static str, String)>,
    board: String,
    board_firma: String,
    speicher: Vec<String>,
    grafik: Vec<String>,
    smbus: Vec<String>,
    usb: Vec<Usb>,
    programme: Vec<&'static str>,
}

// ---- Sammeln ----

/// Text aus Geräten oder BIOS in einer Zeile, ohne Steuerzeichen und ohne das Zeichen, mit dem GitHub Textblöcke beendet.
fn sauber(t: &str) -> String {
    let t: String = t.chars().filter(|c| !c.is_control() && *c != '`').take(90).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Aus dem Pfad nur die Nummern der Schnittstelle; der Rest enthält je nach Gerät eine Serien- oder Funkadresse.
fn ort(pfad: &str) -> String {
    let p = pfad.to_ascii_lowercase();
    ["&mi_", "&col"].iter().filter_map(|m| {
        let i = p.find(m)?;
        let zahl: String = p[i + m.len()..].chars().take(2).filter(|c| c.is_ascii_hexdigit()).collect();
        (zahl.len() == 2).then(|| format!("{}{zahl}", &m[1..]))
    }).collect::<Vec<_>>().join(" ")
}

/// VID und PID aus einer Kennung wie `USB\VID_0B05&PID_18F3&MI_00\…`
fn vid_pid(kennung: &str) -> Option<(u16, u16)> {
    let k = kennung.to_ascii_lowercase();
    let zahl = |m: &str| k.find(m).and_then(|i| k.get(i + 4..i + 8)).and_then(|t| u16::from_str_radix(t, 16).ok());
    Some((zahl("vid_")?, zahl("pid_")?))
}

const PROGRAMME: &[(&str, &str)] = &[
    ("L-Connect-Service.exe", "L-Connect"), ("AISuite3.exe", "AI Suite 3"), ("AsusFanControlService.exe", "ASUS Fan Control"), ("LightingService.exe", "ASUS Aura"), ("ArmouryCrate.Service.exe", "Armoury Crate"),
    ("iCUE.exe", "iCUE"), ("NZXT CAM.exe", "NZXT CAM"), ("OpenRGB.exe", "OpenRGB"), ("SignalRgb.exe", "SignalRGB"), ("MSI.CentralServer.exe", "MSI Center"), ("RGBFusion.exe", "RGB Fusion"), ("GCC.exe", "Gigabyte Control Center"),
    ("RazerAppEngine.exe", "Razer Synapse"), ("Razer Synapse 3.exe", "Razer Synapse"), ("lghub_agent.exe", "Logitech G HUB"), ("SteelSeriesGG.exe", "SteelSeries GG"), ("FanControl.exe", "FanControl"), ("MSIAfterburner.exe", "MSI Afterburner"), ("GPUTweakIII.exe", "GPU Tweak III"), ("MasterPlus.exe", "MasterPlus"), ("TT RGB Plus.exe", "TT RGB Plus"),
];

pub fn sammeln() -> Hardware {
    let mut h = Hardware::default();
    let bios = |n: &str| sauber(&registry_text(HKLM, r"HARDWARE\DESCRIPTION\System\BIOS", n).unwrap_or_default());
    (h.board, h.board_firma) = (bios("BaseBoardProduct"), geraete::kurz(&bios("BaseBoardManufacturer")));
    let windows = |n: &str| registry_text(HKLM, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", n).unwrap_or_default();
    let bau = windows("CurrentBuild");
    let elf = bau.parse::<u32>().is_ok_and(|b| b >= 22000);
    h.system = vec![
        ("windows", format!("{} {} ({bau})", if elf { 11 } else { 10 }, windows("DisplayVersion"))),
        ("system", format!("{} {}", bios("SystemManufacturer"), bios("SystemProductName"))),
        ("board", format!("{} | {} | {}", bios("BaseBoardManufacturer"), h.board, bios("BaseBoardVersion"))),
        ("bios", format!("{} {} {}", bios("BIOSVendor"), bios("BIOSVersion"), bios("BIOSReleaseDate"))),
        ("cpu", sauber(&registry_text(HKLM, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default())),
        // Nur öffnen, nichts aufrufen
        ("asus bios interface", if Bios::oeffnen().is_ok() { "yes" } else { "no" }.into()),
        ("cpu temperature readable", if h.board == MAINBOARD || luefter::temperatur_lesbar(&h.board_firma, &h.board) { "supported" } else { "no" }.into()),
    ];
    h.speicher = geraete::module(&firmware_tabelle()).iter().map(|m| {
        let bauart = match m.bauart { 24 => "DDR3".into(), 26 => "DDR4".into(), 34 => "DDR5".into(), 27..=30 | 35 => "LPDDR".into(), n => format!("type {n}") };
        format!("{} | {} MB | {bauart} | {} MT/s", sauber(&m.name), m.mb, m.takt)
    }).collect();

    let mut usb: BTreeMap<(u16, u16), Usb> = BTreeMap::new();
    let mut gruppen: BTreeMap<(u16, u16), Vec<HidAngaben>> = BTreeMap::new();
    for a in hid_liste().iter().filter_map(|p| hid_angaben(p)) {
        gruppen.entry((a.vid, a.pid)).or_default().push(a);
    }
    // Sicherheitsschlüssel gehen niemanden etwas an
    gruppen.retain(|_, t| t.iter().all(|a| a.seite != 0xF1D0));
    for ((vid, pid), mut teile) in gruppen {
        teile.sort_by(|a, b| a.pfad.cmp(&b.pfad));
        let text = |f: fn(&HidAngaben) -> &str| teile.iter().map(f).find(|p| !p.trim().is_empty()).map(sauber).unwrap_or_default();
        let (name, firma) = (text(|a| &a.produkt), text(|a| &a.hersteller));
        // Funkgeräte lassen sich umbenennen und tragen dann oft den Namen ihres Besitzers
        let funk = teile.iter().any(|a| String::from_utf16_lossy(&a.pfad).to_lowercase().contains("-0000-1000-8000-00805f9b34fb"));
        usb.insert((vid, pid), Usb {
            vid, pid,
            firma: geraete::hersteller(vid).map_or_else(|| if funk { String::new() } else { geraete::kurz(&firma) }, String::from),
            art: geraete::art_bestimmen(&name, &teile),
            name: if funk { "Bluetooth".into() } else { name },
            teile: teile.iter().map(|a| {
                let mut berichte: Vec<u8> = a.felder.iter().map(|f| f.bericht).collect();
                berichte.sort_unstable();
                berichte.dedup();
                Teil { ort: ort(&String::from_utf16_lossy(&a.pfad)), seite: a.seite, nutzung: a.nutzung, ein: a.ein, aus: a.aus, merkmal: a.merkmal, berichte }
            }).collect(),
            treiber: vec![],
        });
    }

    let angabe = |kennung: &str, name: &str| registry_text(HKLM, &format!(r"SYSTEM\CurrentControlSet\Enum\{kennung}"), name).unwrap_or_default();
    // „@oem12.inf,%name%;Klartext“
    let bezeichnung = |k: &str| {
        let t = Some(angabe(k, "FriendlyName")).filter(|t| !t.is_empty()).unwrap_or_else(|| angabe(k, "DeviceDesc"));
        sauber(t.rsplit(';').next().unwrap_or(""))
    };
    for k in geraete_kennungen("USB") {
        // Nur Geräte ohne eigenen Windows-Treiber; Laufwerke, Drucker, Kameras, Handys und Netzwerk bleiben außen vor
        let (Some((vid, pid)), dienst, klasse) = (vid_pid(&k), angabe(&k, "Service").to_lowercase(), angabe(&k, "ClassGUID").to_lowercase()) else { continue };
        const HANDYS: [&str; 2] = ["{3f966bd9-fa04-4ec5-991c-d326973b5128}", "{eec5ad98-8080-425f-922a-dabf3de3f69a}"];
        if !matches!(dienst.as_str(), "" | "winusb" | "libusbk" | "libusb0") || HANDYS.contains(&klasse.as_str()) {
            continue;
        }
        let name = bezeichnung(&k);
        let u = usb.entry((vid, pid)).or_insert_with(|| Usb { vid, pid, firma: geraete::hersteller(vid).unwrap_or("").into(), name: name.clone(), ..Default::default() });
        u.treiber.push(format!("{} driver={} {name}", ort(&k), if dienst.is_empty() { "none" } else { &dienst }).trim().into());
    }
    h.usb = usb.into_values().collect();

    for k in geraete_kennungen("PCI") {
        let teil = k.split('\\').nth(1).unwrap_or("").to_string();
        if angabe(&k, "ClassGUID").eq_ignore_ascii_case("{4d36e968-e325-11ce-bfc1-08002be10318}") {
            h.grafik.push(format!("{} | {teil}", bezeichnung(&k)));
        } else if registry_liste(HKLM, &format!(r"SYSTEM\CurrentControlSet\Enum\{k}"), "CompatibleIDs").iter().any(|c| c.to_uppercase().contains("CC_0C05")) {
            h.smbus.push(teil);
        }
    }
    prozesse(|name, _| h.programme.extend(PROGRAMME.iter().filter(|p| p.0.eq_ignore_ascii_case(name)).map(|p| p.1)));
    h.programme.sort_unstable();
    h.programme.dedup();
    h
}

// ---- Auswerten ----

/// Hersteller, von denen es Lüftersteuerungen oder Wasserkühlungen mit USB gibt
const KUEHLER: [u16; 13] = [0x1E71, 0x1B1C, 0x0CF2, 0x264A, 0x2516, 0x0416, 0x0C70, 0x3633, 0x0B05, 0x1462, 0x0DB0, 0x3842, 0x1044];

/// Bedient Frostwave dieses Gerät schon, selbst oder über OpenRGB?
fn schon_steuerbar(u: &Usb, geraete: &[Geraet]) -> bool {
    let gibt = |id: &str| geraete.iter().any(|g| g.id == id && g.steuerbar());
    let (vid, pid) = (format!("vid_{:04x}", u.vid), format!("pid_{:04x}", u.pid));
    let openrgb = geraete.iter().filter(|g| g.weg == Weg::OpenRgb).map(|g| g.id.to_lowercase()).any(|id| id.contains(&vid) && id.contains(&pid));
    openrgb || ["hid:", eingabe::VORSATZ].iter().any(|v| gibt(&format!("{v}{}", u.kennung()))) || match (u.vid, u.pid) {
        (0x0B05, 0x18F3) => gibt(geraete::AURA),
        (0x0B05, 0x1ACE) => gibt(geraete::AZOTH),
        (0x0416, 0x8040 | 0x8041) => gibt(geraete::LIANLI),
        _ => false,
    }
}

/// Wie wahrscheinlich sich an dem Gerät Licht oder Lüfter steuern lassen; 0 = wohl nichts dergleichen.
fn gewicht(u: &Usb) -> i32 {
    // Eine herstellereigene Schnittstelle, über die sich etwas senden lässt, ist der übliche Weg dorthin
    let hid = u.teile.iter().any(|t| t.seite >= 0xFF00 && (t.aus > 0 || t.merkmal > 0));
    let steuerweg = hid || u.treiber.iter().any(|t| t.contains("driver=winusb"));
    match u.art {
        Some(Art::Tastatur | Art::Maus) => 3,
        _ if steuerweg && KUEHLER.contains(&u.vid) => 5,
        _ if steuerweg && geraete::hersteller(u.vid).is_some() => 4,
        _ if hid => 1,
        _ => 0,
    }
}

/// Alles Gefundene, das sich noch nicht steuern lässt; das Wahrscheinlichste zuerst.
pub fn offene(h: &Hardware, geraete: &[Geraet]) -> Vec<Offen> {
    let teil = |art, name: &str, grafik| Offen { art, name: name.into(), kennung: String::new(), grafik };
    let mut v: Vec<Offen> = geraete.iter().filter(|g| !g.steuerbar() && matches!(g.art, Art::Mainboard | Art::Ram)).map(|g| teil(g.art, &g.name, false)).collect();
    let mut usb: Vec<&Usb> = h.usb.iter().filter(|u| gewicht(u) > 0 && !schon_steuerbar(u, geraete)).collect();
    usb.sort_by_key(|u| -gewicht(u));
    v.extend(usb.into_iter().map(|u| Offen { art: u.art.unwrap_or(if KUEHLER.contains(&u.vid) { Art::Luefter } else { Art::Weitere }), name: u.bezeichnung(), kennung: u.kennung(), grafik: false }));
    // Gesteuert wird nur eine Karte; weitere bleiben in der Liste
    let gesteuert = |name: &str| geraete.iter().any(|x| x.weg == Weg::Grafik && x.name == name);
    v.extend(h.grafik.iter().filter(|g| !gesteuert(g.split(" | ").next().unwrap_or(g))).map(|g| teil(Art::Weitere, g.split(" | ").next().unwrap_or(g), true)));
    v
}

/// Ersetzt ein Wort überall, wo es für sich allein steht.
fn tilgen(text: &str, wort: &str) -> String {
    if wort.chars().count() < 3 {
        return text.into();
    }
    let (klein, w) = (text.to_ascii_lowercase(), wort.to_ascii_lowercase());
    let (mut aus, mut ab) = (String::with_capacity(text.len()), 0);
    for (i, _) in klein.match_indices(&w) {
        let ende = i + w.len();
        let frei = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if i >= ab && frei(klein[..i].chars().next_back()) && frei(klein[ende..].chars().next()) {
            aus += &text[ab..i];
            aus += "***";
            ab = ende;
        }
    }
    aus + &text[ab..]
}

fn art_schluessel(a: Art) -> &'static str {
    match a {
        Art::Mainboard => "motherboard",
        Art::Grafik => "graphics card",
        Art::Luefter => "cooling",
        Art::Ram => "memory",
        Art::Tastatur => "keyboard",
        Art::Maus => "mouse",
        Art::Weitere => "other",
    }
}
fn weg_schluessel(w: Weg) -> &'static str {
    match w {
        Weg::Eigen => "native",
        Weg::Steuerung => "native, untested",
        Weg::LampArray => "lamparray",
        Weg::OpenRgb => "openrgb",
        Weg::Grafik => "native graphics, untested",
        Weg::Eingabe => "native input, untested",
        Weg::Messen => "readings only",
        Weg::Erkannt => "no control",
    }
}

/// Der ganze Bericht. Die Schlüsselwörter sind immer englisch.
pub fn text(h: &Hardware, notiz: &str, geraete: &[Geraet], wahl: &BTreeMap<String, bool>, hinweise: &BTreeMap<&'static str, String>) -> String {
    let mut z: Vec<String> = vec![
        tx("# Das ist alles, was im Bericht steht. Du kannst jede Zeile löschen oder ergänzen; danach speichern.", "# This is everything in the report. You can delete or add any line; save it afterwards.").into(),
        tx("# Seriennummern, Benutzer- und PC-Name, Dateien und Spiele sind nicht enthalten.", "# Serial numbers, user and PC name, files and games are not included.").into(),
        String::new(),
        format!("frostwave hardware report 1, version {}, language {}", env!("CARGO_PKG_VERSION"), if sprache::englisch() { "en" } else { "de" }),
        String::new(),
        "[no control yet]".into(),
    ];
    z.extend(offene(h, geraete).iter().map(|o| format!("{} | {} | {}", if o.grafik { "graphics card" } else { art_schluessel(o.art) }, sauber(&o.name), if o.kennung.is_empty() { "-" } else { &o.kennung })));
    z.extend([String::new(), format!("note: {}", if notiz.trim().is_empty() { "-".into() } else { sauber(notiz) })]);
    let mut abschnitt = |name: &str, zeilen: Vec<String>| {
        z.extend([String::new(), format!("[{name}]")]);
        if zeilen.is_empty() { z.push("-".into()) } else { z.extend(zeilen) }
    };
    abschnitt("system", h.system.iter().map(|(k, w)| format!("{k}: {}", w.trim())).collect());
    abschnitt("memory", h.speicher.clone());
    abschnitt("graphics", h.grafik.clone());
    abschnitt("smbus", h.smbus.clone());
    abschnitt("detected by frostwave", geraete.iter().map(|g| {
        // Die Kennung von OpenRGB kann eine Seriennummer enthalten, und bei Funkgeräten der Name den Besitzer
        let id = if g.weg == Weg::OpenRgb { "openrgb" } else { &g.id };
        let name = h.usb.iter().find(|u| g.id.ends_with(&format!(":{}", u.kennung())) && u.name == "Bluetooth").map_or_else(|| sauber(&g.name), |u| u.bezeichnung());
        format!("{id} | {} | {name} | {} | {}", art_schluessel(g.art), weg_schluessel(g.weg), if g.gewaehlt(wahl) { "on" } else { "off" })
    }).collect());
    abschnitt("notes", hinweise.iter().map(|(wer, t)| format!("{wer}: {}", sauber(t))).collect());
    abschnitt("vendor software running", h.programme.iter().map(|p| p.to_string()).collect());
    abschnitt("usb and bluetooth", h.usb.iter().flat_map(|u| {
        let mut v = vec![format!("{} {}{}", u.kennung(), u.bezeichnung(), u.art.map_or(String::new(), |a| format!(" ({})", art_schluessel(a))))];
        v.extend(u.teile.iter().map(|t| {
            let berichte = if t.berichte.is_empty() { String::new() } else { format!(" ids {}", t.berichte.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(",")) };
            format!("  hid {} page {:04x} usage {:04x} in {} out {} feature {}{berichte}", if t.ort.is_empty() { "-" } else { &t.ort }, t.seite, t.nutzung, t.ein, t.aus, t.merkmal)
        }));
        v.extend(u.treiber.iter().map(|t| format!("  usb {t}")));
        v
    }).collect());
    // Sicherheitsnetz, falls ein Gerät doch einen dieser Namen trägt
    let t = ["USERNAME", "COMPUTERNAME"].iter().filter_map(|n| std::env::var(n).ok()).fold(z.join("\r\n"), |t, wort| tilgen(&t, &wort));
    kuerzen(&t).into()
}

fn kuerzen(t: &str) -> &str {
    let mut n = t.len().min(HOECHSTENS);
    while !t.is_char_boundary(n) {
        n -= 1;
    }
    &t[..n]
}

// ---- Übergeben ----

fn prozent(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Adresse des Formulars, schon ausgefüllt: mit der Notiz des Nutzers, sonst mit den wahrscheinlichsten Geräten.
pub fn adresse(notiz: &str, offen: &[Offen]) -> String {
    let eigene = !notiz.trim().is_empty();
    let geraet = if eigene {
        sauber(notiz)
    } else if offen.is_empty() {
        "Hardware".into()
    } else {
        offen.iter().take(3).map(|o| sauber(&o.name)).collect::<Vec<_>>().join(", ")
    };
    format!("{FORMULAR}?template=device-report.yml&title={}&device={}&result={}&version={}", prozent(&format!("[Device] {geraet}")), prozent(&geraet), prozent(ERGEBNISSE[eigene as usize]), env!("CARGO_PKG_VERSION"))
}

/// Bericht aus der Datei, wie ihn der Nutzer gespeichert hat.
pub fn lesen(datei: &std::path::Path) -> Option<String> {
    let t = String::from_utf8_lossy(&std::fs::read(datei).ok()?).trim_start_matches('\u{FEFF}').replace('`', "'");
    Some(kuerzen(t.trim()).to_string()).filter(|t| !t.is_empty())
}

pub fn in_zwischenablage(h: HWND, text: &str) -> windows::core::Result<()> {
    unsafe {
        let p = weit(text);
        let speicher = GlobalAlloc(GMEM_MOVEABLE, p.len() * 2)?;
        let ziel = GlobalLock(speicher).cast::<u16>();
        if ziel.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(p.as_ptr(), ziel, p.len());
        let _ = GlobalUnlock(speicher);
        OpenClipboard(Some(h))?;
        const UNICODE: u32 = 13;
        let e = EmptyClipboard().and_then(|_| SetClipboardData(UNICODE, Some(HANDLE(speicher.0))));
        let _ = CloseClipboard();
        e.map(|_| ())
    }
}

/// Öffnet die Adresse im Browser des Nutzers. Frostwave läuft mit Administratorrechten, der Browser darf das nicht;
/// deshalb öffnet ihn die Windows-Oberfläche, die mit normalen Rechten läuft.
pub fn im_browser(adresse: &str) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let e = || -> windows::core::Result<()> {
            let fenster: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
            let mut h = 0;
            let schreibtisch = fenster.FindWindowSW(&VARIANT::default(), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
            let browser: IShellBrowser = schreibtisch.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            let ansicht: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
            let shell: IShellDispatch2 = ansicht.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
            const JEDER: u32 = u32::MAX;
            let _ = AllowSetForegroundWindow(JEDER);
            let leer = VARIANT::default();
            shell.ShellExecute(&BSTR::from(HSTRING::from(adresse).to_string()), &leer, &leer, &VARIANT::from("open"), &VARIANT::from(1i32))
        }();
        CoUninitialize();
        e
    }
}

/// Beispiel für Bilder der Oberfläche und Tests.
pub fn muster() -> Hardware {
    let teil = |ort: &str, seite, nutzung, aus| Teil { ort: ort.into(), seite, nutzung, ein: 64, aus, merkmal: 0, berichte: vec![] };
    let usb = |vid, pid, name: &str, art, teile| Usb { vid, pid, firma: geraete::hersteller(vid).unwrap_or("").into(), name: name.into(), art, teile, treiber: vec![] };
    Hardware {
        system: vec![("board", "ASUSTeK COMPUTER INC. | TUF GAMING X670E-PLUS | Rev 1.xx".into())],
        board: "TUF GAMING X670E-PLUS".into(),
        board_firma: "ASUS".into(),
        speicher: vec!["Corsair CMH32GX5M2B6000C30 | 16384 MB | DDR5 | 6000 MT/s".into()],
        grafik: vec!["NVIDIA GeForce RTX 4080 | VEN_10DE&DEV_2704".into()],
        smbus: vec![],
        usb: vec![
            usb(0x0B05, 0x19AF, "AURA LED Controller", None, vec![teil("mi_02", 0xFF72, 0xA1, 65)]),
            usb(0x1532, 0x00B7, "Razer DeathAdder V3 Pro", Some(Art::Maus), vec![teil("mi_00", 1, 2, 0), teil("mi_01", 1, 6, 0)]),
            usb(0x1B1C, 0x0C39, "iCUE LINK System Hub", None, vec![teil("mi_00", 0xFF42, 1, 513)]),
            usb(0x3434, 0x0361, "Q6 Max", Some(Art::Tastatur), vec![teil("mi_00", 1, 6, 0), teil("mi_01", 0xFF60, 0x61, 33)]),
        ],
        programme: vec!["iCUE"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(id: &str, art: Art, weg: Weg) -> Geraet {
        Geraet { id: id.into(), art, name: id.into(), weg }
    }
    fn kennungen(geraete: &[Geraet]) -> Vec<String> {
        offene(&muster(), geraete).into_iter().map(|o| if o.kennung.is_empty() { o.name } else { o.kennung }).collect()
    }

    #[test]
    fn findet_alles_ohne_steuerung() {
        // Mainboard und RAM zuerst, dann Steuerungen vor Tastatur und Maus, zuletzt die Grafikkarte
        let fremd = [g("mainboard", Art::Mainboard, Weg::Erkannt), g("ram", Art::Ram, Weg::Erkannt), g("hid:1532:00b7", Art::Maus, Weg::Erkannt)];
        assert_eq!(kennungen(&fremd), ["mainboard", "ram", "0b05:19af", "1b1c:0c39", "1532:00b7", "3434:0361", "NVIDIA GeForce RTX 4080"]);
    }

    #[test]
    fn steuerbares_fehlt_in_der_liste() {
        let da = [g("mainboard-pumpe", Art::Mainboard, Weg::Eigen), g("ram", Art::Ram, Weg::Eigen), g("hid:3434:0361", Art::Tastatur, Weg::LampArray), g(r"openrgb:Maus:HID: \\?\hid#VID_1532&PID_00B7&mi_00", Art::Maus, Weg::OpenRgb)];
        assert_eq!(kennungen(&da), ["0b05:19af", "1b1c:0c39", "NVIDIA GeForce RTX 4080"]);
        let mut karte = g(geraete::GRAFIK, Art::Grafik, Weg::Grafik);
        karte.name = "NVIDIA GeForce RTX 4080".into();
        assert_eq!(kennungen(&[karte.clone(), g("eingabe:1532:00b7", Art::Maus, Weg::Eingabe)]), ["0b05:19af", "1b1c:0c39", "3434:0361"]);
        // Nur Messwerte: Die Karte bleibt offen
        karte.weg = Weg::Messen;
        assert!(kennungen(&[karte]).contains(&"NVIDIA GeForce RTX 4080".into()));
    }

    #[test]
    fn unwichtiges_bleibt_weg() {
        let mikrofon = Usb { vid: 0x0D8C, pid: 0x0134, teile: vec![Teil { seite: 0x0C, nutzung: 1, aus: 17, ..Default::default() }], ..Default::default() };
        assert_eq!(gewicht(&mikrofon), 0);
    }

    #[test]
    fn nichts_privates_im_pfad() {
        assert_eq!(ort(r"\\?\hid#vid_0b05&pid_18f3&mi_02&col01#8&2b7c1a#{4d1e55b2}"), "mi_02 col01");
        assert_eq!(ort(r"USB\VID_1E71&PID_3012\ABC123SERIAL"), "");
        assert_eq!(vid_pid(r"USB\VID_1E71&PID_3012\ABC123SERIAL"), Some((0x1E71, 0x3012)));
        assert_eq!(vid_pid(r"USB\ROOT_HUB30\5&1"), None);
        assert_eq!(tilgen("Maus von Erika; ERIKA-PC, Erikas", "erika"), "Maus von ***; ***-PC, Erikas");
        assert_eq!(tilgen("ab ab", "ab"), "ab ab");
    }

    #[test]
    fn bericht_ohne_kennungen_von_openrgb() {
        let g = [Geraet { id: "openrgb:X:HID: SERIAL42".into(), art: Art::Maus, name: "Maus `x`\n".into(), weg: Weg::OpenRgb }];
        let t = text(&muster(), "QX120\r\n[system]", &g, &BTreeMap::new(), &BTreeMap::new());
        assert!(!t.contains("SERIAL42") && !t.contains('`'), "{t}");
        assert!(t.contains("note: QX120[system]") && t.contains("cooling | Corsair iCUE LINK System Hub | 1b1c:0c39"), "{t}");
        assert!(kuerzen(&"ü".repeat(HOECHSTENS)).len() <= HOECHSTENS);
    }

    #[test]
    fn formular() {
        let a = adresse("Kraken & Söhne #1", &[]);
        assert!(a.contains("device=Kraken%20%26%20S%C3%B6hne%20%231&") && a.is_ascii(), "{a}");
        let a = adresse("", &offene(&muster(), &[]));
        assert!(a.contains("Corsair%20iCUE%20LINK%20System%20Hub") && a.contains("result=Detected"), "{a}");
        // Die Antwortmöglichkeiten müssen wörtlich im Formular stehen
        let f = include_str!("../.github/ISSUE_TEMPLATE/device-report.yml");
        assert!(ERGEBNISSE.iter().all(|e| f.contains(e)) && ["id: device", "id: result", "id: version", "id: report"].iter().all(|i| f.contains(i)));
    }
}

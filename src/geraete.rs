//! Erkennt Mainboard, Lüftersteuerungen, RAM, Tastaturen und Mäuse aller Hersteller. Dabei wird nur gelesen, was
//! Windows und das BIOS ohnehin wissen; an die Geräte selbst geht nichts.

use crate::{eingabe, grafik::Karte, luefter, openrgb::{OpenRgb, Regler, PORT}, sprache::{tf, tx}, steuerungen, system::*};
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Art {
    Mainboard,
    Grafik,
    Luefter,
    Ram,
    Tastatur,
    Maus,
    Weitere,
}

/// Auf welchem Weg Frostwave das Gerät bedient.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weg {
    /// Eigener Treiber, an echten Geräten erprobt
    Eigen,
    /// Lüftersteuerung nach dem Vorbild der Linux-Treiber
    Steuerung,
    /// Offener Standard für Licht (HID LampArray, in Windows „Dynamische Beleuchtung“)
    LampArray,
    OpenRgb,
    /// Grafikkarte, an der sich etwas stellen lässt: Lüfter, Leistungsgrenze oder Takt
    Grafik,
    /// Maus oder Tastatur: Akku, DPI und Abtastrate
    Eingabe,
    /// Nur Messwerte
    Messen,
    Erkannt,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Geraet {
    pub id: String,
    pub art: Art,
    pub name: String,
    pub weg: Weg,
}

pub const GRAFIK: &str = "grafikkarte";
pub const PUMPE: &str = "mainboard-pumpe";
pub const BOARD: &str = "mainboard";
pub const AURA: &str = "aura";
pub const RAM: &str = "ram";
pub const LIANLI: &str = "lianli-funk";
pub const AZOTH: &str = "azoth";

impl Geraet {
    pub fn steuerbar(&self) -> bool {
        !matches!(self.weg, Weg::Erkannt | Weg::Messen)
    }
    /// Ohne ausdrückliche Wahl: Licht an; eine Kühlung, die sich hier nicht erproben ließ, nur auf Wunsch.
    pub fn vorgabe(&self) -> bool {
        self.weg != Weg::Steuerung && self.steuerbar()
    }
    pub fn gewaehlt(&self, wahl: &BTreeMap<String, bool>) -> bool {
        self.steuerbar() && wahl.get(&self.id).copied().unwrap_or(self.vorgabe())
    }
    pub fn text(&self) -> &'static str {
        match self.weg {
            Weg::Eigen if self.id == PUMPE => tx("Pumpe und Temperatur", "Pump and temperature"),
            Weg::Eigen if self.id == LIANLI => tx("Lüfter und Licht", "Fans and lights"),
            Weg::Eigen => tx("Licht", "Lights"),
            Weg::Steuerung if !steuerungen::kuehlt(&self.id).0 => tx("Pumpe · noch nicht am Gerät erprobt", "Pump · not yet tested on real hardware"),
            Weg::Steuerung => tx("Lüfter · noch nicht am Gerät erprobt", "Fans · not yet tested on real hardware"),
            Weg::LampArray => tx("Licht · offener Standard", "Lights · open standard"),
            Weg::OpenRgb => tx("Licht · über OpenRGB", "Lights · through OpenRGB"),
            Weg::Grafik => tx("Messwerte und Steuerung · noch nicht am Gerät erprobt", "Readings and control · not yet tested on real hardware"),
            Weg::Eingabe if self.art == Art::Tastatur => tx("Akku und Abtastrate · noch nicht am Gerät erprobt", "Battery and polling rate · not yet tested on real hardware"),
            Weg::Eingabe => tx("Akku, DPI, Abtastrate · noch nicht am Gerät erprobt", "Battery, DPI, polling rate · not yet tested on real hardware"),
            Weg::Messen if self.id == GRAFIK => tx("Nur Messwerte", "Readings only"),
            Weg::Messen => tx("Nur Temperatur", "Temperature only"),
            Weg::Erkannt if self.art == Art::Luefter => tx("Erkannt, noch nicht steuerbar", "Detected, no control yet"),
            Weg::Erkannt => tx("Erkannt · evtl. über OpenRGB steuerbar", "Detected · may work through OpenRGB"),
        }
    }
    pub fn symbol(&self) -> char {
        symbol(self.art)
    }
}

pub fn symbol(a: Art) -> char {
    match a {
        Art::Mainboard => '\u{E950}',
        Art::Grafik => '\u{E7F4}',
        Art::Luefter => '\u{E9CA}',
        Art::Ram => '\u{E964}',
        Art::Tastatur => '\u{E765}',
        Art::Maus => '\u{E962}',
        Art::Weitere => '\u{E793}',
    }
}

pub fn art_name(a: Art) -> &'static str {
    match a {
        Art::Mainboard => tx("Mainboard", "Motherboard"),
        Art::Grafik => tx("Grafikkarte", "Graphics card"),
        Art::Luefter => tx("Lüfter", "Fans"),
        Art::Ram => tx("RAM", "Memory"),
        Art::Tastatur => tx("Tastatur", "Keyboard"),
        Art::Maus => tx("Maus", "Mouse"),
        Art::Weitere => tx("Weitere", "Other"),
    }
}

/// Was es auf diesem PC zu bedienen gibt. Danach richtet sich, welche Seiten und Schalter zu sehen sind; gespeicherte
/// Einstellungen bleiben davon unberührt.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Umfang {
    pub luefter: bool,
    pub pumpe: bool,
    pub temperatur: bool,
    pub licht: bool,
    pub luefterlicht: bool,
    pub display: bool,
    pub grafik: bool,
    pub eingabe: bool,
}
impl Umfang {
    pub fn von(geraete: &[Geraet], wahl: &BTreeMap<String, bool>) -> Umfang {
        if geraete.is_empty() {
            // Das Mainboard steht immer in der Liste; ist sie leer, läuft die erste Suche noch
            return Umfang { luefter: true, pumpe: true, temperatur: true, licht: true, luefterlicht: true, display: false, grafik: false, eingabe: false };
        }
        let an = |id: &str| geraete.iter().any(|g| g.id == id && g.gewaehlt(wahl));
        let weg = |w: Weg| geraete.iter().filter(move |g| g.weg == w && g.gewaehlt(wahl));
        let (luefter, pumpe) = weg(Weg::Steuerung).map(|g| steuerungen::kuehlt(&g.id)).fold((an(LIANLI), an(PUMPE)), |a, b| (a.0 || b.0, a.1 || b.1));
        Umfang {
            luefter,
            pumpe,
            temperatur: geraete.iter().any(|g| g.id == PUMPE || g.id == BOARD && g.weg == Weg::Messen),
            licht: [LIANLI, AURA, RAM, AZOTH].into_iter().any(an) || weg(Weg::LampArray).chain(weg(Weg::OpenRgb)).next().is_some(),
            luefterlicht: an(LIANLI),
            display: an(AZOTH),
            grafik: an(GRAFIK) || geraete.iter().any(|g| g.id == GRAFIK && g.weg == Weg::Messen),
            eingabe: weg(Weg::Eingabe).next().is_some(),
        }
    }
    pub fn kuehlung(&self) -> bool {
        self.luefter || self.pumpe
    }
}

/// Hersteller nach USB-Kennung
pub fn hersteller(vid: u16) -> Option<&'static str> {
    Some(match vid {
        0x0B05 => "ASUS",
        0x1B1C => "Corsair",
        0x046D => "Logitech",
        0x1532 => "Razer",
        0x1038 => "SteelSeries",
        0x1462 | 0x0DB0 => "MSI",
        0x1044 => "Gigabyte",
        0x26CE => "ASRock",
        0x1E71 => "NZXT",
        0x0CF2 => "Lian Li",
        0x264A => "Thermaltake",
        0x2516 => "Cooler Master",
        0x0951 => "HyperX",
        0x1E7D | 0x10F5 => "Roccat",
        0x3434 => "Keychron",
        0x31E3 => "Wooting",
        0x3842 => "EVGA",
        0x24F0 => "Das Keyboard",
        0x046A => "Cherry",
        0x045E => "Microsoft",
        0x05AC => "Apple",
        0x413C => "Dell",
        0x03F0 => "HP",
        0x17EF => "Lenovo",
        _ => return None,
    })
}

/// Setzt Hersteller und Modell zusammen, ohne den Hersteller doppelt zu nennen.
pub fn benennen(firma: &str, modell: &str, sonst: &str) -> String {
    let modell = if modell.trim().is_empty() { sonst } else { modell.trim() };
    // „ROG“ steht für ASUS, das muss niemand zusätzlich lesen
    if firma.is_empty() || modell.to_lowercase().contains(&firma.to_lowercase()) || modell.starts_with("ROG ") { modell.into() } else { format!("{firma} {modell}") }
}

/// Alles, was sich ohne fremde Programme finden lässt.
/// `genau` = auch die Grafikkarte nach ihren Grenzen fragen, was bei NVIDIA dauerhaft Speicher kostet.
pub fn suchen(genau: bool) -> Vec<Geraet> {
    let mut v = vec![];
    let g = |id: &str, art, name: String, weg| Geraet { id: id.into(), art, name, weg };
    let bios = |n: &str| registry_text(HKLM, r"HARDWARE\DESCRIPTION\System\BIOS", n).unwrap_or_default();
    let board = bios("BaseBoardProduct");
    let firma = kurz(&bios("BaseBoardManufacturer"));
    let board_name = benennen(&firma, &board, tx("Unbekanntes Mainboard", "Unknown motherboard"));
    let eigenes = board == MAINBOARD;
    v.push(match (eigenes, luefter::temperatur_lesbar(&firma, &board)) {
        (true, _) => g(PUMPE, Art::Mainboard, board_name.clone(), Weg::Eigen),
        (_, true) => g(BOARD, Art::Mainboard, board_name.clone(), Weg::Messen),
        _ => g(BOARD, Art::Mainboard, board_name.clone(), Weg::Erkannt),
    });
    if let Some((name, stellbar)) = grafikkarte(genau) {
        v.push(g(GRAFIK, Art::Grafik, name, if stellbar { Weg::Grafik } else { Weg::Messen }));
    }
    if luefter::angeschlossen() {
        v.push(g(LIANLI, Art::Luefter, tx("Lian Li Funklüfter", "Lian Li wireless fans").into(), Weg::Eigen));
    }
    if let Some((name, anzahl)) = speicher(&firmware_tabelle()) {
        v.push(g(RAM, Art::Ram, if anzahl > 1 { format!("{anzahl} × {name}") } else { name }, if eigenes { Weg::Eigen } else { Weg::Erkannt }));
    }

    // Ein USB-Gerät hat meist mehrere Schnittstellen; zusammen ergeben sie einen Eintrag
    let mut am_kabel = vec![];
    let mut usb: BTreeMap<(u16, u16), Vec<HidAngaben>> = BTreeMap::new();
    for h in hid_liste().iter().filter_map(|p| hid_angaben(p)) {
        usb.entry((h.vid, h.pid)).or_default().push(h);
    }
    for ((vid, pid), mut teile) in usb {
        teile.sort_by(|a, b| a.pfad.cmp(&b.pfad));
        let produkt = teile.iter().map(|t| t.produkt.as_str()).find(|p| !p.trim().is_empty()).unwrap_or("").to_string();
        let firma = hersteller(vid).map(String::from).unwrap_or_else(|| kurz(teile.iter().map(|t| t.hersteller.as_str()).find(|p| !p.trim().is_empty()).unwrap_or("")));
        let id = format!("hid:{vid:04x}:{pid:04x}");
        let lampen = teile.iter().any(|t| (t.seite, t.nutzung) == (0x59, 1));
        let art = art_bestimmen(&produkt, &teile);
        if (vid, pid) == (0x0B05, 0x18F3) {
            v.push(g(AURA, Art::Mainboard, tx("ASUS Aura und RGB-Anschlüsse", "ASUS Aura and RGB headers").into(), Weg::Eigen));
        } else if (vid, pid) == (0x0B05, 0x1ACE) {
            v.push(g(AZOTH, Art::Tastatur, "ASUS ROG Azoth".into(), Weg::Eigen));
        } else if let Some(name) = steuerungen::bekannt(vid, pid) {
            v.push(g(&id, Art::Luefter, name.into(), Weg::Steuerung));
        } else if let Some((name, art, kabel)) = eingabe::bekannt(vid, pid, &teile, art) {
            if lampen {
                v.push(g(&id, art, name.clone(), Weg::LampArray));
            }
            let id = format!("{}{vid:04x}:{pid:04x}", eingabe::VORSATZ);
            if kabel {
                am_kabel.push((id.clone(), name.clone()));
            }
            v.push(g(&id, art, name, Weg::Eingabe));
        } else if lampen {
            v.push(g(&id, art.unwrap_or(Art::Weitere), benennen(&firma, &produkt, tx("RGB-Gerät", "RGB device")), Weg::LampArray));
        } else if let Some(art) = art {
            v.push(g(&id, art, benennen(&firma, &produkt, art_name(art)), Weg::Erkannt));
        } else if matches!(vid, 0x1E71 | 0x0CF2 | 0x264A) {
            v.push(g(&id, Art::Luefter, benennen(&firma, &produkt, tx("Steuerung", "controller")), Weg::Erkannt));
        }
    }
    // Hängt eine Funkmaus zum Laden am Kabel, schweigt ihr Empfänger; es zählt dann nur das Kabel
    v.retain(|g| g.weg != Weg::Eingabe || !am_kabel.iter().any(|(id, name)| *name == g.name && *id != g.id));
    v.sort_by_key(|g| g.art);
    v
}

/// Name der Grafikkarte, und ob sich an ihr etwas stellen lässt. Einmal gefunden, bleibt es dabei.
fn grafikkarte(genau: bool) -> Option<(String, bool)> {
    let mut karte = KARTE.lock().unwrap();
    if karte.is_none() {
        let k = if genau { Karte::neu() } else { Karte::sparsam() }?;
        // Fast jede NVIDIA-Karte lässt sich stellen; stimmt das nicht, zeigt es sich beim ersten vollen Zugriff
        *karte = Some((k.name.clone(), k.sparsam || k.grenzen.stellbar()));
    }
    karte.clone()
}
static KARTE: Mutex<Option<(String, bool)>> = Mutex::new(None);

/// Die Karte wurde jetzt ganz geöffnet. Ergebnis: Stimmt der Eintrag in der Geräteliste nicht mehr?
pub fn karte_geoeffnet(k: &Karte) -> bool {
    let neu = Some((k.name.clone(), k.grenzen.stellbar()));
    let mut alt = KARTE.lock().unwrap();
    let anders = *alt != neu;
    *alt = neu;
    anders
}

/// Ergänzt, was OpenRGB bedienen kann. Geräte, für die Frostwave selbst einen Weg hat, bleiben dabei: Zwei Programme am
/// selben Gerät kämen sich in die Quere.
pub fn vereinen(eigene: &[Geraet], regler: &[Regler]) -> Vec<Geraet> {
    let mut v = eigene.to_vec();
    let gibt = |id: &str| eigene.iter().any(|g| g.id == id && g.steuerbar());
    for r in regler {
        let neu = r.geraet();
        let usb = |g: &Geraet| g.id.strip_prefix("hid:").and_then(|k| k.split_once(':')).is_some_and(|(vid, pid)| r.ist_usb(vid, pid));
        let vergeben = eigene.iter().any(|g| g.weg == Weg::LampArray && usb(g))
            || gibt(AURA) && (neu.art == Art::Mainboard || r.ist_usb("0b05", "18f3"))
            || gibt(AZOTH) && (r.ist_usb("0b05", "1ace") || neu.name.contains("Azoth"))
            || gibt(RAM) && neu.art == Art::Ram;
        if vergeben || v.iter().any(|g| g.id == neu.id) {
            continue;
        }
        // Bisher nur Erkanntes macht dem steuerbaren Eintrag Platz
        v.retain(|g| g.weg != Weg::Erkannt || !(usb(g) || g.art == neu.art && matches!(g.art, Art::Mainboard | Art::Ram)));
        v.push(neu);
    }
    v.sort_by_key(|g| g.art);
    v
}

/// Für das Setup: alles auf einmal, auch über OpenRGB, falls es gerade läuft.
pub fn alle() -> Vec<Geraet> {
    let regler = OpenRgb::neu(PORT).map(|o| o.regler).unwrap_or_default();
    vereinen(&suchen(true), &regler)
}

/// Beispiele für Bilder der Oberfläche.
pub fn muster() -> Vec<Geraet> {
    let g = |id: &str, art, name: &str, weg| Geraet { id: id.into(), art, name: name.into(), weg };
    vec![
        g(PUMPE, Art::Mainboard, "ROG CROSSHAIR VIII DARK HERO", Weg::Eigen),
        g(AURA, Art::Mainboard, tx("ASUS Aura und RGB-Anschlüsse", "ASUS Aura and RGB headers"), Weg::Eigen),
        g(GRAFIK, Art::Grafik, "NVIDIA GeForce RTX 3090", Weg::Grafik),
        g(LIANLI, Art::Luefter, tx("Lian Li Funklüfter", "Lian Li wireless fans"), Weg::Eigen),
        g("hid:1e71:2007", Art::Luefter, "NZXT Kraken X", Weg::Steuerung),
        g(RAM, Art::Ram, "4 × G.Skill F4-3600C14-8GTZNB", Weg::Eigen),
        g(AZOTH, Art::Tastatur, "ASUS ROG Azoth", Weg::Eigen),
        g("openrgb:x", Art::Maus, "Logitech G502 HERO", Weg::OpenRgb),
        g("eingabe:1532:00b7", Art::Maus, "Razer DeathAdder V3 Pro", Weg::Eingabe),
        g("hid:3434:0361", Art::Tastatur, "Keychron Q6", Weg::Erkannt),
    ]
}

/// Mäuse melden oft auch eine Tastatur und umgekehrt. Es zählt der Name, sonst die erste Schnittstelle.
pub fn art_bestimmen(produkt: &str, teile: &[HidAngaben]) -> Option<Art> {
    let p = produkt.to_lowercase();
    let gibt = |n: u16| teile.iter().any(|t| (t.seite, t.nutzung) == (1, n));
    if !gibt(6) && !gibt(2) {
        return None;
    }
    if p.contains("mouse") || p.contains("maus") {
        return Some(Art::Maus);
    }
    if p.contains("keyboard") || p.contains("tastatur") {
        return Some(Art::Tastatur);
    }
    teile.iter().find_map(|t| match (t.seite, t.nutzung) {
        (1, 6) => Some(Art::Tastatur),
        (1, 2) => Some(Art::Maus),
        _ => None,
    })
}

pub fn kurz(firma: &str) -> String {
    let f = firma.trim();
    let l = f.to_lowercase();
    for (teil, name) in [
        ("asus", "ASUS"), ("gigabyte", "Gigabyte"), ("giga-byte", "Gigabyte"), ("micro-star", "MSI"), ("asrock", "ASRock"), ("g skill", "G.Skill"), ("g.skill", "G.Skill"),
        ("corsair", "Corsair"), ("kingston", "Kingston"), ("crucial", "Crucial"), ("micron", "Micron"), ("samsung", "Samsung"), ("hynix", "SK hynix"), ("team", "TeamGroup"),
        ("patriot", "Patriot"), ("adata", "ADATA"), ("biostar", "Biostar"), ("evga", "EVGA"), ("nzxt", "NZXT"), ("lexar", "Lexar"), ("thermaltake", "Thermaltake"),
    ] {
        if l.contains(teil) {
            return name.into();
        }
    }
    if matches!(l.as_str(), "" | "unknown" | "undefined" | "to be filled by o.e.m.") { String::new() } else { f.into() }
}

/// Ein bestücktes Speichermodul. Die Seriennummer steht auch in der Tabelle, wird aber bewusst nicht gelesen.
#[derive(Clone, PartialEq, Debug)]
pub struct Modul {
    pub name: String,
    pub mb: u32,
    /// Nummer der Bauart nach SMBIOS, etwa 26 für DDR4
    pub bauart: u8,
    pub takt: u16,
}

/// Bezeichnung des ersten Moduls und Anzahl.
fn speicher(t: &[u8]) -> Option<(String, usize)> {
    let m = module(t);
    m.first().map(|erstes| (erstes.name.clone(), m.len()))
}

/// Bestückte Speichermodule aus den SMBIOS-Tabellen (Typ 17).
pub fn module(t: &[u8]) -> Vec<Modul> {
    let mut module: Vec<Modul> = vec![];
    let mut i = 0;
    while i + 4 <= t.len() {
        let laenge = t[i + 1] as usize;
        let texte = i + laenge;
        if laenge < 4 || texte + 2 > t.len() {
            break;
        }
        // Die Texte stehen hinter dem festen Teil, jeder mit einer Null am Ende, ganz zum Schluss eine zweite
        let Some(ende) = (texte..t.len() - 1).find(|&k| t[k] == 0 && t[k + 1] == 0) else { break };
        let zahl = |stelle: usize| u16::from_le_bytes([t[i + stelle], t[i + stelle + 1]]);
        if t[i] == 17 && laenge >= 0x1B && zahl(0x0C) != 0 {
            let text = |stelle: usize| match t[i + stelle] {
                0 => String::new(),
                n => t[texte..ende].split(|&b| b == 0).nth(n as usize - 1).map(|s| String::from_utf8_lossy(s).trim().to_string()).unwrap_or_default(),
            };
            let mb = match zahl(0x0C) {
                0x7FFF if laenge >= 0x20 => zahl(0x1C) as u32 | (zahl(0x1E) as u32) << 16,
                n if n & 0x8000 != 0 => (n & 0x7FFF) as u32 / 1024,
                n => n as u32,
            };
            module.push(Modul { name: benennen(&kurz(&text(0x17)), &text(0x1A), tx("Arbeitsspeicher", "memory")), mb, bauart: t[i + 0x12], takt: if laenge >= 0x22 { zahl(0x20) } else { zahl(0x15) } });
        }
        i = ende + 2;
    }
    module
}

/// Zusammenfassung für das Protokoll.
pub fn liste(alle: &[Geraet]) -> String {
    let namen: Vec<String> = alle.iter().map(|g| format!("{} ({})", g.name, g.text())).collect();
    tf!("Erkannt: {}", "Detected: {}", namen.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speichermodule() {
        let modul = |groesse: u16| {
            let mut m = vec![0u8; 0x28];
            (m[0], m[1]) = (17, 0x28);
            m[0x0C..0x0E].copy_from_slice(&groesse.to_le_bytes());
            (m[0x17], m[0x1A]) = (1, 2);
            m.extend(b"G Skill Intl\0F4-3600C14\0\0");
            m
        };
        let t = [modul(8192), modul(0), modul(8192), vec![127, 4, 0, 0, 0, 0]].concat();
        assert_eq!(speicher(&t), Some(("G.Skill F4-3600C14".into(), 2)));
        // Abgeschnittene oder unsinnige Tabellen dürfen nicht abstürzen
        for n in 0..t.len() {
            let _ = speicher(&t[..n]);
        }
        assert_eq!(speicher(&[17, 0, 0, 0, 0, 0]), None);
    }

    #[test]
    fn nur_vorhandenes_zeigen() {
        let g = |id: &str, weg| Geraet { id: id.into(), art: Art::Weitere, name: String::new(), weg };
        let keine = BTreeMap::new();
        let nichts = Umfang { luefter: false, pumpe: false, temperatur: false, licht: false, luefterlicht: false, display: false, grafik: false, eingabe: false };
        // Ein PC, auf dem Frostwave nur erkennt
        assert_eq!(Umfang::von(&[g(BOARD, Weg::Erkannt), g(RAM, Weg::Erkannt), g("hid:1532:00b7", Weg::Erkannt)], &keine), nichts);
        // Der PC des Entwicklers, und derselbe mit abgewählter Tastatur
        let eigene = [g(PUMPE, Weg::Eigen), g(AURA, Weg::Eigen), g(LIANLI, Weg::Eigen), g(RAM, Weg::Eigen), g(AZOTH, Weg::Eigen)];
        let alles = Umfang { luefter: true, pumpe: true, temperatur: true, licht: true, luefterlicht: true, display: true, grafik: false, eingabe: false };
        assert_eq!(Umfang::von(&eigene, &keine), alles);
        assert_eq!(Umfang::von(&eigene, &BTreeMap::from([(AZOTH.into(), false)])), Umfang { display: false, ..alles });
        // Ungetestete Kühlung zählt erst, wenn sie eingeschaltet ist
        let kraken = [g(BOARD, Weg::Messen), g("hid:1e71:2007", Weg::Steuerung), g("openrgb:x", Weg::OpenRgb)];
        assert_eq!(Umfang::von(&kraken, &keine), Umfang { temperatur: true, licht: true, ..nichts });
        assert_eq!(Umfang::von(&kraken, &BTreeMap::from([("hid:1e71:2007".into(), true)])), Umfang { temperatur: true, licht: true, pumpe: true, ..nichts });
        // Die Temperatur der Grafikkarte ist nicht die des Prozessors
        assert_eq!(Umfang::von(&[g(BOARD, Weg::Erkannt), g(GRAFIK, Weg::Messen)], &keine), Umfang { grafik: true, ..nichts });
        let maus = [g(GRAFIK, Weg::Grafik), g("eingabe:1532:00b7", Weg::Eingabe)];
        assert_eq!(Umfang::von(&maus, &keine), Umfang { grafik: true, eingabe: true, ..nichts });
        assert_eq!(Umfang::von(&maus, &BTreeMap::from([(GRAFIK.into(), false), ("eingabe:1532:00b7".into(), false)])), nichts);
        // Vor der ersten Suche soll nichts verschwinden und wieder auftauchen
        assert!(Umfang::von(&[], &keine).kuehlung());
    }

    #[test]
    fn maus_mit_tastatur() {
        let t = |seite, nutzung| HidAngaben { seite, nutzung, ..Default::default() };
        assert_eq!(art_bestimmen("Razer DeathAdder", &[t(1, 2), t(1, 6)]), Some(Art::Maus));
        assert_eq!(art_bestimmen("Gaming Mouse", &[t(1, 6), t(1, 2)]), Some(Art::Maus));
        assert_eq!(art_bestimmen("Headset", &[t(12, 1)]), None);
    }

    #[test]
    fn untestete_kuehlung_nur_auf_wunsch() {
        let mut g = Geraet { id: "hid:1e71:2007".into(), art: Art::Luefter, name: String::new(), weg: Weg::Steuerung };
        assert!(!g.gewaehlt(&BTreeMap::new()) && g.gewaehlt(&BTreeMap::from([(g.id.clone(), true)])));
        g.weg = Weg::Erkannt;
        assert!(!g.gewaehlt(&BTreeMap::from([(g.id.clone(), true)])));
    }
}

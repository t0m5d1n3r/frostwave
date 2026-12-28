//! Deutsch und Englisch. Beide Fassungen stehen im Quelltext direkt nebeneinander, so kann keine vergessen werden.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ENGLISCH: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Sprache {
    /// Deutsch auf einem deutschen Windows, sonst Englisch
    #[default]
    Automatisch,
    Deutsch,
    Englisch,
}

pub fn setzen(s: Sprache) {
    let englisch = match s {
        Sprache::Deutsch => false,
        Sprache::Englisch => true,
        Sprache::Automatisch => (unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() }) & 0x3FF != 7,
    };
    ENGLISCH.store(englisch, Relaxed);
}
pub fn englisch() -> bool {
    ENGLISCH.load(Relaxed)
}

pub fn tx(deutsch: &'static str, english: &'static str) -> &'static str {
    if englisch() { english } else { deutsch }
}

/// Wie format!, mit einer Vorlage je Sprache.
macro_rules! tf {
    ($deutsch:literal, $english:literal $($rest:tt)*) => {
        if $crate::sprache::englisch() { format!($english $($rest)*) } else { format!($deutsch $($rest)*) }
    };
}
pub(crate) use tf;

/// Namen, die auch als Schlüssel dienen (in den Einstellungen oder im Programm) und deshalb deutsch gespeichert bleiben.
pub fn name(deutsch: &str) -> &str {
    if !englisch() {
        return deutsch;
    }
    match deutsch {
        "Übersicht" => "Overview",
        "Kühlung" => "Cooling",
        "Licht" => "Lighting",
        "Spiele" => "Games",
        "Automatik" => "Automatic",
        "Leise" => "Quiet",
        "Leistung" => "Performance",
        "Manuell" => "Manual",
        "Samt & Seide" => "Velvet & Silk",
        "Hologramm" => "Hologram",
        "Reaktor" => "Reactor",
        "Nordlicht" => "Northern Lights",
        "Arktis" => "Arctic",
        "Aus" => "Off",
        "Statisch" => "Static",
        "Farbwelle" => "Colour wave",
        "Regenbogen" => "Rainbow",
        "Regenbogen-Wechsel" => "Rainbow cycle",
        "Atmen" => "Breathing",
        "Regenbogen-Meteor" => "Rainbow meteor",
        "Doppelmeteor" => "Twin meteor",
        "Funkeln" => "Twinkle",
        "Farbzyklus" => "Colour cycle",
        "Farbverlauf" => "Gradient",
        "Wischen" => "Wipe",
        "Gezeiten" => "Tide",
        "Tür" => "Door",
        "Mischen" => "Blend",
        "Welle" => "Wave",
        "Herzschlag" => "Heartbeat",
        "Warnung" => "Warning",
        "Blinken" => "Blinking",
        "Lauflicht weich" => "Soft chase",
        "Lauflicht" => "Chase",
        "Flackern" => "Flicker",
        "Reaktiv" => "Reactive",
        "Wellenringe" => "Ripple",
        "Sternennacht" => "Starry night",
        "Treibsand" => "Quicksand",
        "Strömung" => "Current",
        "Regentropfen" => "Raindrops",
        "Pumpe" => "Pump",
        "Lüfter" => "Fans",
        "Neue Lüfter" => "New fans",
        "Tastatur" => "Keyboard",
        "Grafikkarte" => "Graphics card",
        "Eingabegeräte" => "Input devices",
        "RAM-LEDs" => "Memory LEDs",
        "Mainboard-LEDs" => "Motherboard LEDs",
        "RGB-Geräte" => "RGB devices",
        "Lüftersteuerung" => "Fan controller",
        gleich => gleich,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn alle_effekte_uebersetzt() {
        // Diese Namen sind in beiden Sprachen gleich
        let gleich = ["Runway", "Meteor", "Scanner", "Taichi", "Disco"];
        let quelle = include_str!("sprache.rs");
        let eigene = crate::ram::EFFEKTE.iter().chain(&crate::usblicht::TASTATUR_EFFEKTE).map(|e| e.name);
        for n in crate::effekte::ALLE.iter().map(|e| e.name).chain(eigene) {
            assert!(gleich.contains(&n) || quelle.contains(&format!("\"{n}\" => ")), "{n} fehlt");
        }
    }
}

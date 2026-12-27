//! Spielerkennung: Ein Prozess gilt als Spiel, wenn er ein sichtbares Fenster hat und
//!  - in der Spieleliste von Windows (Game Bar) steht oder
//!  - in einer Steam-Bibliothek bzw. einem eingestellten Spieleordner liegt oder
//!  - ausdrücklich in den Einstellungen genannt ist.

use crate::{konfig::Konfig, system::*};
use std::{collections::{HashMap, HashSet}, fs, path::{absolute, Path}, time::{Duration, Instant}};

#[derive(Default)]
pub struct Spielerkennung {
    windows_liste: HashSet<String>,
    steam: Vec<String>,
    gelesen: Option<Instant>,
    /// Pfade bereits bekannter Prozesse, damit nicht jeder alle paar Sekunden neu geöffnet wird
    pfade: HashMap<u32, Option<String>>,
}

fn kein_spiel_name(exe: &str) -> bool {
    ["launcher", "crash", "setup", "install", "redist", "anticheat", "battleye", "beservice"].iter().any(|t| exe.contains(t))
        || ["wallpaper32", "wallpaper64", "steam", "unins"].iter().any(|t| exe.starts_with(t))
}

/// Beide Angaben in Kleinbuchstaben.
fn liegt_in(pfad: &str, ordner: &str) -> bool {
    let ordner = ordner.trim();
    if ordner.len() <= 3 {
        return false;
    }
    // Löst auch Angaben mit ".." oder "/" auf
    let Ok(ordner) = absolute(Path::new(ordner)) else { return false };
    pfad.starts_with(&(ordner.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string() + "\\"))
}

fn enthaelt(liste: &[String], exe: &str) -> bool {
    liste.iter().any(|x| x.trim().to_lowercase() == exe)
}

impl Spielerkennung {
    /// Name der laufenden Spiel-EXE.
    pub fn laufendes(&mut self, k: &Konfig) -> Option<String> {
        if self.gelesen.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            self.listen_lesen();
        }
        let pids = fensterprozesse();
        self.pfade.retain(|p, _| pids.binary_search(p).is_ok());
        for pid in pids {
            let Some(original) = self.pfade.entry(pid).or_insert_with(|| prozesspfad(pid)) else { continue };
            let name = original.rsplit('\\').next().unwrap_or("").to_string();
            let (pfad, exe) = (original.to_lowercase(), name.to_lowercase());
            if enthaelt(&k.kein_spiel, &exe) {
                continue;
            }
            if enthaelt(&k.zusaetzliche_spiele, &exe) {
                return Some(name);
            }
            if kein_spiel_name(&exe) || pfad.contains(r"\_commonredist\") {
                continue;
            }
            if self.windows_liste.contains(&pfad) || self.steam.iter().chain(&k.spieleordner).any(|o| liegt_in(&pfad, o)) {
                return Some(name);
            }
        }
        None
    }

    fn listen_lesen(&mut self) {
        self.gelesen = Some(Instant::now());
        self.pfade.clear(); // Prozessnummern werden wiederverwendet
        const LISTE: &str = r"System\GameConfigStore\Children";
        self.windows_liste = registry_schluessel(HKCU, LISTE).iter()
            .filter_map(|n| registry_text(HKCU, &format!(r"{LISTE}\{n}"), "MatchedExeFullPath"))
            .map(|p| p.to_lowercase()).collect();

        let Some(steam) = registry_text(HKCU, r"Software\Valve\Steam", "SteamPath") else { return };
        if let Ok(vdf) = fs::read_to_string(Path::new(&steam).join(r"steamapps\libraryfolders.vdf")) {
            self.steam = vdf.lines().filter_map(|z| {
                let mut teile = z.split('"').skip(1).step_by(2);
                (teile.next()? == "path").then(|| teile.next().map(|p| p.replace(r"\\", r"\") + r"\steamapps\common"))?
            }).collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordner() {
        assert!(liegt_in(r"e:\games\x\spiel.exe", r"E:\Games"));
        assert!(liegt_in(r"e:\games\x\spiel.exe", r"E:/Andere/../Games/"));
        assert!(!liegt_in(r"e:\games2\spiel.exe", r"E:\Games"));
        assert!(!liegt_in(r"e:\spiel.exe", r"E:\"));
        assert!(kein_spiel_name("epicgameslauncher.exe") && !kein_spiel_name("marvel-win64-shipping.exe"));
    }
}

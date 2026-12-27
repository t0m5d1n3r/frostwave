//! Lian-Li-Funklüfter ohne L-Connect und die Wasserpumpe am Mainboard.

use crate::sprache::{tf, tx};
use crate::{effekte::Animation, system::*, tinyuz};
use std::{collections::BTreeMap, sync::atomic::{AtomicI32, Ordering::Relaxed}, thread::sleep, time::{Duration, Instant}};

pub const MAX_UPM: i32 = 2150;
pub const MIN_UPM: i32 = 200;
/// Kleinste Leistung der Pumpe in Prozent. Bleibt sie dabei stehen, greift der Pumpenschutz.
pub const MIN_PUMPE: i32 = 5;
const MAX_LICHTDATEN: usize = 12288;

/// Eine Lüftergruppe (Kette aus bis zu 4 Lüftern).
pub struct Gruppe {
    mac: [u8; 6],
    kanal: u8,
    empfaenger: u8,
    pub anzahl: usize,
    pwm: [u8; 4],
    kennung: [u8; 4],
    pub upm: Vec<i32>,
    gesehen: Instant,
    licht_gesendet: Option<Instant>,
    /// So viele Abfragen in Folge kamen genau dieselben Drehzahlen
    gleich: u32,
}

/// Lüftergruppe in Funkreichweite, die nicht mit unserem Controller gekoppelt ist.
struct Andere {
    mac: [u8; 6],
    controller: [u8; 6],
    kanal: u8,
    anzahl: usize,
    pwm: [u8; 4],
    gesehen: Instant,
    /// So oft in Folge so gemeldet; einzelne Einträge können gestört sein
    mal: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Herkunft {
    /// Mit keinem Controller gekoppelt
    Frei,
    /// Mit einem Controller gekoppelt, der gerade nicht zu empfangen ist
    Fremd,
    /// Gehört zu einem anderen Controller, der gerade läuft; davon bleiben wir weg
    Belegt,
}

/// Was die Oberfläche über eine nicht gekoppelte Gruppe wissen muss.
#[derive(Clone, PartialEq, Debug)]
pub struct Freie {
    pub name: String,
    pub anzahl: usize,
    pub herkunft: Herkunft,
}

/// Eine Hälfte des Funkcontrollers; in den Tests nachgebildet.
trait Leitung {
    fn senden(&self, paket: &[u8; 64]) -> Ergebnis<()>;
    fn fragen(&self, anfrage: &[u8; 64], laenge: usize) -> Ergebnis<Vec<u8>>;
}
impl Leitung for WinUsb {
    fn senden(&self, paket: &[u8; 64]) -> Ergebnis<()> {
        WinUsb::senden(self, paket)
    }
    fn fragen(&self, anfrage: &[u8; 64], laenge: usize) -> Ergebnis<Vec<u8>> {
        WinUsb::fragen(self, anfrage, laenge)
    }
}

/// Mehr Gruppen verwaltet ein Controller nicht
const MAX_GRUPPEN: usize = 10;
/// Funkadressen der Gruppen: 1 bis 13
const ADRESSEN: std::ops::Range<u8> = 1..14;
const SICHTBAR: Duration = Duration::from_secs(15);

fn adresse(mac: &[u8]) -> String {
    mac.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":")
}

/// Gültige Einträge der Geräteliste, je 42 Byte: Adresse, Controller, Kanal, Funkadresse, Zeit, Art, Anzahl, …
fn eintraege(a: &[u8], seiten: usize) -> impl Iterator<Item = &[u8]> {
    a[4..].chunks_exact(42).take((a[1] as usize).min(seiten * 10)).filter(|e| e[41] == 28)
}

/// Funkcontroller (Sender 0416:8040, Empfänger 0416:8041). Bedient werden nur gekoppelte Gruppen;
/// Kopplungen ändern sich nur in `koppeln`, also auf ausdrücklichen Wunsch.
pub struct LianLi {
    sender: Box<dyn Leitung>,
    empfaenger: Box<dyn Leitung>,
    gruppen: BTreeMap<String, Gruppe>,
    andere: BTreeMap<String, Andere>,
    /// Andere Controller in Reichweite
    controller: BTreeMap<[u8; 6], Instant>,
    mac: [u8; 6],
    kanal: u8,
    seiten: usize,
    stumm: u32,
}

pub fn pwm_fuer(upm: i32) -> u8 {
    let prozent = ((upm.clamp(MIN_UPM, MAX_UPM) as f64 * 100.0 / MAX_UPM as f64).round_ties_even() as i32).max(10);
    match prozent * 255 / 100 {
        153 | 154 => 152, // diese Werte meidet L-Connect bei CL-Lüftern
        155 => 156,
        p => p as u8,
    }
}

const KLASSE_LIANLI: Guid = Guid(0x1D4B2365, 0x4749, 0x48EA, [0xB3, 0x8A, 0x7C, 0x6F, 0xDD, 0xDD, 0x7E, 0x26]);

/// Steckt der Funkcontroller?
pub fn angeschlossen() -> bool {
    crate::system::angeschlossen(&KLASSE_LIANLI, "vid_0416&pid_8040")
}

impl LianLi {
    pub fn neu() -> Ergebnis<LianLi> {
        Ok(LianLi::mit(
            Box::new(WinUsb::neu(&KLASSE_LIANLI, "vid_0416&pid_8040", tx("Der Lian-Li-Sender", "The Lian Li transmitter"))?),
            Box::new(WinUsb::neu(&KLASSE_LIANLI, "vid_0416&pid_8041", tx("Der Lian-Li-Empfänger", "The Lian Li receiver"))?),
        ))
    }

    fn mit(sender: Box<dyn Leitung>, empfaenger: Box<dyn Leitung>) -> LianLi {
        LianLi { sender, empfaenger, gruppen: BTreeMap::new(), andere: BTreeMap::new(), controller: BTreeMap::new(), mac: [0; 6], kanal: 8, seiten: 1, stumm: 0 }
    }

    /// Gekoppelte Gruppen, nach Adresse sortiert, damit die Reihenfolge stabil bleibt.
    pub fn gruppen(&self) -> impl Iterator<Item = (&String, &Gruppe)> {
        self.gruppen.iter().filter(|(_, g)| g.gesehen.elapsed() < SICHTBAR)
    }

    /// Lüfter in Reichweite, die nicht zu uns gehören.
    pub fn freie(&self) -> Vec<Freie> {
        self.andere.iter()
            .filter(|(n, x)| x.mal >= 3 && x.gesehen.elapsed() < SICHTBAR && !self.gruppen().any(|(g, _)| g == *n))
            .map(|(n, x)| Freie { name: n.clone(), anzahl: x.anzahl, herkunft: self.herkunft(&x.controller) })
            .collect()
    }

    fn herkunft(&self, controller: &[u8; 6]) -> Herkunft {
        match controller {
            [0, 0, 0, 0, 0, 0] => Herkunft::Frei,
            c if self.controller.get(c).is_some_and(|t| t.elapsed() < SICHTBAR) => Herkunft::Belegt,
            _ => Herkunft::Fremd,
        }
    }

    /// Liest Controller und Gruppen neu ein.
    pub fn abfragen(&mut self, takt: &Takt) -> Ergebnis<()> {
        let mut frage = [0u8; 64];
        frage[..2].copy_from_slice(&[17, self.kanal]);
        let a = self.sender.fragen(&frage, 64)?;
        if a[0] != 17 || a[1..7].iter().all(|&b| b == 0) {
            return Err(tx("Der Lian-Li-Sender antwortet nicht", "The Lian Li transmitter is not responding").into());
        }
        takt.abgleichen(u32::from_be_bytes([a[7], a[8], a[9], a[10]]) as f64 * 0.625);
        self.mac.copy_from_slice(&a[1..7]);

        // Ist noch nichts gekoppelt, zeigen auch andere Lüfter, dass der Empfänger arbeitet
        let gefunden = self.einlesen()?.0 || self.gruppen.is_empty() && self.andere.values().any(|x| x.gesehen.elapsed() < SICHTBAR);
        self.stumm = if gefunden { 0 } else { self.stumm + 1 }; // einzelne verpasste Antworten sind normal
        if self.stumm < 5 {
            return Ok(());
        }
        // Bleibt der Empfänger stumm, hilft ein Neustart; L-Connect macht es genauso. Der Befehl geht an den Sender.
        let mut d = [0u8; 64];
        d[0] = 21;
        self.sender.senden(&d)?;
        Err(tx("Die Lüfter antworten nicht, der Funkempfänger wird neu gestartet", "The fans are not responding, restarting the wireless receiver").into())
    }

    /// Fragt die Geräteliste ab. Ergebnis: War eine unserer Gruppen dabei? Dazu die Liste selbst.
    fn einlesen(&mut self) -> Ergebnis<(bool, Vec<u8>, usize)> {
        let (mut frage, seiten) = ([0u8; 64], self.seiten);
        frage[..2].copy_from_slice(&[16, seiten as u8]);
        let mut a = self.empfaenger.fragen(&frage, 434 * seiten)?;
        if a[0] != 16 {
            a.fill(0);
            return Ok((false, a, seiten));
        }
        Ok((self.auswerten(&a), a, seiten))
    }

    /// Übernimmt die Geräteliste. Ergebnis: War eine unserer Gruppen dabei?
    fn auswerten(&mut self, a: &[u8]) -> bool {
        let mut gefunden = false;
        let seiten = self.seiten;
        self.seiten = (a[1] as usize).div_ceil(10).clamp(1, 4);
        for e in eintraege(a, seiten) {
            let name = adresse(&e[..6]);
            if e[18] == 255 {
                // Ein Controller. Der eigene verrät den Kanal, solange keine Gruppe ihn nennt.
                if e[..6] != self.mac {
                    self.controller.insert(e[..6].try_into().unwrap(), Instant::now());
                } else if self.gruppen.is_empty() && (1..=39).contains(&e[12]) {
                    self.kanal = e[12];
                }
                continue;
            }
            let anzahl = (e[19] % 10) as usize;
            if e[6..12] != self.mac {
                // Art 0 sind Lüfter; Kabel und Wasserkühlungen kann Frostwave nicht steuern
                if e[18] == 0 && (1..=4).contains(&anzahl) && e[..6] != [0; 6] {
                    let controller: [u8; 6] = e[6..12].try_into().unwrap();
                    let mal = self.andere.get(&name).filter(|x| x.controller == controller).map_or(1, |x| x.mal.saturating_add(1));
                    self.andere.insert(name, Andere { mac: e[..6].try_into().unwrap(), controller, kanal: e[12], anzahl, pwm: e[36..40].try_into().unwrap(), gesehen: Instant::now(), mal });
                }
                continue;
            }
            self.andere.remove(&name);
            let upm: Vec<i32> = (0..anzahl.min(4)).map(|i| ((e[28 + 2 * i] & 0x0F) as i32) << 8 | e[29 + 2 * i] as i32).collect();
            let alt = self.gruppen.get(&name);
            let licht_gesendet = alt.and_then(|g| g.licht_gesendet);
            let gleich = alt.filter(|g| g.upm == upm).map_or(0, |g| g.gleich.saturating_add(1));
            self.kanal = e[12];
            self.gruppen.insert(name, Gruppe {
                mac: e[..6].try_into().unwrap(),
                kanal: e[12],
                empfaenger: e[13],
                anzahl,
                kennung: e[20..24].try_into().unwrap(),
                upm,
                pwm: e[36..40].try_into().unwrap(),
                gesehen: Instant::now(),
                licht_gesendet,
                gleich,
            });
            gefunden = true;
        }
        gefunden
    }

    /// Koppelt eine Gruppe mit unserem Controller oder löst sie davon. Dauert einige Sekunden. Der Ablauf
    /// entspricht dem von L-Connect und lian-li-linux: Das Paket für die Drehzahl nennt der Gruppe zugleich
    /// ihren Controller, ihre Funkadresse und den Kanal. Gesendet wird, bis sie den neuen Stand selbst meldet.
    pub fn koppeln(&mut self, name: &str, verbinden: bool) -> Ergebnis<()> {
        let kanal = self.kanal;
        let (mac, alter_kanal, pwm) = if verbinden {
            let x = self.andere.get(name).filter(|x| x.gesehen.elapsed() < SICHTBAR).ok_or(tx("Die Lüfter sind nicht mehr in Reichweite", "The fans are no longer in range"))?;
            if self.herkunft(&x.controller) == Herkunft::Belegt {
                return Err(tx("Die Lüfter gehören zu einem anderen Controller, der gerade läuft", "The fans belong to another controller that is currently running").into());
            }
            (x.mac, x.kanal, x.pwm)
        } else {
            let g = self.gruppen.get(name).ok_or(tx("Die Lüfter sind nicht gekoppelt", "The fans are not paired"))?;
            (g.mac, g.kanal, g.pwm)
        };
        let (controller, funkadresse, platz) = if verbinden {
            // Auch Gruppen zählen, die gerade schweigen: Ihre Adresse darf niemand sonst bekommen
            if self.gruppen.len() >= MAX_GRUPPEN {
                return Err(tx("Mehr als 10 Gruppen kann der Controller nicht verwalten", "The controller cannot manage more than 10 groups").into());
            }
            let frei = ADRESSEN.into_iter().find(|n| !self.gruppen.values().any(|g| g.empfaenger == *n)).ok_or(tx("Am Controller ist keine Funkadresse mehr frei", "The controller has no free radio address left"))?;
            (self.mac, frei, self.gruppen().count() as u8 + 1)
        } else {
            ([0; 6], 0, 0)
        };
        let mut d = self.paket(16, &mac);
        d[8..14].copy_from_slice(&controller);
        d[14..17].copy_from_slice(&[funkadresse, kanal, platz]);
        d[17..21].copy_from_slice(&pwm);
        // Die Gruppe hört noch auf ihrem bisherigen Kanal; 255 = an alle, gemeint ist die Adresse im Paket
        let senden_auf = if alter_kanal == 0 { kanal } else { alter_kanal };

        let bis = Instant::now() + Duration::from_secs(5);
        loop {
            for _ in 0..6 {
                self.funken(senden_auf, 255, &d)?;
                sleep(Duration::from_millis(30));
            }
            sleep(Duration::from_millis(150));
            let (_, liste, seiten) = self.einlesen()?;
            self.kanal = kanal;
            let fertig = eintraege(&liste, seiten).any(|e| e[..6] == mac && e[18] != 255 && e[6..12] == controller && e[13] == funkadresse && (!verbinden || e[12] == kanal));
            if fertig {
                break;
            }
            if Instant::now() >= bis {
                return Err(tx("Die Lüfter haben nicht geantwortet. Prüfe ihre Stromversorgung und versuch es noch einmal.", "The fans did not respond. Check their power supply and try again.").into());
            }
        }
        if !verbinden {
            self.gruppen.remove(name);
        }
        for _ in 0..3 {
            self.speichern()?;
            sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    /// Sendet die Drehzahl, falls die Gruppe noch einen anderen Wert meldet. Ergebnis: Gilt sie schon?
    /// Bei gestörtem Funk wiederholt der Empfänger nur den letzten Stand der Gruppe; dann vorsichtshalber weiter senden.
    pub fn drehzahl(&self, name: &str, upm: i32) -> Ergebnis<bool> {
        let pwm = pwm_fuer(upm);
        let Some(g) = self.gruppen.get(name) else { return Ok(false) };
        if g.pwm.iter().all(|p| p.abs_diff(pwm) <= 1) && (g.gleich < 4 || g.gleich % 2 == 1) {
            return Ok(true);
        }
        let mut d = self.paket(16, &g.mac);
        d[14] = g.empfaenger;
        d[15] = g.kanal;
        d[16] = self.gruppen().position(|(n, _)| n == name).unwrap_or(0) as u8 + 1;
        d[17..21].fill(pwm);
        self.funken(g.kanal, g.empfaenger, &d)?;
        Ok(false)
    }

    /// Überträgt die Animation, falls die Gruppe sie noch nicht geladen hat. Ergebnis: Ist sie geladen?
    pub fn licht(&mut self, name: &str, a: &Animation, kennung: [u8; 4]) -> Ergebnis<bool> {
        let Some(g) = self.gruppen.get_mut(name) else { return Ok(false) };
        if g.kennung == kennung {
            return Ok(true);
        }
        if g.licht_gesendet.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            return Ok(false); // Rückmeldung abwarten
        }
        g.licht_gesendet = Some(Instant::now());
        let (mac, kanal, empfaenger) = (g.mac, g.kanal, g.empfaenger);

        let daten = tinyuz::packen(&a.rgb);
        if daten.len() > MAX_LICHTDATEN {
            return Err(tx("Die Animation ist zu groß für den Lüfterspeicher", "The animation is too large for the fan memory").into());
        }
        let mut kopf = self.paket(32, &mac);
        kopf[14..18].copy_from_slice(&kennung);
        kopf[19] = daten.len().div_ceil(220) as u8 + 1;
        let mut erstes = kopf;
        erstes[22..24].copy_from_slice(&(daten.len() as u16).to_be_bytes());
        erstes[25..27].copy_from_slice(&(a.bilder as u16).to_be_bytes());
        erstes[27] = a.leds as u8;
        erstes[32..34].copy_from_slice(&(a.ms as u16).to_be_bytes());
        erstes[34] = (a.ms * 100.0 % 100.0) as u8;
        self.funken(kanal, empfaenger, &erstes)?;
        for _ in 0..3 {
            sleep(Duration::from_millis(20));
            self.funken(kanal, empfaenger, &erstes)?;
        }
        for (i, teil) in daten.chunks(220).enumerate() {
            let mut d = kopf;
            d[18] = i as u8 + 1;
            d[20..20 + teil.len()].copy_from_slice(teil);
            self.funken(kanal, empfaenger, &d)?;
        }
        Ok(false)
    }

    /// Hält die Animationen der Gruppen im Gleichtakt.
    pub fn uhr(&self) -> Ergebnis<()> {
        let mut d = self.paket(20, &[0; 6]);
        let t = ortszeit();
        d[46..48].copy_from_slice(&t[0].to_be_bytes());
        for i in 1..6 {
            d[47 + i] = t[i] as u8;
        }
        self.funken(self.kanal, 255, &d)
    }

    /// Die Lüfter merken sich Drehzahl und Beleuchtung über das Ausschalten hinweg.
    pub fn speichern(&self) -> Ergebnis<()> {
        let mut d = self.paket(21, &[255; 6]);
        d[14] = 255;
        self.funken(self.kanal, 255, &d)
    }

    fn paket(&self, befehl: u8, mac: &[u8; 6]) -> [u8; 240] {
        let mut d = [0u8; 240];
        d[0] = 18;
        d[1] = befehl;
        d[2..8].copy_from_slice(mac);
        d[8..14].copy_from_slice(&self.mac);
        d
    }

    fn funken(&self, kanal: u8, empfaenger: u8, daten: &[u8; 240]) -> Ergebnis<()> {
        for (i, teil) in daten.chunks(60).enumerate() {
            let mut p = [0u8; 64];
            p[..4].copy_from_slice(&[16, i as u8, kanal, empfaenger]);
            p[4..].copy_from_slice(teil);
            self.sender.senden(&p)?;
        }
        Ok(())
    }
}

/// Pumpe am Anschluss W_PUMP+ (Nuvoton NCT6798D, Kanal 6).
pub struct Pumpe(Bios);

/// Nur für den Gerätetest: Grad, die auf die gemessene Temperatur aufgeschlagen werden
pub static ZUSCHLAG: AtomicI32 = AtomicI32::new(0);

const BANK: u8 = 0x0A;

/// Auf diesen Mainboards lässt sich der Lüfterchip über das ASUS-BIOS lesen (Liste aus dem Linux-Treiber nct6775).
pub fn temperatur_lesbar(firma: &str, board: &str) -> bool {
    firma == "ASUS" && include_str!("asus-boards.txt").lines().any(|b| b == board)
}

/// Prozessortemperatur auf Mainboards, deren Lüfter Frostwave nicht steuert. Hier wird nur gelesen.
pub struct Fuehler {
    bios: Bios,
    amd: bool,
}
impl Fuehler {
    pub fn neu() -> Ergebnis<Fuehler> {
        let bios = Bios::oeffnen()?;
        if bios.chip_lesen(0, 0x58)? != 0xC1 {
            return Err(tx("Unerwarteter Lüfterchip", "Unexpected fan chip").into());
        }
        let hersteller = registry_text(HKLM, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "VendorIdentifier");
        Ok(Fuehler { bios, amd: hersteller.as_deref() == Some("AuthenticAMD") })
    }
    pub fn cpu(&self) -> Ergebnis<i32> {
        if self.amd {
            return cpu_lesen(&self.bios);
        }
        // Intel: Gesucht ist ein Lüfterkanal, dessen Quelle der Prozessor selbst ist („PECI Agent 0“, Nummer 16)
        for (i, bank) in [1u8, 2, 3, 8, 9, 10].into_iter().enumerate() {
            if self.bios.chip_lesen(bank, 0x00)? & 0x1F == 16 {
                return Ok(self.bios.chip_lesen(0, 0x73 + 2 * i as u8)? as i32);
            }
        }
        Ok(self.bios.chip_lesen(1, 0x50)? as i32)
    }
}

fn cpu_lesen(b: &Bios) -> Ergebnis<i32> {
    let tsi = b.chip_lesen(4, 0x09)? as i32;
    if (15..=115).contains(&tsi) { Ok(tsi + ZUSCHLAG.load(Relaxed)) } else { Ok(b.chip_lesen(1, 0x50)? as i32) }
}

impl Pumpe {
    pub fn neu() -> Ergebnis<Pumpe> {
        let p = Pumpe(Bios::neu()?);
        if p.0.chip_lesen(0, 0x58)? == 0xC1 { Ok(p) } else { Err(tx("Unerwarteter Lüfterchip", "Unexpected fan chip").into()) }
    }

    pub fn upm(&self) -> Ergebnis<i32> {
        Ok((self.0.chip_lesen(4, 0xCA)? as i32) << 8 | self.0.chip_lesen(4, 0xCB)? as i32)
    }

    /// Temperatur, die der Prozessor selbst meldet (Tctl über TSI); ersatzweise die der Lüftersteuerung.
    pub fn cpu(&self) -> Ergebnis<i32> {
        cpu_lesen(&self.0)
    }

    /// Temperatur, nach der der Chip den CPU-Lüfter regelt; je nach BIOS der träge Fühler am Sockel.
    pub fn cpu_steuerung(&self) -> Ergebnis<i32> {
        Ok(self.0.chip_lesen(1, 0x50)? as i32)
    }

    /// Feste Leistung bis 100 °C, darüber volle Leistung als Notfallschutz im Chip selbst. Ergebnis: Wurde etwas geändert?
    pub fn setzen(&self, prozent: i32) -> Ergebnis<bool> {
        let l = (prozent.clamp(MIN_PUMPE, 100) as f64 * 2.55).round_ties_even() as u8;
        let leistungen = [l, l, l, 255];
        let mut stimmt = true;
        for i in 0..4 {
            stimmt &= self.0.chip_lesen(BANK, 0x27 + i)? == leistungen[i as usize];
        }
        if stimmt {
            return Ok(false);
        }
        for i in (0..4).rev() {
            self.schreiben(0x21 + i, [50, 80, 100, 100][i as usize])?;
            self.schreiben(0x27 + i, leistungen[i as usize])?;
        }
        let modus = self.0.chip_lesen(BANK, 0x02)?;
        if modus >> 4 != 4 {
            self.schreiben(0x02, modus & 0x0F | 0x40)?; // 4 = temperaturgeführte Kurve
        }
        Ok(true)
    }

    fn schreiben(&self, register: u8, wert: u8) -> Ergebnis<()> {
        if self.0.chip_lesen(BANK, register)? == wert {
            return Ok(());
        }
        self.0.chip_schreiben(BANK, register, wert)?;
        if self.0.chip_lesen(BANK, register)? == wert { Ok(()) } else { Err(tf!("Der Lüfterchip hat Register A{register:02X} nicht übernommen", "The fan chip did not accept register A{register:02X}")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    const WIR: [u8; 6] = [9; 6];
    const NACHBAR: [u8; 6] = [7; 6];

    /// Lüfter und Controller in Funkreichweite: Adresse, Controller, Kanal, Funkadresse, Art, Anzahl
    #[derive(Clone)]
    struct Geraet([u8; 6], [u8; 6], u8, u8, u8, u8);
    #[derive(Default)]
    struct Luft {
        geraete: Vec<Geraet>,
        teile: Vec<u8>,
        /// Vollständige Funkpakete mit Kanal und Empfänger
        gesendet: Vec<(u8, u8, Vec<u8>)>,
        taub: bool,
        neustarts: usize,
    }
    struct Nachbau(Rc<RefCell<Luft>>);
    impl Leitung for Nachbau {
        fn senden(&self, p: &[u8; 64]) -> Ergebnis<()> {
            let mut l = self.0.borrow_mut();
            if p[0] == 21 {
                l.neustarts += 1;
            }
            if p[0] != 16 {
                return Ok(());
            }
            if p[1] == 0 {
                l.teile.clear();
            }
            l.teile.extend(&p[4..]);
            if p[1] == 3 {
                let d = std::mem::take(&mut l.teile);
                let taub = l.taub;
                // Ein Lüfter hört nur auf seinem eigenen Kanal und nur auf seine Adresse
                if let Some(g) = l.geraete.iter_mut().find(|g| !taub && d[1] == 16 && g.4 != 255 && g.0 == d[2..8] && (g.2 == p[2] || g.2 == 0)) {
                    (g.1, g.2, g.3) = (d[8..14].try_into().unwrap(), d[15], d[14]);
                }
                l.gesendet.push((p[2], p[3], d));
            }
            Ok(())
        }
        fn fragen(&self, frage: &[u8; 64], laenge: usize) -> Ergebnis<Vec<u8>> {
            let mut a = vec![0u8; laenge];
            if frage[0] == 17 {
                a[0] = 17;
                a[1..7].copy_from_slice(&WIR);
                return Ok(a);
            }
            let l = self.0.borrow();
            (a[0], a[1]) = (16, l.geraete.len() as u8);
            for (g, e) in l.geraete.iter().zip(a[4..].chunks_exact_mut(42)) {
                e[..6].copy_from_slice(&g.0);
                e[6..12].copy_from_slice(&g.1);
                (e[12], e[13], e[18], e[19], e[41]) = (g.2, g.3, g.4, g.5, 28);
                e[36..40].fill(100);
            }
            Ok(a)
        }
    }

    fn aufbau(geraete: Vec<Geraet>, runden: usize) -> (LianLi, Rc<RefCell<Luft>>) {
        let luft = Rc::new(RefCell::new(Luft { geraete, ..Default::default() }));
        let mut l = LianLi::mit(Box::new(Nachbau(luft.clone())), Box::new(Nachbau(luft.clone())));
        for _ in 0..runden {
            l.abfragen(&Takt::neu()).unwrap();
        }
        (l, luft)
    }
    const NEU: Geraet = Geraet([1; 6], [0; 6], 20, 0, 0, 3);
    const UNSER: Geraet = Geraet([2; 6], WIR, 12, 1, 0, 3);
    const SELBST: Geraet = Geraet(WIR, WIR, 12, 0, 255, 0);

    #[test]
    fn koppeln_und_loesen() {
        let (mut l, luft) = aufbau(vec![SELBST, UNSER, NEU], 3);
        let name = adresse(&[1; 6]);
        assert_eq!(l.freie(), [Freie { name: name.clone(), anzahl: 3, herkunft: Herkunft::Frei }]);
        assert_eq!(l.gruppen().count(), 1);

        l.koppeln(&name, true).unwrap();
        let (kanal, an, d) = luft.borrow().gesendet[0].clone();
        assert_eq!((kanal, an, d.len()), (20, 255, 240)); // auf dem alten Kanal der Lüfter
        assert_eq!(d[..21], [18, 16, 1, 1, 1, 1, 1, 1, 9, 9, 9, 9, 9, 9, 2, 12, 2, 100, 100, 100, 100]);
        assert!(d[21..].iter().all(|b| *b == 0));
        assert!(l.freie().is_empty() && l.gruppen().count() == 2);
        assert_eq!(luft.borrow().gesendet.iter().filter(|x| x.2[1] == 21).count(), 3); // dauerhaft gespeichert

        luft.borrow_mut().gesendet.clear();
        l.koppeln(&name, false).unwrap();
        assert_eq!(luft.borrow().gesendet[0].2[8..17], [0, 0, 0, 0, 0, 0, 0, 12, 0]);
        // Die andere Gruppe bleibt, wie sie war
        assert_eq!(l.gruppen().map(|g| g.0.clone()).collect::<Vec<_>>(), [adresse(&[2; 6])]);
        assert!(luft.borrow().geraete[1].1 == WIR && luft.borrow().geraete[1].3 == 1);
    }

    #[test]
    fn erste_kopplung_ohne_vorhandene_gruppen() {
        let (mut l, luft) = aufbau(vec![SELBST, NEU], 8);
        assert_eq!((l.kanal, luft.borrow().neustarts), (12, 0)); // kein Neustart des Empfängers, nur weil nichts gekoppelt ist
        l.koppeln(&adresse(&[1; 6]), true).unwrap();
        assert_eq!((luft.borrow().geraete[1].2, luft.borrow().geraete[1].3), (12, 1));
    }

    #[test]
    fn fremde_controller_sind_geschuetzt() {
        let fremd = Geraet([1; 6], NACHBAR, 16, 1, 0, 4);
        let (mut l, luft) = aufbau(vec![SELBST, UNSER, fremd.clone(), Geraet(NACHBAR, NACHBAR, 16, 0, 255, 0)], 3);
        assert_eq!(l.freie()[0].herkunft, Herkunft::Belegt);
        assert!(l.koppeln(&adresse(&[1; 6]), true).is_err() && luft.borrow().gesendet.is_empty());
        // Ist der andere Controller nicht zu empfangen, geht es auf Wunsch
        let (mut l, _) = aufbau(vec![SELBST, UNSER, fremd], 3);
        assert_eq!(l.freie()[0].herkunft, Herkunft::Fremd);
        l.koppeln(&adresse(&[1; 6]), true).unwrap();
        assert_eq!(l.gruppen().count(), 2);
    }

    #[test]
    fn gestoerte_eintraege_und_andere_geraete() {
        // Einmal falsch gemeldet zählt nicht, und Kabel oder Wasserkühlungen werden nicht angeboten
        let (mut l, luft) = aufbau(vec![SELBST, UNSER, Geraet([3; 6], [0; 6], 12, 0, 65, 3), Geraet([4; 6], [0; 6], 12, 0, 2, 1)], 4);
        assert!(l.freie().is_empty());
        luft.borrow_mut().geraete[1].1 = [0; 6];
        l.abfragen(&Takt::neu()).unwrap();
        assert!(l.freie().is_empty() && l.gruppen().count() == 1);
    }

    #[test]
    fn keine_antwort_ist_ein_fehler() {
        let (mut l, luft) = aufbau(vec![SELBST, UNSER, NEU], 3);
        luft.borrow_mut().taub = true;
        assert!(l.koppeln(&adresse(&[1; 6]), true).is_err());
        assert!(l.gruppen().count() == 1 && l.freie().len() == 1);
        assert!(luft.borrow().gesendet.iter().all(|x| x.2[1] != 21)); // nichts gespeichert
    }
}

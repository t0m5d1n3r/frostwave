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

/// Funkcontroller (Sender 0416:8040, Empfänger 0416:8041). Bedient werden nur bereits gekoppelte Gruppen,
/// Kopplungen werden nie verändert.
pub struct LianLi {
    sender: WinUsb,
    empfaenger: WinUsb,
    gruppen: BTreeMap<String, Gruppe>,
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
        Ok(LianLi {
            sender: WinUsb::neu(&KLASSE_LIANLI, "vid_0416&pid_8040", tx("Der Lian-Li-Sender", "The Lian Li transmitter"))?,
            empfaenger: WinUsb::neu(&KLASSE_LIANLI, "vid_0416&pid_8041", tx("Der Lian-Li-Empfänger", "The Lian Li receiver"))?,
            gruppen: BTreeMap::new(),
            mac: [0; 6],
            kanal: 8,
            seiten: 1,
            stumm: 0,
        })
    }

    /// Gekoppelte Gruppen, nach Adresse sortiert, damit die Reihenfolge stabil bleibt.
    pub fn gruppen(&self) -> impl Iterator<Item = (&String, &Gruppe)> {
        self.gruppen.iter().filter(|(_, g)| g.gesehen.elapsed() < Duration::from_secs(15))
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

        frage[..2].copy_from_slice(&[16, self.seiten as u8]);
        let a = self.empfaenger.fragen(&frage, 434 * self.seiten)?;
        let gefunden = a[0] == 16 && self.auswerten(&a);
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

    /// Übernimmt die Geräteliste. Ergebnis: War eine unserer Gruppen dabei?
    fn auswerten(&mut self, a: &[u8]) -> bool {
        let mut gefunden = false;
        let anzahl = (a[1] as usize).min(self.seiten * 10);
        self.seiten = (a[1] as usize).div_ceil(10).clamp(1, 4);
        for e in a[4..].chunks_exact(42).take(anzahl) {
            // 28 = gültiger Eintrag, 255 = Controller selbst; nur an uns gekoppelte Geräte beachten
            if e[41] != 28 || e[18] == 255 || e[6..12] != self.mac {
                continue;
            }
            let name = e[..6].iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":");
            let anzahl = (e[19] % 10) as usize;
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

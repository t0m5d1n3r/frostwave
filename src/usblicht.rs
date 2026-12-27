//! Beleuchtung an USB: Aura-Controller des Mainboards und Tastatur ROG Azoth.

use crate::sprache::{tf, tx};
use crate::{anzeige, effekte::*, konfig::{Konfig, Licht}, system::*};
use std::{collections::HashMap, thread::sleep, time::{Duration, Instant}};

/// Aura-Controller (0B05:18F3): die LEDs auf dem Board, zwei 12-V-RGB- und zwei 5-V-ARGB-Anschlüsse.
pub struct Aura {
    usb: Hid,
    board_leds: usize,
    rgb: usize,
    argb: usize,
    /// Kanal und Animationen, deren Bilder er hintereinander zeigt
    kanaele: Vec<(u8, Vec<Animation>)>,
    gesendet: HashMap<u8, (Vec<usize>, Instant)>,
}

impl Aura {
    pub fn neu() -> Ergebnis<Aura> {
        let mut a = Aura { usb: Hid::neu("vid_0b05&pid_18f3", tx("Der Aura-Controller", "The Aura controller"))?, board_leds: 0, rgb: 0, argb: 0, kanaele: vec![], gesendet: HashMap::new() };
        // Aufbau der Konfiguration: Byte 2 = ARGB-Anschlüsse, 27 = feste LEDs samt 12-V-Anschlüssen, 29 = 12-V-Anschlüsse
        let k = a.fragen(0xB0, 0x30)?;
        a.argb = (k[4 + 2] as usize).min(2);
        a.rgb = (k[4 + 29] as usize).min(2);
        a.board_leds = (k[4 + 27] as usize).checked_sub(a.rgb).filter(|&n| n <= 14).ok_or(tx("Unerwartete LED-Anzahl vom Aura-Controller", "Unexpected LED count from the Aura controller"))?;
        a.senden(&[0xEC, 0x52, 0x53, 0x00, 0x01])?;
        sleep(Duration::from_millis(50));
        Ok(a)
    }

    pub fn aufbau(&self) -> String {
        tf!("{} LEDs, {} RGB- und {} ARGB-Anschlüsse", "{} LEDs, {} RGB and {} ARGB headers", self.board_leds, self.rgb, self.argb)
    }

    /// Bereitet die Bilder für diese Einstellung vor und übernimmt die Steuerung.
    pub fn einrichten(&mut self, k: &Konfig) -> Ergebnis<()> {
        // Alle festen LEDs teilen sich ein Paket
        let mut fest = vec![];
        if self.board_leds > 0 {
            fest.push(streifen(&k.mainboard, self.board_leds, k.synchron));
        }
        fest.extend(k.rgb.iter().take(self.rgb).map(|l| streifen(l, 1, k.synchron)));
        self.kanaele = vec![(4, fest)];
        self.kanaele.extend(k.argb.iter().take(self.argb).enumerate().map(|(i, l)| (i as u8, vec![streifen(l, l.leds as usize, k.synchron)])));
        self.gesendet.clear();
        const DIREKT: u8 = 0xFF;
        (0..=self.argb as u8).try_for_each(|i| self.senden(&[0xEC, 0x35, i, 0, 0, DIREKT]))
    }

    /// Schickt die gerade fälligen Bilder. Ergebnis: Millisekunden bis zum nächsten Bildwechsel.
    pub fn abspielen(&mut self, takt: &Takt, versatz: f64) -> Ergebnis<f64> {
        let mut warten: f64 = 500.0;
        for (kanal, animationen) in &self.kanaele {
            let mut nummern = vec![];
            for a in animationen {
                let (n, bis) = takt.bild(a.bilder, a.ms, versatz);
                nummern.push(n);
                if a.bilder > 1 {
                    warten = warten.min(bis);
                }
            }
            // Unveränderte Bilder nur alle 2 Sekunden wiederholen
            if self.gesendet.get(kanal).is_some_and(|(n, t)| *n == nummern && t.elapsed() < Duration::from_secs(2)) {
                continue;
            }
            let rgb: Vec<u8> = animationen.iter().zip(&nummern).flat_map(|(a, &n)| a.bild(n)).copied().collect();
            self.bild_senden(*kanal, &rgb)?;
            self.gesendet.insert(*kanal, (nummern, Instant::now()));
        }
        Ok(warten.max(10.0))
    }

    fn bild_senden(&self, kanal: u8, rgb: &[u8]) -> Ergebnis<()> {
        let teile = rgb.chunks(60).count();
        for (i, teil) in rgb.chunks(60).enumerate() {
            let mut p = [0u8; 65];
            let anzeigen = if i + 1 == teile { 0x80 } else { 0 };
            p[..5].copy_from_slice(&[0xEC, 0x40, kanal | anzeigen, i as u8 * 20, (teil.len() / 3) as u8]);
            p[5..5 + teil.len()].copy_from_slice(teil);
            self.usb.schreiben(&p)?;
        }
        Ok(())
    }

    /// Ersatz, solange das Programm nicht läuft: den ähnlichsten Effekt, den der Controller allein beherrscht.
    /// Board und 12-V-Anschlüsse teilen sich dabei den Effekt, die Farben bleiben getrennt.
    pub fn eigenbetrieb(&mut self, k: &Konfig, dauerhaft: bool) -> Ergebnis<()> {
        let mut fest = vec![&k.mainboard; self.board_leds];
        fest.extend(k.rgb.iter().take(self.rgb));
        self.kanal_setzen(0, &fest, 0)?;
        for i in 0..self.argb {
            self.kanal_setzen(i as u8 + 1, &[&k.argb[i]], fest.len() + i)?;
        }
        if dauerhaft { self.senden(&[0xEC, 0x3F, 0x55]) } else { Ok(()) }
    }

    fn kanal_setzen(&self, kanal: u8, lichter: &[&Licht], erste: usize) -> Ergebnis<()> {
        let Some(l) = lichter.first() else { return Ok(()) };
        let modus = match l.effekt.as_str() {
            "Aus" => 0,
            "Statisch" => 1,
            "Atmen" | "Herzschlag" => 2,
            "Warnung" => 3,
            "Regenbogen-Wechsel" => 4,
            "Regenbogen" | "Regenbogen-Meteor" | "Farbverlauf" | "Farbzyklus" => 5,
            "Meteor" | "Doppelmeteor" | "Welle" => 7,
            _ => 9,
        };
        self.senden(&[0xEC, 0x35, kanal, 0, 0, modus])?;
        let maske = (((1u32 << lichter.len()) - 1) << erste) as u16;
        let mut p = [0u8; 65];
        p[..4].copy_from_slice(&[0xEC, 0x36, (maske >> 8) as u8, maske as u8]);
        for (i, l) in lichter.iter().enumerate().filter(|(_, l)| l.effekt != "Aus") {
            let c = dimmen(Farbe::aus_hex(&l.farben[0]), l.helligkeit as f64 / 100.0);
            p[5 + (erste + i) * 3..][..3].copy_from_slice(&[c.r, c.g, c.b]);
        }
        self.senden(&p)
    }

    fn senden(&self, daten: &[u8]) -> Ergebnis<()> {
        let mut p = [0u8; 65];
        p[..daten.len()].copy_from_slice(daten);
        self.usb.schreiben(&p)?;
        sleep(Duration::from_millis(10));
        Ok(())
    }

    fn fragen(&self, befehl: u8, antwort: u8) -> Ergebnis<[u8; 65]> {
        self.senden(&[0xEC, befehl])?;
        for _ in 0..20 {
            let mut r = [0u8; 65];
            if self.usb.lesen(&mut r, 500)?.is_none() {
                break;
            }
            if r[1] == antwort {
                return Ok(r);
            }
        }
        Err(tx("Der Aura-Controller antwortet nicht", "The Aura controller is not responding").into())
    }
}

/// ROG Azoth am ROG Omni Receiver (0B05:1ACE).
pub struct Tastatur {
    usb: Hid,
    bild: Vec<u8>,
    verloren: u32,
    /// Was das Display gerade zeigt: an, Helligkeit, letzter Befehl und wann er kam
    display: (Option<bool>, i32, Vec<u8>, Instant),
    display_fehler: u32,
}

pub static TASTATUR_EFFEKTE: [GeraeteEffekt; 12] = [
    ge("Aus", 0, 0, false),
    ge("Statisch", 0, 1, false),
    ge("Atmen", 1, 2, false),
    ge("Farbwelle", 4, 3, true),
    ge("Regenbogen-Wechsel", 2, 0, false),
    ge("Regenbogen", 4, 0, true),
    ge("Reaktiv", 3, 2, false),
    ge("Wellenringe", 5, 0, false),
    ge("Sternennacht", 6, 3, false),
    ge("Treibsand", 7, 0, false),
    ge("Strömung", 8, 3, false),
    ge("Regentropfen", 9, 3, false),
];

pub const SPALTEN: usize = 16;

/// LED-Nummer = Spalte * 8 + Reihe (Angaben aus OpenRGB, ISO-Tastatur)
#[rustfmt::skip]
const TASTEN: [u8; 82] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x20,
    0x21, 0x22, 0x23, 0x24, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x40, 0x41, 0x42, 0x43,
    0x44, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x60, 0x61, 0x62, 0x64,
    0x65, 0x69, 0x6A, 0x6B, 0x6D, 0x74, 0x75, 0x79, 0x7A, 0x7B, 0x7C, 0x7D,
];

impl Tastatur {
    pub fn neu() -> Ergebnis<Tastatur> {
        Ok(Tastatur { usb: Hid::neu("vid_0b05&pid_1ace&mi_02&col02", tx("Der ROG Omni Receiver", "The ROG Omni Receiver"))?, bild: vec![], verloren: 0, display: (None, -1, vec![], Instant::now()), display_fehler: 0 })
    }

    /// Dauerhaft: in der Tastatur speichern, damit es auch nach dem Ausschalten und ohne PC gilt.
    pub fn setzen(&mut self, licht: &Licht, dauerhaft: bool) -> Ergebnis<()> {
        self.bild.clear();
        pakete(licht).iter().try_for_each(|p| self.senden(p, 500))?;
        if dauerhaft { self.senden(&[0x02, 0x50, 0x55], 500) } else { Ok(()) }
    }

    /// Zeigt ein einzelnes Bild aus einer Farbe je Tastenspalte; übertragen werden nur geänderte Tasten.
    pub fn bild(&mut self, rgb: &[u8]) -> Ergebnis<()> {
        let ergebnis = bild_pakete(rgb, &self.bild).iter().try_for_each(|p| self.senden(p, 60)); // üblich sind 3 ms je Paket
        if ergebnis.is_ok() {
            self.bild = rgb.to_vec();
            self.verloren = 0;
            return Ok(());
        }
        // Einzelne Funkpakete können verloren gehen oder gestört ankommen; das nächste Bild kommt dann vollständig
        self.bild.clear();
        self.verloren += 1;
        if self.verloren < 20 { Ok(()) } else { ergebnis }
    }

    /// Bringt das Display auf den gewünschten Stand; gesendet wird nur, was sich geändert hat.
    pub fn anzeigen(&mut self, an: bool, helligkeit: i32, paket: Option<Vec<u8>>) -> Ergebnis<()> {
        let ergebnis = self.anzeigen_versuchen(an, helligkeit, paket);
        if ergebnis.is_ok() {
            self.display_fehler = 0;
            return Ok(());
        }
        // Wie beim Licht: Einzelne verlorene Funkpakete sind normal
        self.display.0 = None;
        self.display_fehler += 1;
        if self.display_fehler < 20 { Ok(()) } else { ergebnis }
    }

    fn anzeigen_versuchen(&mut self, an: bool, helligkeit: i32, paket: Option<Vec<u8>>) -> Ergebnis<()> {
        const GEDULD: u32 = 60;
        if self.display.0 != Some(an) {
            self.senden(&[0x02, 0x69, 0x00, 0x00, 0x00, an as u8], GEDULD)?;
            self.display = (Some(an), -1, vec![], Instant::now());
        }
        if !an {
            return Ok(());
        }
        if self.display.1 != helligkeit {
            self.senden(&[0x02, 0x68, 0x00, 0x00, 0x00, helligkeit as u8], GEDULD)?;
            self.display.1 = helligkeit;
        }
        let Some(p) = paket else { return Ok(()) };
        // Laufende Werte ab und zu wiederholen, falls die Tastatur inzwischen etwas anderes zeigt; eine Animation
        // finge dabei von vorn an
        let wieder = p[1] != 0x61 && self.display.3.elapsed() > Duration::from_secs(10);
        if self.display.2 != p || wieder {
            match self.senden(&p, GEDULD) {
                // Der Bildspeicher ist leer; nicht ständig wieder fragen
                Err(e) if p == anzeige::EIGENES_BILD && e == abgelehnt() => {}
                e => e?,
            }
            (self.display.2, self.display.3) = (p, Instant::now());
        }
        Ok(())
    }

    /// Überträgt eine Animation in den Bildspeicher. Jedes Paket muss mit seiner Nummer bestätigt werden.
    /// `weiter` bekommt den Fortschritt und kann abbrechen.
    pub fn film_senden(&mut self, daten: &[u8], mut weiter: impl FnMut(f32) -> bool) -> Ergebnis<()> {
        self.display.2.clear();
        let pakete = anzeige::film_pakete(daten);
        let ergebnis = pakete.iter().enumerate().try_for_each(|(i, p)| {
            if !weiter(i as f32 / pakete.len() as f32) {
                return Err(tx("abgebrochen", "cancelled").into());
            }
            self.paket_bestaetigt(p)
        });
        if ergebnis.is_err() {
            // Zurück zu einer eingebauten Animation, damit das Display nicht schwarz bleibt
            sleep(Duration::from_millis(300));
            let _ = self.senden(&anzeige::animation(1), 500);
            let _ = self.senden(&anzeige::animation(0), 500);
            return ergebnis;
        }
        (self.display.2, self.display.3) = (anzeige::EIGENES_BILD.to_vec(), Instant::now());
        // Die Tastatur bestätigt, bevor sie fertig ist
        sleep(Duration::from_millis(1200));
        Ok(())
    }

    fn paket_bestaetigt(&self, daten: &[u8]) -> Ergebnis<()> {
        let mut p = [0u8; 64];
        p[..daten.len()].copy_from_slice(daten);
        let gleich = if daten[2] == 2 { 5 } else { 3 };
        for versuch in 0..5 {
            self.usb.schreiben(&p)?;
            let zeit = Instant::now();
            while zeit.elapsed() < Duration::from_millis(400) {
                let mut r = [0u8; 64];
                if self.usb.lesen(&mut r, 200)?.is_none() {
                    continue;
                }
                if r[1..gleich] == p[1..gleich] {
                    return Ok(());
                }
                if r[1] == 0xFF && r[2] == 0xAA {
                    // Beim Wiederholen heißt das: Das Paket war schon angekommen, nur die Bestätigung ging verloren.
                    // Fehlt doch eins, lehnt die Tastatur gleich das nächste ab.
                    return if versuch > 0 && daten[2] == 2 { Ok(()) } else { Err(abgelehnt()) };
                }
            }
        }
        Err(tx("Die Azoth antwortet nicht (ausgeschaltet oder im Ruhezustand)", "The Azoth is not responding (switched off or asleep)").into())
    }

    /// Ladestand in Prozent.
    pub fn akku(&self) -> Option<i32> {
        let r = self.fragen(&[0x02, 0x12, 0x01], 60).ok()?;
        (1..=100).contains(&r[6]).then_some(r[6] as i32)
    }

    fn senden(&self, daten: &[u8], geduld_ms: u32) -> Ergebnis<()> {
        self.fragen(daten, geduld_ms).map(|_| ())
    }

    fn fragen(&self, daten: &[u8], geduld_ms: u32) -> Ergebnis<[u8; 64]> {
        let mut p = [0u8; 64];
        p[..daten.len()].copy_from_slice(daten);
        self.usb.schreiben(&p)?;
        let zeit = Instant::now();
        while zeit.elapsed() < Duration::from_secs(1) {
            let mut r = [0u8; 64];
            if self.usb.lesen(&mut r, geduld_ms)?.is_none() {
                break;
            }
            if r[1] == daten[1] {
                return Ok(r);
            }
            if r[1] == 0xFF && r[2] == 0xAA {
                return Err(abgelehnt());
            }
        }
        Err(tx("Die Azoth antwortet nicht (ausgeschaltet oder im Ruhezustand)", "The Azoth is not responding (switched off or asleep)").into())
    }
}

fn abgelehnt() -> String {
    tx("Die Azoth lehnt den Befehl ab", "The Azoth rejected the command").into()
}

pub fn bild_pakete(neu: &[u8], vorher: &[u8]) -> Vec<Vec<u8>> {
    let spalte = |t: u8| t as usize / 8 * 3..t as usize / 8 * 3 + 3;
    let geaendert: Vec<u8> = TASTEN.iter().copied().filter(|&t| vorher.len() != neu.len() || neu[spalte(t)] != vorher[spalte(t)]).collect();
    // Je Taste vier Byte, 14 passen in ein Funkpaket
    geaendert.chunks(14).map(|teil| {
        let mut p = vec![0x02, 0xC0, 0x81, teil.len() as u8, 0x00];
        for &t in teil {
            p.push(t);
            p.extend(&neu[spalte(t)]);
        }
        p
    }).collect()
}

/// Die Befehlspakete ohne Auffüllung auf 64 Byte.
pub fn pakete(licht: &Licht) -> Vec<Vec<u8>> {
    const SPEKTRUM: [Farbe; 7] = [rgb(255, 0, 0), rgb(255, 255, 0), rgb(0, 255, 0), rgb(0, 255, 255), rgb(0, 0, 255), rgb(255, 0, 255), rgb(255, 0, 0)];
    let e = aehnlich(&licht.effekt, &TASTATUR_EFFEKTE);
    let tempo = if matches!(e.name, "Aus" | "Statisch") { 0 } else { [160, 80, 30, 14, 4][licht.tempo.clamp(1, 5) as usize - 1] };
    let hell = if e.name == "Aus" { 0 } else { (licht.helligkeit.clamp(0, 100) + 12) / 25 * 25 } as u8;
    // Report 2, Befehl 51 2C, Effekt, verbleibende Pakete, Tempo, Helligkeit in 25er-Schritten, Farbmodus, Richtung, Kennzeichen
    let kopf = |rest: u8, farbmodus: u8, richtung: u8| vec![0x02, 0x51, 0x2C, e.id, rest, tempo, hell, farbmodus, richtung, 0x02];
    let weiter = |rest: u8| vec![0x02, 0x51, 0x2C, e.id, rest];
    let farbe = |c: Farbe| [c.r, c.g, c.b];
    let farben: Vec<Farbe> = licht.farben.iter().map(|f| Farbe::aus_hex(f)).collect();
    // Der eigene Regenbogen der Tastatur kann auch andere Farben: so läuft die Farbwelle dort ohne das Programm weiter
    let verlauf = if matches!(licht.effekt.as_str(), "Farbwelle" | "Farbverlauf") { wellenfarben(&farben[..3]) } else { SPEKTRUM };

    match e.id {
        4 | 5 => {
            let mut p = [kopf(2, 0, if e.id == 4 && !licht.rueckwaerts { 4 } else { 0 }), weiter(1), weiter(0)];
            p[0].push(7);
            for (i, c) in verlauf.into_iter().enumerate() {
                let ziel = &mut p[[0, 0, 1, 1, 1, 1, 2][i]];
                ziel.push(((i + 1) * 100 / 7) as u8);
                ziel.extend(farbe(c));
            }
            p.to_vec()
        }
        7 => {
            let mut p = [kopf(1, 0, 2), weiter(0)];
            (0..6).for_each(|i| p[i / 3].extend(farbe(SPEKTRUM[i])));
            p.to_vec()
        }
        _ => {
            let mut p = kopf(0, if matches!(e.id, 1 | 3 | 6 | 8 | 9) { 0x10 } else { 0 }, 0);
            p.extend(farben.iter().take(e.farben).flat_map(|&c| farbe(c)));
            vec![p]
        }
    }
}

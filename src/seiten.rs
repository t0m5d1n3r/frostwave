//! Inhalt des Fensters: Navigation, Kopf und die fünf Seiten.

use crate::{
    bild,
    effekte::{self, Animation, Farbe, LEDS_JE_LUEFTER},
    geraete::{self, Weg},
    kern::{Kern, Messung, Status},
    konfig::*,
    luefter::{MAX_UPM, MIN_PUMPE, MIN_UPM},
    ram, skins::{self, Ton, NAV, SKINS},
    sprache::{self, tf, tx, Sprache},
    steuerungen,
    ui::*,
    usblicht, zeichen,
};
use std::sync::{Arc, OnceLock};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

/// Aktionen, die erst nach dem Zeichnen ausgeführt werden, weil sie Dialoge öffnen.
#[derive(Clone, Copy, PartialEq)]
pub enum Auftrag {
    Ordner,
    Spiel,
    KeinSpiel,
    Spielwerte,
    Protokoll,
    Bild,
}

const SEITEN: [(&str, char); 5] = [("Übersicht", '\u{E80F}'), ("Kühlung", '\u{E9CA}'), ("Licht", '\u{E793}'), ("Spiele", '\u{E7FC}'), ("System", '\u{E713}')];
pub const PROFILE: [(Profil, &str); 4] = [(Profil::Automatik, "Automatik"), (Profil::Leise, "Leise"), (Profil::Leistung, "Leistung"), (Profil::Manuell, "Manuell")];

pub struct Ansicht {
    pub kern: Arc<Kern>,
    pub k: Konfig,
    pub geaendert: bool,
    pub status: Status,
    pub verlauf: Vec<Messung>,
    pub seite: usize,
    pub auftrag: Option<Auftrag>,
    ziel: usize,
    farbe: usize,
    /// Farbton des Farbwählers; aus Grau und Schwarz ließe er sich nicht zurückrechnen
    farbton: Option<f64>,
    /// Laufende Vorschau: Fläche, Animation, Lüfter oder Streifen
    pub vorschau: Option<(R, Animation, bool)>,
    vorschau_fuer: Option<(Licht, usize)>,
    hintergrund: Option<(ID2D1Bitmap, usize, u32, u32)>,
    /// Programmzeichen in den Farben des Skins
    logo: Option<(ID2D1Bitmap, usize)>,
    kacheln: Vec<ID2D1Bitmap>,
    /// Vorschaubilder der Skins; sie werden neben der Bedienung berechnet
    kachelbilder: Arc<OnceLock<Vec<Vec<u32>>>>,
    kacheln_laufen: bool,
    inhalt_hoehe: f32,
    warnung_bild: bool,
    pixel: (u32, u32),
}

/// Welche Einstellung ein Ziel der Lichtseite betrifft.
#[derive(Clone, Copy, PartialEq)]
enum Wo {
    Gemeinsam,
    AlleLuefter,
    Gruppe(usize),
    Mainboard,
    Rgb(usize),
    Argb(usize),
    Ram,
    Tastatur,
    Weitere,
}

struct Ziel {
    wo: Wo,
    name: String,
    eigene: Option<&'static [effekte::GeraeteEffekt]>,
    luefter: bool,
    leds: usize,
}

impl Ansicht {
    pub fn neu(kern: Arc<Kern>) -> Ansicht {
        let k = kern.stand().k.clone();
        skins::eigenen_bauen(&k);
        Ansicht {
            k, status: kern.status(), verlauf: kern.verlauf(), kern, geaendert: false, seite: 0, auftrag: None, ziel: 0,
            farbe: 0, farbton: None, vorschau: None, vorschau_fuer: None, hintergrund: None, logo: None, kacheln: vec![], kachelbilder: Default::default(), kacheln_laufen: false, inhalt_hoehe: 0.0, warnung_bild: false, pixel: (0, 0),
        }
    }

    /// Liest ein eigenes Bild ein, leitet die Farben daraus ab und wählt den Skin.
    pub fn bild_uebernehmen(&mut self, quelle: &std::path::Path, ziel: &std::path::Path) -> Result<(), String> {
        let b = bild::importieren(quelle, ziel)?;
        self.k.bild_groesse = (b.breite, b.hoehe);
        self.k.bild_farben = [b.aktiv.hex(), b.akzent.hex()];
        self.k.bild_hell = b.hell;
        self.k.skin = skins::EIGENER;
        self.geaendert = true;
        skins::eigenen_bauen(&self.k);
        self.vergessen();
        Ok(())
    }

    /// Gibt alles frei, was an die Zeichenfläche gebunden ist.
    pub fn vergessen(&mut self) {
        (self.hintergrund, self.kacheln, self.vorschau) = (None, vec![], None);
        (self.kachelbilder, self.kacheln_laufen) = (Default::default(), false);
        (self.vorschau_fuer, self.logo) = (None, None);
    }

    pub fn seite_waehlen(&mut self, ui: &mut Ui, n: usize) {
        (self.seite, ui.scroll) = (n, 0.0);
        ui.feld_verlassen();
        self.vorschau_fuer = None;
        self.vorschau = None;
    }

    /// Zeichnet das ganze Fenster. `pixel` = Größe in Bildpunkten, `dehnen` = beim Ziehen am Fensterrand den alten
    /// Hintergrund strecken, statt ihn neu zu berechnen.
    pub fn zeichnen(&mut self, ui: &mut Ui, pixel: (u32, u32), massstab: f32, dehnen: bool) {
        let (w, h) = (pixel.0 as f32 / massstab, pixel.1 as f32 / massstab);
        ui.skin = skins::skin(self.k.skin);
        self.pixel = pixel;
        let passt = self.hintergrund.as_ref().is_some_and(|b| b.1 == self.k.skin && (dehnen || (b.2, b.3) == pixel));
        if !passt {
            let eigenes = (self.k.skin == skins::EIGENER).then(|| bild::hintergrund(&self.kern.bilddatei(), self.k.bild_einpassung, pixel, (NAV * massstab) as u32)).flatten();
            self.warnung_bild = self.k.skin == skins::EIGENER && eigenes.is_none();
            let p = eigenes.unwrap_or_else(|| skins::hintergrund(ui.skin, pixel.0 as usize, pixel.1 as usize, massstab));
            let glas = (self.k.skin != skins::EIGENER).then(|| skins::milchglas(&p, pixel.0 as usize, pixel.1 as usize, massstab, ui.skin.karte));
            ui.z.milch_setzen(glas.as_deref(), pixel, massstab);
            ui.z.schatten_setzen(ui.skin.radius, ui.skin.hell);
            if self.logo.as_ref().is_none_or(|l| l.1 != self.k.skin) {
                let (n, f) = ((30.0 * massstab) as usize, |t: Ton| [t.0, t.1, t.2].iter().fold(0, |w, v| w << 8 | (v * 255.0) as u32));
                let punkte = zeichen::punkte(n, [f(ui.skin.akzent), f(ui.skin.akzent), f(ui.skin.aktiv)], false);
                self.logo = ui.z.bild_durchsichtig(&punkte, n).map(|b| (b, self.k.skin));
            }
            self.hintergrund = ui.z.bild_erzeugen(&p, pixel.0 as usize, pixel.1 as usize).map(|b| (b, self.k.skin, pixel.0, pixel.1));
        }
        ui.beginnen();
        if let Some((b, ..)) = &self.hintergrund {
            ui.z.bild(b, r(0.0, 0.0, w, h));
        }
        ui.grenze = r(0.0, 0.0, w, h);
        self.navigation(ui);
        self.kopf(ui, w);

        // Der Inhalt lässt sich rollen, wenn er nicht ins Fenster passt
        let flaeche = r(NAV, 76.0, w - NAV, h - 76.0);
        ui.scroll = ui.scroll.clamp(0.0, (self.inhalt_hoehe - flaeche.h).max(0.0));
        ui.grenze = flaeche;
        ui.z.ausschnitt(Some(flaeche));
        let a = r(NAV + 24.0, 82.0 - ui.scroll, w - NAV - 48.0, h);
        let unten = match self.seite {
            0 => self.uebersicht(ui, a, h),
            1 => self.kuehlung(ui, a),
            2 => self.licht(ui, a),
            3 => self.spiele(ui, a),
            _ => self.system(ui, a),
        };
        self.inhalt_hoehe = unten - a.y + 26.0;
        if self.inhalt_hoehe > flaeche.h + 1.0 {
            let l = flaeche.h * flaeche.h / self.inhalt_hoehe;
            let y = flaeche.y + (flaeche.h - l) * ui.scroll / (self.inhalt_hoehe - flaeche.h);
            ui.z.flaeche(r(w - 8.0, y, 4.0, l), 2.0, ui.skin.text.mit(0.4));
        }
        ui.z.ausschnitt(None);
        ui.beenden();
    }

    fn navigation(&mut self, ui: &mut Ui) {
        let s = ui.skin;
        // Hinter den Einträgen etwas beruhigen, damit sie auf jedem Material lesbar bleiben
        if s.hell {
            ui.z.verlauf(r(0.0, 0.0, NAV, 345.0), 0.0, &[Ton(1.0, 1.0, 1.0, 0.45), Ton(1.0, 1.0, 1.0, 0.0)], true);
        } else {
            let dicht = if self.k.skin == skins::EIGENER { 0.62 } else { 0.34 };
            // Leder, Domina und Latex haben am Rand der Spalte eine Naht, eine Leiste oder einen Reißverschluss
            let breit = if (2..=4).contains(&self.k.skin) { NAV - 10.0 } else { NAV };
            ui.z.verlauf(r(0.0, 0.0, breit, 345.0), 0.0, &[Ton(0.0, 0.0, 0.0, dicht), Ton(0.0, 0.0, 0.0, dicht), Ton(0.0, 0.0, 0.0, 0.0)], true);
        }
        if let Some((b, _)) = &self.logo {
            ui.z.bild(b, r(20.0, 23.0, 30.0, 30.0));
        }
        ui.titel("Frostwave", r(60.0, 20.0, NAV - 64.0, 36.0), 21.0, s.text);
        ui.z.verlauf(r(22.0, 58.0, 60.0, 3.0), 1.5, &[s.akzent, s.aktiv], false);
        for (i, (name, symbol)) in SEITEN.iter().enumerate() {
            let a = r(12.0, 80.0 + i as f32 * 46.0, NAV - 24.0, 40.0);
            let gewaehlt = i == self.seite;
            if ui.knopf_nav(id("nav", i), a, gewaehlt) {
                self.seite_waehlen(ui, i);
            }
            let f = if gewaehlt { s.auf_aktiv } else { s.text };
            ui.symbol(*symbol, r(a.x + 8.0, a.y, 32.0, a.h), 17.0, f);
            ui.farbig(sprache::name(name), r(a.x + 48.0, a.y, a.b - 50.0, a.h), 14.5, Lage::Links, f);
        }
    }

    fn kopf(&mut self, ui: &mut Ui, w: f32) {
        let s = ui.skin;
        const B: f32 = 100.0;
        let a = r(w - 24.0 - 4.0 * B + 6.0, 24.0, 4.0 * B, 36.0);
        if self.k.skin == skins::EIGENER {
            let schleier = if s.hell { Ton(1.0, 1.0, 1.0, 0.62) } else { Ton(0.0, 0.0, 0.0, 0.58) };
            ui.z.flaeche(r(NAV + 24.0, 16.0, w - NAV - 48.0, 52.0), s.radius, schleier);
        }
        let links = if self.k.skin == skins::EIGENER { 40.0 } else { 25.0 };
        ui.titel(sprache::name(SEITEN[self.seite].0), r(NAV + links, 20.0, a.x - NAV - 50.0, 44.0), 26.0, s.text);
        let jetzt = PROFILE.iter().position(|p| p.0 == self.k.profil).unwrap_or(0);
        if let Some(n) = ui.auswahl("profil", r(a.x, a.y, a.b, a.h), &PROFILE.map(|p| sprache::name(p.1)), jetzt) {
            self.k.profil = PROFILE[n].0;
            self.geaendert = true;
        }
    }

    // ---- Übersicht ----

    fn uebersicht(&mut self, ui: &mut Ui, a: R, h: f32) -> f32 {
        let s = self.status.clone();
        let mut y = a.y;
        let b = (a.b - 3.0 * 16.0) / 4.0;
        let alle: Vec<i32> = s.gruppen.iter().flat_map(|g| g.2.iter().copied()).collect();
        let strich = || "–".to_string();
        let upm = if alle.is_empty() { strich() } else { (alle.iter().sum::<i32>() / alle.len() as i32).to_string() };
        let modus = match (&s.spiel, self.k.profil) {
            _ if s.schutz => (tx("Schutz aktiv", "Protection on").into(), tx("Pumpe steht", "Pump stopped").to_string()),
            _ if s.drossel == 1.0 => (tx("Drosselschutz", "Throttle guard").into(), if s.drossel_rest > 0.0 { tf!("volle Kühlung, noch {:.0} min", "full cooling, {:.0} min left", (s.drossel_rest / 60.0).ceil()) } else { tx("volle Kühlung bis abgekühlt", "full cooling until cool").into() }),
            _ if s.drossel > 0.0 => (tx("Drosselschutz", "Throttle guard").into(), tx("dreht langsam zurück", "slowing down gradually").into()),
            (Some(n), Profil::Automatik) => (n.trim_end_matches(".exe").to_string(), tx("Spiel läuft", "Game running").into()),
            (None, Profil::Automatik) => (tx("Kein Spiel", "No game").into(), tx("Automatik wartet", "Automatic is waiting").into()),
            (_, p) => (PROFILE.iter().find(|x| x.0 == p).map_or("", |x| sprache::name(x.1)).into(), tx("festes Profil", "fixed profile").into()),
        };
        let karten = [
            (tx("Prozessor", "Processor"), s.cpu.map_or(strich(), |t| t.to_string()), "°C", if s.cpu.is_none() { tx("hier nicht messbar", "not measurable here").into() } else if self.k.drosselschutz { tf!("Drosselschutz ab {} °C", "Throttle guard at {} °C", self.k.drosselschutz_temperatur) } else { tx("Drosselschutz aus", "Throttle guard off").into() }),
            (tx("Lüfter", "Fans"), upm, tx("U/min", "rpm"), if alle.is_empty() { tx("nichts gewählt", "none selected").into() } else { tf!("Soll {} · {} Lüfter", "Target {} · {} fans", s.luefter_soll, alle.len()) }),
            (tx("Wasserpumpe", "Water pump"), s.pumpe_upm.map_or(strich(), |u| u.to_string()), tx("U/min", "rpm"), if s.pumpe_upm.is_some() { tf!("Leistung {} %", "Power {} %", s.pumpe_soll) } else { tx("nicht gesteuert", "not controlled").into() }),
            (tx("Betrieb", "Mode"), modus.0, "", modus.1),
        ];
        for (i, (name, wert, einheit, klein)) in karten.iter().enumerate() {
            let c = r(a.x + i as f32 * (b + 16.0), y, b, 122.0);
            ui.karte(c);
            let innen = r(c.x + 18.0, c.y, c.b - 32.0, c.h);
            ui.leise(name, r(innen.x, c.y + 14.0, innen.b, 20.0), 13.0, Lage::Links);
            if einheit.is_empty() {
                ui.titel(wert, r(innen.x, c.y + 38.0, innen.b, 44.0), 21.0, ui.skin.akzent);
            } else {
                ui.ziffern(wert, r(innen.x, c.y + 36.0, innen.b, 50.0), 40.0);
                ui.leise(einheit, r(innen.x, c.y + 52.0, innen.b, 24.0), 13.0, Lage::Rechts);
            }
            ui.leise(klein, r(innen.x, c.y + 90.0, innen.b, 20.0), 12.5, Lage::Links);
        }
        y += 138.0;
        for (wer, text) in &s.hinweise {
            ui.karte(r(a.x, y, a.b, 44.0));
            ui.symbol('\u{E7BA}', r(a.x + 14.0, y, 30.0, 44.0), 16.0, ui.skin.akzent);
            ui.text(&format!("{}: {text}", sprache::name(wer)), r(a.x + 50.0, y, a.b - 66.0, 44.0), 13.5, Lage::Links);
            y += 56.0;
        }

        let hoehe = (h + ui.scroll - y - 26.0 - 82.0 - 16.0).clamp(190.0, 520.0);
        let halb = (a.b - 16.0) / 2.0;
        let c = ui.kasten(tx("Temperatur, letzte Stunde (°C)", "Temperature, last hour (°C)"), r(a.x, y, halb, hoehe));
        let temperatur: Vec<i32> = self.verlauf.iter().map(|m| m.0).collect();
        self.diagramm(ui, c, &[("CPU", &temperatur, ui.skin.akzent)], 30, 90, 20);
        let c = ui.kasten(tx("Drehzahl, letzte Stunde (U/min)", "Speed, last hour (rpm)"), r(a.x + halb + 16.0, y, halb, hoehe));
        let luefter: Vec<i32> = self.verlauf.iter().map(|m| m.1).collect();
        let pumpe: Vec<i32> = self.verlauf.iter().map(|m| m.2).collect();
        let oben = (luefter.iter().chain(&pumpe).max().copied().unwrap_or(0) / 1000 + 1) * 1000;
        self.diagramm(ui, c, &[(tx("Pumpe", "Pump"), &pumpe, ui.skin.leise), (tx("Lüfter", "Fans"), &luefter, ui.skin.akzent)], 0, oben.max(2000), oben.max(2000) / 4);
        y += hoehe + 16.0;

        ui.karte(r(a.x, y, a.b, 66.0));
        self.geaendert |= ui.schalter(id("licht-an", 0), r(a.x + 20.0, y + 15.0, 190.0, 36.0), tx("Beleuchtung", "Lighting"), &mut self.k.licht_an);
        if self.k.tastenkuerzel {
            ui.leise(tx("Strg + Alt + F5 bis F8 wechselt das Profil, F9 schaltet das Licht", "Ctrl + Alt + F5 to F8 switches the profile, F9 toggles the lights"), r(a.x + 220.0, y, a.b - 240.0, 66.0), 12.5, Lage::Rechts);
        }
        y + 66.0
    }

    fn diagramm(&self, ui: &mut Ui, a: R, reihen: &[(&str, &Vec<i32>, Ton)], min: i32, max: i32, schritt: i32) {
        let s = ui.skin;
        let d = r(a.x + 40.0, a.y + 22.0, a.b - 44.0, a.h - 44.0);
        let py = |w: i32| d.y + d.h - d.h * (w.clamp(min, max) - min) as f32 / (max - min) as f32;
        for w in (min..=max).step_by(schritt.max(1) as usize) {
            ui.z.linie((d.x, py(w)), (d.x + d.b, py(w)), s.text.mit(0.13), 1.0);
            ui.leise(&w.to_string(), r(a.x - 8.0, py(w) - 8.0, 40.0, 16.0), 11.0, Lage::Rechts);
        }
        for (i, t) in [tx("vor 60 min", "60 min ago"), tx("vor 30 min", "30 min ago"), tx("jetzt", "now")].iter().enumerate() {
            ui.leise(t, r(d.x, d.y + d.h + 6.0, d.b, 16.0), 11.0, [Lage::Links, Lage::Mitte, Lage::Rechts][i]);
        }
        let mut x = d.x;
        for (name, werte, farbe) in reihen {
            // Rechts steht immer die neueste Messung
            let punkte: Vec<(f32, f32)> = werte.iter().enumerate().filter(|(_, w)| **w > 0)
                .map(|(i, w)| (d.x + d.b - (werte.len() - 1 - i) as f32 * d.b / 719.0, py(*w))).collect();
            ui.z.unter_kurve(&punkte, d.y + d.h, farbe.mit(0.22));
            ui.z.vieleck(&punkte, false, None, Some((*farbe, 1.8)));
            if reihen.len() > 1 {
                ui.z.linie((x, a.y + 8.0), (x + 16.0, a.y + 8.0), *farbe, 3.0);
                ui.leise(name, r(x + 22.0, a.y, 80.0, 16.0), 12.0, Lage::Links);
                x += 90.0;
            }
        }
    }

    // ---- Kühlung ----

    fn kuehlung(&mut self, ui: &mut Ui, a: R) -> f32 {
        let s = self.status.clone();
        let halb = (a.b - 16.0) / 2.0;
        let mut namen: Vec<String> = s.gruppen.iter().map(|g| g.0.clone()).chain(self.k.gruppen.keys().cloned()).collect();
        namen.sort();
        namen.dedup();
        let h1 = (60.0 + 44.0 * (namen.len() as f32 + 1.0)).max(192.0);
        let mut y = a.y;

        let c = ui.kasten(tx("Feste Werte im normalen Betrieb", "Fixed values in normal use"), r(a.x, y, halb, h1));
        for (i, n) in namen.iter().enumerate() {
            let zy = c.y + i as f32 * 44.0;
            let mut g = self.k.gruppe(n);
            ui.text(&steuerungen::kurzname(n).unwrap_or_else(|| tf!("Lüftergruppe {}", "Fan group {}", i + 1)), r(c.x, zy, 130.0, 34.0), 14.0, Lage::Links);
            if ui.zahl("gruppe", i, c.x + 132.0, zy, &mut g.upm, MIN_UPM, MAX_UPM, 50) {
                self.k.gruppen.insert(n.clone(), g);
                self.geaendert = true;
            }
            let ist = s.gruppen.iter().find(|x| &x.0 == n).map_or(tx("getrennt", "offline").into(), |x| tf!("{} U/min", "{} rpm", x.2.iter().sum::<i32>() / x.2.len().max(1) as i32));
            ui.leise(&ist, r(c.x + 288.0, zy, c.b - 288.0, 34.0), 12.5, Lage::Rechts);
        }
        let zy = c.y + namen.len() as f32 * 44.0;
        ui.text(tx("Pumpe in %", "Pump in %"), r(c.x, zy, 130.0, 34.0), 14.0, Lage::Links);
        self.geaendert |= ui.zahl("pumpe", 0, c.x + 132.0, zy, &mut self.k.pumpe_prozent, MIN_PUMPE, 100, 5);
        ui.leise(&s.pumpe_upm.map_or(tx("getrennt", "offline").into(), |u| tf!("{u} U/min", "{u} rpm")), r(c.x + 288.0, zy, c.b - 288.0, 34.0), 12.5, Lage::Rechts);

        let c = ui.kasten(tx("Werte, solange ein Spiel läuft", "Values while a game is running"), r(a.x + halb + 16.0, y, halb, h1));
        ui.text(tx("Lüfter in U/min", "Fans in rpm"), r(c.x, c.y, 130.0, 34.0), 14.0, Lage::Links);
        self.geaendert |= ui.zahl("spiel-upm", 0, c.x + 132.0, c.y, &mut self.k.spiel_luefter_upm, MIN_UPM, MAX_UPM, 50);
        ui.text(tx("Pumpe in %", "Pump in %"), r(c.x, c.y + 44.0, 130.0, 34.0), 14.0, Lage::Links);
        self.geaendert |= ui.zahl("spiel-pumpe", 0, c.x + 132.0, c.y + 44.0, &mut self.k.spiel_pumpe_prozent, MIN_PUMPE, 100, 5);
        ui.leise(tx("Gilt im Profil Automatik. Eigene Werte je Spiel: Seite Spiele.", "Used by the Automatic profile. For values per game, see Games."), r(c.x, c.y + 90.0, c.b, 30.0), 12.5, Lage::Links);
        y += h1 + 16.0;

        ui.karte(r(a.x, y, a.b, 98.0));
        self.geaendert |= ui.schalter(id("drossel", 0), r(a.x + 20.0, y + 14.0, 360.0, 36.0), tx("Drosselschutz: alles auf Maximum", "Throttle guard: everything to maximum"), &mut self.k.drosselschutz);
        let (x1, x2) = (a.x + a.b - 454.0, a.x + a.b - 170.0);
        ui.text(tx("ab °C", "at °C"), r(x1 - 60.0, y + 14.0, 50.0, 36.0), 14.0, Lage::Rechts);
        self.geaendert |= ui.zahl("drossel-t", 0, x1, y + 15.0, &mut self.k.drosselschutz_temperatur, 75, 90, 1);
        ui.text(tx("halten (min)", "hold (min)"), r(x2 - 120.0, y + 14.0, 110.0, 36.0), 14.0, Lage::Rechts);
        self.geaendert |= ui.zahl("drossel-m", 0, x2, y + 15.0, &mut self.k.drosselschutz_minuten, 1, 30, 1);
        ui.leise(&tf!("Zurück geht es erst, wenn der Prozessor eine Minute lang höchstens {} °C hat, dann in Stufen. Kurze Spitzen zählen nicht.", "Steps back only after the processor has stayed at {} °C or below for one minute. Short spikes are ignored.", self.k.drosselschutz_temperatur - 15), r(a.x + 20.0, y + 58.0, a.b - 40.0, 24.0), 12.5, Lage::Links);
        y += 114.0;

        const H: f32 = 330.0;
        ui.karte(r(a.x, y, a.b, H));
        self.geaendert |= ui.schalter(id("kurve", 0), r(a.x + 20.0, y + 12.0, 420.0, 30.0), tx("Bei Wärme automatisch stärker kühlen", "Cool harder when it gets warm"), &mut self.k.kurve_aktiv);
        ui.leise(tx("Hebt die Werte an, senkt sie nie. Punkte ziehen.", "Raises the values, never lowers them. Drag the points."), r(a.x + 440.0, y + 12.0, a.b - 460.0, 30.0), 12.5, Lage::Rechts);
        let t = self.status.cpu;
        let kb = (a.b - 56.0) / 2.0;
        self.geaendert |= kurve(ui, "kurve-l", r(a.x + 20.0, y + 54.0, kb, H - 68.0), tx("Lüfter (U/min)", "Fans (rpm)"), &mut self.k.kurve_luefter, (MIN_UPM, 2200), 50, 500, t);
        self.geaendert |= kurve(ui, "kurve-p", r(a.x + 36.0 + kb, y + 54.0, kb, H - 68.0), tx("Pumpe (%)", "Pump (%)"), &mut self.k.kurve_pumpe, (MIN_PUMPE, 100), 5, 20, t);
        y += H + 16.0;

        ui.karte(r(a.x, y, a.b, 66.0));
        self.geaendert |= ui.schalter(id("schutz", 0), r(a.x + 20.0, y + 15.0, a.b - 40.0, 36.0), tx("Pumpenschutz: volle Kühlung und Hinweis, wenn sich die Wasserpumpe nicht dreht", "Pump protection: full cooling and a warning if the water pump stops turning"), &mut self.k.schutz_aktiv);
        y + 66.0
    }

    // ---- Licht ----

    fn ziele(&self) -> Vec<Ziel> {
        let z = |wo, name: &str, eigene, luefter, leds| Ziel { wo, name: name.into(), eigene, luefter, leds };
        if self.k.synchron {
            return vec![z(Wo::Gemeinsam, tx("Alle Geräte", "All devices"), None, true, 0)];
        }
        // Nur anbieten, was da und gewählt ist
        let an = |id: &str| self.status.geraete.iter().any(|g| g.id == id && g.gewaehlt(&self.k.geraete));
        let mut v = vec![];
        let gruppen = self.lichtgruppen().len();
        if gruppen > 0 || an(geraete::LIANLI) {
            v.push(z(Wo::AlleLuefter, tx("Alle Lüfter", "All fans"), None, true, 0));
        }
        v.extend((0..gruppen).map(|i| z(Wo::Gruppe(i), &tf!("Gruppe {}", "Group {}", i + 1), None, true, 0)));
        if an(geraete::AURA) {
            v.push(z(Wo::Mainboard, tx("Mainboard", "Board"), None, false, 6));
            v.extend((0..2).map(|i| z(Wo::Rgb(i), &format!("RGB {}", i + 1), None, false, 1)));
            v.extend((0..2).map(|i| z(Wo::Argb(i), &format!("ARGB {}", i + 1), None, false, self.k.argb[i].leds as usize)));
        }
        if an(geraete::RAM) {
            v.push(z(Wo::Ram, tx("RAM", "Memory"), Some(&ram::EFFEKTE), false, 0));
        }
        if an(geraete::AZOTH) {
            v.push(z(Wo::Tastatur, tx("Tastatur", "Keyboard"), Some(&usblicht::TASTATUR_EFFEKTE), false, 0));
        }
        if v.is_empty() || self.status.geraete.iter().any(|g| matches!(g.weg, Weg::LampArray | Weg::OpenRgb) && g.gewaehlt(&self.k.geraete)) {
            v.push(z(Wo::Weitere, tx("Weitere", "Other"), None, false, 16));
        }
        v
    }

    /// Lüftergruppen mit eigenem Licht; Anschlüsse an Lüftersteuerungen haben keins.
    fn lichtgruppen(&self) -> Vec<&String> {
        self.status.gruppen.iter().map(|g| &g.0).filter(|n| steuerungen::kurzname(n).is_none()).collect()
    }

    fn licht_lesen(&self, wo: Wo) -> Licht {
        let gruppe = |i: usize| self.lichtgruppen().get(i).map_or(Gruppe::default().licht, |n| self.k.gruppe(n).licht);
        match wo {
            Wo::Gemeinsam => self.k.gemeinsam.clone(),
            Wo::AlleLuefter => gruppe(0),
            Wo::Gruppe(i) => gruppe(i),
            Wo::Mainboard => self.k.mainboard.clone(),
            Wo::Rgb(i) => self.k.rgb[i].clone(),
            Wo::Argb(i) => self.k.argb[i].clone(),
            Wo::Ram => self.k.ram.clone(),
            Wo::Tastatur => self.k.tastatur.clone(),
            Wo::Weitere => self.k.weitere.clone(),
        }
    }

    fn licht_schreiben(&mut self, wo: Wo, l: Licht) {
        self.geaendert = true;
        match wo {
            Wo::Gemeinsam => self.k.gemeinsam = l,
            Wo::AlleLuefter | Wo::Gruppe(_) => {
                let namen: Vec<String> = self.lichtgruppen().into_iter().cloned().collect();
                for (i, n) in namen.into_iter().enumerate() {
                    if wo == Wo::AlleLuefter || wo == Wo::Gruppe(i) {
                        let mut neu = self.k.gruppe(&n);
                        neu.licht = l.clone();
                        self.k.gruppen.insert(n, neu);
                    }
                }
            }
            Wo::Mainboard => self.k.mainboard = l,
            Wo::Rgb(i) => self.k.rgb[i] = l,
            Wo::Argb(i) => self.k.argb[i] = l,
            Wo::Ram => self.k.ram = l,
            Wo::Tastatur => self.k.tastatur = l,
            Wo::Weitere => self.k.weitere = l,
        }
    }

    fn licht(&mut self, ui: &mut Ui, a: R) -> f32 {
        let mut y = a.y;
        ui.karte(r(a.x, y, a.b, 62.0));
        self.geaendert |= ui.schalter(id("licht-an", 1), r(a.x + 20.0, y + 13.0, 150.0, 36.0), tx("Licht an", "Lights on"), &mut self.k.licht_an);
        if ui.schalter(id("synchron", 0), r(a.x + 180.0, y + 13.0, 230.0, 36.0), tx("Alle Geräte synchron", "Sync all devices"), &mut self.k.synchron) {
            (self.geaendert, self.ziel) = (true, 0);
        }
        if self.k.synchron {
            ui.leise(tx("Feinabgleich zu den Lüftern (ms)", "Fine-tune against the fans (ms)"), r(a.x + 420.0, y + 13.0, a.b - 420.0 - 186.0, 36.0), 12.5, Lage::Rechts);
            self.geaendert |= ui.zahl("versatz", 0, a.x + a.b - 170.0, y + 14.0, &mut self.k.versatz_ms, -5000, 5000, 50);
        }
        y += 78.0;

        let ziele = self.ziele();
        self.ziel = self.ziel.min(ziele.len() - 1);
        if ziele.len() > 1 {
            let namen: Vec<&str> = ziele.iter().map(|z| z.name.as_str()).collect();
            let b = (a.b - 24.0 + 6.0) / namen.len() as f32;
            ui.karte(r(a.x, y, a.b, 60.0));
            for (i, n) in namen.iter().enumerate() {
                if ui.knopf(id("ziel", i), r(a.x + 12.0 + i as f32 * b, y + 12.0, b - 6.0, 36.0), n, i == self.ziel) {
                    (self.ziel, self.farbton) = (i, None);
                }
            }
            y += 76.0;
        }
        let ziel = &ziele[self.ziel];
        let mut l = self.licht_lesen(ziel.wo);
        let vorher = l.clone();

        // Vorschau: läuft in einem eigenen, kleinen Bildausschnitt
        ui.karte(r(a.x, y, a.b, 176.0));
        let flaeche = r(a.x + 14.0, y + 14.0, a.b - 28.0, 148.0);
        if ziel.eigene.is_some() {
            self.vorschau = None;
            ui.leise(tx("Diesen Effekt erzeugt das Gerät selbst, deshalb gibt es hier keine Vorschau.", "The device creates this effect itself, so there is no preview here."), flaeche, 13.5, Lage::Mitte);
        } else {
            if self.vorschau_fuer.as_ref() != Some(&(l.clone(), self.ziel)) || self.vorschau.is_none() {
                let bild = if ziel.luefter { effekte::erzeugen(&l, 3) } else { effekte::streifen(&l, ziel.leds, false) };
                self.vorschau = Some((flaeche, bild, ziel.luefter));
                self.vorschau_fuer = Some((l.clone(), self.ziel));
            }
            if let Some(v) = &mut self.vorschau {
                v.0 = flaeche;
            }
            self.vorschau_zeichnen(ui);
        }
        y += 192.0;

        // Effekte als Knöpfe statt in einer Liste: jeder ist mit einem Klick erreichbar
        let namen: Vec<(&str, usize, bool)> = match ziel.eigene {
            Some(e) => e.iter().map(|e| (e.name, e.farben, e.richtung)).collect(),
            None => effekte::ALLE.iter().map(|e| (e.name, e.farben, e.richtung)).collect(),
        };
        let spalten = (a.b / 146.0).floor().max(1.0);
        let b = (a.b - 32.0 + 8.0) / spalten;
        let zeilen = (namen.len() as f32 / spalten).ceil();
        ui.karte(r(a.x, y, a.b, zeilen * 42.0 + 24.0));
        for (i, (n, ..)) in namen.iter().enumerate() {
            let (s, z) = (i as f32 % spalten, (i as f32 / spalten).floor());
            if ui.knopf(id("effekt", i), r(a.x + 16.0 + s * b, y + 16.0 + z * 42.0, b - 8.0, 34.0), sprache::name(n), *n == l.effekt) {
                l.effekt = n.to_string();
            }
        }
        y += zeilen * 42.0 + 40.0;
        let (_, farben, richtung) = *namen.iter().find(|n| n.0 == l.effekt).unwrap_or(&namen[0]);

        let halb = (a.b - 16.0) / 2.0;
        let hoch = 250.0;
        let c = ui.kasten(tx("Farben", "Colours"), r(a.x, y, halb, hoch));
        if farben == 0 {
            ui.leise(tx("Dieser Effekt hat eigene Farben.", "This effect has its own colours."), r(c.x, c.y, c.b, 30.0), 13.0, Lage::Links);
        } else {
            self.farbwahl(ui, c, &mut l, farben);
        }

        let c = ui.kasten(tx("Ablauf", "Motion"), r(a.x + halb + 16.0, y, halb, hoch));
        let zeile = |i: f32| c.y + i * 42.0;
        ui.text(tx("Tempo", "Speed"), r(c.x, zeile(0.0), 96.0, 32.0), 14.0, Lage::Links);
        ui.regler(id("tempo", 0), r(c.x + 100.0, zeile(0.0), c.b - 152.0, 32.0), &mut l.tempo, 1, 5, 1);
        ui.fett(&l.tempo.to_string(), r(c.x + c.b - 46.0, zeile(0.0), 46.0, 32.0), 14.0, Lage::Rechts);
        ui.text(tx("Helligkeit", "Brightness"), r(c.x, zeile(1.0), 96.0, 32.0), 14.0, Lage::Links);
        ui.regler(id("hell", 0), r(c.x + 100.0, zeile(1.0), c.b - 152.0, 32.0), &mut l.helligkeit, 0, 100, 5);
        ui.fett(&format!("{} %", l.helligkeit), r(c.x + c.b - 50.0, zeile(1.0), 50.0, 32.0), 14.0, Lage::Rechts);
        let mut n = 2.0;
        if richtung {
            ui.text(tx("Richtung", "Direction"), r(c.x, zeile(n), 96.0, 34.0), 14.0, Lage::Links);
            if let Some(i) = ui.auswahl("richtung", r(c.x + 100.0, zeile(n), c.b - 94.0, 34.0), &[tx("Vorwärts", "Forward"), tx("Rückwärts", "Backward")], l.rueckwaerts as usize) {
                l.rueckwaerts = i == 1;
            }
            n += 1.0;
        }
        if ziel.luefter {
            const B: [Bereich; 3] = [Bereich::Alles, Bereich::Aussen, Bereich::Mitte];
            ui.text(tx("Bereich", "Area"), r(c.x, zeile(n), 96.0, 34.0), 14.0, Lage::Links);
            if let Some(i) = ui.auswahl("bereich", r(c.x + 100.0, zeile(n), c.b - 94.0, 34.0), &[tx("Alles", "All"), tx("Außen", "Outer"), tx("Mitte", "Centre")], B.iter().position(|b| *b == l.bereich).unwrap_or(0)) {
                l.bereich = B[i];
            }
        } else if matches!(ziel.wo, Wo::Argb(_)) {
            ui.text("LEDs", r(c.x, zeile(n), 96.0, 34.0), 14.0, Lage::Links);
            ui.zahl("leds", 0, c.x + 100.0, zeile(n), &mut l.leds, 1, 120, 1);
        }
        y += hoch;

        if l != vorher {
            self.licht_schreiben(ziel.wo, l.clone());
            ui.nochmal = true;
        }
        if !self.k.synchron {
            y += 14.0;
            if ui.knopf(id("auf-alle", 0), r(a.x, y, 250.0, 36.0), tx("Auf alle Geräte übertragen", "Apply to all devices"), false) {
                self.auf_alle(&l);
            }
            y += 36.0;
        }
        y
    }

    /// Kennt ein Gerät den Effekt nicht, leuchtet es statisch in der ersten Farbe.
    fn auf_alle(&mut self, von: &Licht) {
        for z in self.ziele().iter().filter(|z| z.wo != Wo::AlleLuefter) {
            let alt = self.licht_lesen(z.wo);
            let kennt = z.eigene.is_none_or(|e| e.iter().any(|e| e.name == von.effekt));
            let effekt = if kennt { von.effekt.clone() } else { "Statisch".into() };
            let bereich = if z.luefter { von.bereich } else { alt.bereich };
            self.licht_schreiben(z.wo, Licht { effekt, bereich, leds: alt.leds, ..von.clone() });
        }
    }

    fn farbwahl(&mut self, ui: &mut Ui, c: R, l: &mut Licht, anzahl: usize) {
        self.farbe = self.farbe.min(anzahl - 1);
        for i in 0..anzahl {
            let a = r(c.x + i as f32 * 52.0, c.y, 44.0, 34.0);
            let (_, klick) = ui.eigene(id("farbe", i), a);
            if klick {
                (self.farbe, self.farbton) = (i, None);
            }
            ui.z.flaeche(a, 8.0, ton(Farbe::aus_hex(&l.farben[i])));
            ui.z.rahmen(a, 8.0, if i == self.farbe { ui.skin.text } else { ui.skin.text.mit(0.3) }, if i == self.farbe { 3.0 } else { 1.0 });
        }
        let jetzt = Farbe::aus_hex(&l.farben[self.farbe]);
        let (h, mut s, mut v) = jetzt.hsv();
        let mut h = self.farbton.unwrap_or(h);
        if let Some(t) = ui.textfeld(id("hex", self.farbe), r(c.x + c.b - 104.0, c.y, 104.0, 34.0), &l.farben[self.farbe], |c| c.is_ascii_hexdigit() || c == '#', 7) {
            if t.trim_start_matches('#').len() == 6 {
                l.farben[self.farbe] = Farbe::aus_hex(&t).hex();
                self.farbton = None;
                return;
            }
        }
        // Großes Feld: Sättigung und Helligkeit; darunter der Farbton
        let feld = r(c.x, c.y + 46.0, c.b, c.h - 82.0);
        let leiste = r(c.x, c.y + c.h - 26.0, c.b, 18.0);
        let mut neu = false;
        if let Some((x, y)) = ui.ziehen(id("sv", 0), feld) {
            s = ((x - feld.x) / feld.b).clamp(0.0, 1.0) as f64;
            v = 1.0 - ((y - feld.y) / feld.h).clamp(0.0, 1.0) as f64;
            neu = true;
        }
        if let Some((x, _)) = ui.ziehen(id("ton", 0), leiste) {
            h = ((x - leiste.x) / leiste.b).clamp(0.0, 0.9999) as f64 * 360.0;
            neu = true;
        }
        let rein = ton(Farbe::aus_hsv(h, 1.0, 1.0));
        ui.z.verlauf(feld, 8.0, &[Ton(1.0, 1.0, 1.0, 1.0), rein], false);
        ui.z.verlauf(feld, 8.0, &[Ton(0.0, 0.0, 0.0, 0.0), Ton(0.0, 0.0, 0.0, 1.0)], true);
        let (px, py) = (feld.x + feld.b * s as f32, feld.y + feld.h * (1.0 - v as f32));
        ui.z.kreis(px, py, 8.0, Ton(1.0, 1.0, 1.0, 1.0));
        ui.z.kreis(px, py, 6.0, ton(Farbe::aus_hsv(h, s, v)));
        let bogen: Vec<Ton> = (0..=6).map(|i| ton(Farbe::aus_hsv(i as f64 * 60.0, 1.0, 1.0))).collect();
        ui.z.verlauf(leiste, 9.0, &bogen, false);
        let hx = leiste.x + leiste.b * (h / 360.0) as f32;
        ui.z.kreis(hx, leiste.y + 9.0, 10.0, Ton(1.0, 1.0, 1.0, 1.0));
        ui.z.kreis(hx, leiste.y + 9.0, 7.5, rein);
        if neu {
            self.farbton = Some(h);
            l.farben[self.farbe] = Farbe::aus_hsv(h, s, v).hex();
        }
    }

    /// Zeichnet nur die Vorschau neu; das geschieht bis zu 20-mal je Sekunde.
    pub fn vorschau_zeichnen(&self, ui: &mut Ui) {
        let Some((a, bild, luefter)) = &self.vorschau else { return };
        let (n, _) = self.kern.takt().bild(bild.bilder, bild.ms, 0.0);
        let rgb = bild.bild(n);
        ui.z.ausschnitt(Some(r(a.x, a.y.max(ui.grenze.y), a.b, (a.y + a.h - a.y.max(ui.grenze.y)).max(0.0))));
        ui.z.flaeche(*a, 10.0, Ton(0.035, 0.035, 0.045, 1.0));
        let punkt = |led: usize, p: R| ui.z.oval(p, Ton(rgb[led * 3] as f32 / 255.0, rgb[led * 3 + 1] as f32 / 255.0, rgb[led * 3 + 2] as f32 / 255.0, 1.0));
        if *luefter {
            let zahl = bild.leds / LEDS_JE_LUEFTER;
            let seite = (a.h - 20.0).min((a.b - 20.0) / zahl as f32);
            for l in 0..zahl {
                let (x, y, schritt) = (a.x + (a.b - seite * zahl as f32) / 2.0 + l as f32 * seite, a.y + (a.h - seite) / 2.0, seite / 8.0);
                for s in 0..8 {
                    let px = x + s as f32 * schritt + 1.0;
                    punkt(l * 24 + 15 - s, r(px, y, schritt - 2.0, seite * 0.07));
                    punkt(l * 24 + 23 - s, r(px, y + seite * 0.93, schritt - 2.0, seite * 0.07));
                    let w = std::f32::consts::PI * (1.0 + 2.0 * (s as f32 - 1.0) / 8.0);
                    let (rad, d) = (seite * 0.2, seite * 0.12);
                    punkt(l * 24 + s, r(x + seite / 2.0 + w.cos() * rad - d / 2.0, y + seite / 2.0 + w.sin() * rad - d / 2.0, d, d));
                }
            }
        } else {
            let (reihe, zeilen) = (bild.leds.min(30), bild.leds.div_ceil(30));
            let d = (a.b / (reihe as f32 + 1.0)).min(a.h / (zeilen as f32 + 1.0)).min(48.0);
            for i in 0..bild.leds {
                punkt(i, r(a.x + (a.b - d * reihe as f32) / 2.0 + (i % 30) as f32 * d, a.y + (a.h - d * zeilen as f32) / 2.0 + (i / 30) as f32 * d, d * 0.8, d * 0.8));
            }
        }
        ui.z.ausschnitt(None);
    }

    // ---- Spiele ----

    fn spiele(&mut self, ui: &mut Ui, a: R) -> f32 {
        let mut y = a.y;
        let c = r(a.x, y, a.b, 66.0);
        ui.karte(c);
        let text = self.status.spiel.as_ref().map_or(tx("Kein Spiel erkannt. Steam-Spiele und von Windows erkannte Spiele findet das Programm von selbst.", "No game detected. Steam games and games known to Windows are found automatically.").into(), |s| tf!("Gerade läuft: {s}", "Now running: {s}"));
        ui.text(&text, r(c.x + 20.0, y, c.b - 40.0, 66.0), 13.5, Lage::Links);
        y += 82.0;

        // Eigene Werte je Spiel
        let namen: Vec<String> = self.k.spielwerte.keys().cloned().collect();
        let hoch = 104.0 + 42.0 * namen.len() as f32;
        let c = ui.kasten(tx("Eigene Werte für einzelne Spiele", "Values for individual games"), r(a.x, y, a.b, hoch));
        for (i, n) in namen.iter().enumerate() {
            let zy = c.y + i as f32 * 42.0;
            let mut w = self.k.spielwerte[n];
            ui.text(n, r(c.x, zy, c.b - 480.0, 34.0), 14.0, Lage::Links);
            ui.leise(tx("U/min", "rpm"), r(c.x + c.b - 470.0, zy, 50.0, 34.0), 12.5, Lage::Rechts);
            let mut neu = ui.zahl("sw-upm", i, c.x + c.b - 412.0, zy, &mut w.upm, MIN_UPM, MAX_UPM, 50);
            ui.leise(tx("Pumpe %", "Pump %"), r(c.x + c.b - 254.0, zy, 56.0, 34.0), 12.5, Lage::Rechts);
            neu |= ui.zahl("sw-pumpe", i, c.x + c.b - 190.0, zy, &mut w.pumpe, MIN_PUMPE, 100, 5);
            if neu {
                self.k.spielwerte.insert(n.clone(), w);
                self.geaendert = true;
            }
            if ui.symbolknopf(id("sw-weg", i), r(c.x + c.b - 32.0, zy + 1.0, 32.0, 32.0), '\u{E74D}') {
                self.k.spielwerte.remove(n);
                self.geaendert = true;
            }
        }
        let zy = c.y + namen.len() as f32 * 42.0;
        if ui.knopf(id("sw-neu", 0), r(c.x, zy, 190.0, 34.0), tx("Spiel auswählen …", "Choose game …"), false) {
            self.auftrag = Some(Auftrag::Spielwerte);
        }
        if let Some(s) = self.status.spiel.as_ref().map(|s| s.to_lowercase()).filter(|s| !self.k.spielwerte.contains_key(s)) {
            if ui.knopf(id("sw-jetzt", 0), r(c.x + 200.0, zy, 260.0, 34.0), tx("Für das laufende Spiel", "For the running game"), false) {
                self.k.spielwerte.insert(s, Spielwerte { upm: self.k.spiel_luefter_upm, pumpe: self.k.spiel_pumpe_prozent });
                self.geaendert = true;
            }
        }
        y += hoch + 16.0;

        for (n, (titel, hinzu, auftrag)) in [
            (tx("Spieleordner: Jedes Programm darin gilt als Spiel", "Game folders: every program inside counts as a game"), tx("Ordner hinzufügen …", "Add folder …"), Auftrag::Ordner),
            (tx("Weitere Spiele", "More games"), tx("Programm hinzufügen …", "Add program …"), Auftrag::Spiel),
            (tx("Nie als Spiel behandeln", "Never treat as a game"), tx("Programm hinzufügen …", "Add program …"), Auftrag::KeinSpiel),
        ].into_iter().enumerate() {
            let liste = match n { 0 => &mut self.k.spieleordner, 1 => &mut self.k.zusaetzliche_spiele, _ => &mut self.k.kein_spiel };
            let hoch = 104.0 + 36.0 * liste.len() as f32;
            let c = ui.kasten(titel, r(a.x, y, a.b, hoch));
            let mut weg = None;
            for (i, e) in liste.iter().enumerate() {
                let zy = c.y + i as f32 * 36.0;
                ui.text(e, r(c.x, zy, c.b - 50.0, 32.0), 14.0, Lage::Links);
                if ui.symbolknopf(id("weg", n * 1000 + i), r(c.x + c.b - 32.0, zy, 32.0, 32.0), '\u{E74D}') {
                    weg = Some(i);
                }
            }
            if ui.knopf(id("dazu", n), r(c.x, c.y + liste.len() as f32 * 36.0, 190.0, 34.0), hinzu, false) {
                self.auftrag = Some(auftrag);
            }
            if let Some(i) = weg {
                liste.remove(i);
                self.geaendert = true;
            }
            y += hoch + 16.0;
        }
        ui.karte(r(a.x, y, a.b, 66.0));
        ui.text(tx("Nach dem Spielende noch so viele Sekunden warten", "Seconds to wait after a game closes"), r(a.x + 20.0, y, a.b - 220.0, 66.0), 14.0, Lage::Links);
        self.geaendert |= ui.zahl("wartezeit", 0, a.x + a.b - 170.0, y + 16.0, &mut self.k.wartezeit_nach_spielende_sekunden, 0, 600, 5);
        y + 66.0
    }

    // ---- System ----

    fn system(&mut self, ui: &mut Ui, a: R) -> f32 {
        const KB: usize = 176;
        const KH: usize = 104;
        if self.kacheln.is_empty() {
            // Verkleinerte Ansicht des echten Hintergrunds
            if let Some(bilder) = self.kachelbilder.get() {
                self.kacheln = bilder.iter().filter_map(|b| ui.z.bild_erzeugen(b, KB * 2, KH * 2)).collect();
            } else if !self.kacheln_laufen {
                self.kacheln_laufen = true;
                let ziel = self.kachelbilder.clone();
                let fertig = ui.z.neu_melder();
                std::thread::spawn(move || {
                    let _ = ziel.set(SKINS.iter().map(|s| skins::hintergrund(s, KB * 2, KH * 2, 0.31)).collect());
                    fertig();
                });
            }
        }
        let mut y = a.y;
        let b = (a.b - 40.0 + 12.0) / 5.0;
        let kh = (b - 12.0) * KH as f32 / KB as f32;
        let hoch = 52.0 + 2.0 * (kh + 40.0) + 8.0;
        let c = ui.kasten(tx("Aussehen", "Appearance"), r(a.x, y, a.b, hoch));
        for (i, s) in SKINS.iter().enumerate() {
            let k = r(c.x + (i % 5) as f32 * b, c.y + (i / 5) as f32 * (kh + 40.0), b - 12.0, kh);
            let (heiss, klick) = ui.eigene(id("skin", i), r(k.x, k.y, k.b, kh + 30.0));
            if klick && self.k.skin != i {
                (self.k.skin, self.geaendert) = (i, true);
            }
            if let Some(bild) = self.kacheln.get(i) {
                ui.z.bild(bild, k);
            }
            // Kleine Musterkarte in den Farben des Skins
            let m = r(k.x + k.b * 0.42, k.y + k.h * 0.26, k.b * 0.5, k.h * 0.54);
            ui.z.flaeche(m, 5.0, s.karte);
            ui.z.rahmen(m, 5.0, s.rand, 1.0);
            ui.z.flaeche(r(m.x + 7.0, m.y + 8.0, m.b * 0.55, 4.0), 2.0, s.text);
            ui.z.flaeche(r(m.x + 7.0, m.y + m.h - 14.0, m.b * 0.35, 7.0), 3.0, s.aktiv);
            ui.z.kreis(m.x + m.b - 13.0, m.y + m.h - 11.0, 4.5, s.akzent);
            let gewaehlt = i == self.k.skin;
            ui.z.rahmen(k, 4.0, if gewaehlt { ui.skin.akzent } else { ui.skin.text.mit(if heiss { 0.6 } else { 0.25 }) }, if gewaehlt { 3.0 } else { 1.0 });
            let t = r(k.x, k.y + kh + 5.0, k.b, 22.0);
            if gewaehlt { ui.fett(sprache::name(s.name), t, 13.5, Lage::Mitte) } else { ui.leise(sprache::name(s.name), t, 13.5, Lage::Mitte) }
        }
        y += hoch + 16.0;

        let da = self.k.bild_groesse != (0, 0);
        let hoch = if da { 148.0 } else { 104.0 };
        let c = ui.kasten(tx("Eigenes Bild als Hintergrund", "Your own picture as background"), r(a.x, y, a.b, hoch));
        if ui.knopf(id("bild", 0), r(c.x, c.y, 160.0, 34.0), if da { tx("Anderes Bild …", "Other picture …") } else { tx("Bild auswählen …", "Choose picture …") }, false) {
            self.auftrag = Some(Auftrag::Bild);
        }
        if da {
            let an = self.k.skin == skins::EIGENER;
            if ui.knopf(id("bild-an", 0), r(c.x + 170.0, c.y, 130.0, 34.0), if an { tx("Aktiv", "Active") } else { tx("Verwenden", "Use") }, an) && !an {
                (self.k.skin, self.geaendert) = (skins::EIGENER, true);
            }
            let (b, h) = self.k.bild_groesse;
            let lage = if b as f32 > h as f32 * 1.1 { tx("quer", "landscape") } else if h as f32 > b as f32 * 1.1 { tx("hochkant", "portrait") } else { tx("quadratisch", "square") };
            let zeigt = match bild::einpassung(self.k.bild_einpassung, (b, h), self.pixel) {
                bild::Einpassung::Fuellen => tx("füllt das Fenster", "fills the window"),
                bild::Einpassung::Ganz => tx("ganz zu sehen, Rand weich ergänzt", "shown in full with soft edges"),
            };
            let text = if self.warnung_bild { tx("Die Bilddatei fehlt oder ist beschädigt. Bitte neu auswählen.", "The picture is missing or damaged. Please choose it again.").into() } else { tf!("{b} × {h} Punkte, {lage}: {zeigt}", "{b} × {h} pixels, {lage}: {zeigt}") };
            ui.leise(&text, r(c.x + 312.0, c.y, c.b - 312.0, 34.0), 12.5, Lage::Rechts);
            ui.text(tx("Größe", "Size"), r(c.x, c.y + 46.0, 50.0, 34.0), 14.0, Lage::Links);
            if let Some(n) = ui.auswahl("einpassung", r(c.x + 56.0, c.y + 46.0, 330.0, 34.0), &[tx("Automatisch", "Automatic"), tx("Füllen", "Fill"), tx("Ganz zeigen", "Show all")], self.k.bild_einpassung) {
                (self.k.bild_einpassung, self.geaendert, self.hintergrund) = (n, true, None);
            }
            ui.text(tx("Deckkraft der Karten", "Card opacity"), r(c.x + 400.0, c.y + 46.0, 150.0, 34.0), 14.0, Lage::Rechts);
            if ui.regler(id("deckkraft", 0), r(c.x + 562.0, c.y + 47.0, c.b - 620.0, 32.0), &mut self.k.bild_deckkraft, 40, 95, 5) {
                self.geaendert = true;
                skins::eigenen_bauen(&self.k);
                ui.nochmal = true;
            }
            ui.fett(&format!("{} %", self.k.bild_deckkraft), r(c.x + c.b - 50.0, c.y + 46.0, 50.0, 34.0), 14.0, Lage::Rechts);
        } else {
            ui.leise(tx("Farben, Größe und Ausschnitt passen sich dem Bild von selbst an.", "Colours, size and crop adapt to the picture automatically."), r(c.x + 176.0, c.y, c.b - 176.0, 34.0), 13.0, Lage::Links);
        }
        y += hoch + 16.0;

        y = self.geraeteliste(ui, r(a.x, y, a.b, 0.0)) + 16.0;

        let c = ui.kasten(tx("Licht automatisch ausschalten", "Turn lights off automatically"), r(a.x, y, a.b, 182.0));
        self.geaendert |= ui.schalter(id("sperre", 0), r(c.x, c.y, c.b, 34.0), tx("Wenn der PC gesperrt ist", "When the PC is locked"), &mut self.k.dunkel_bei_sperre);
        self.geaendert |= ui.schalter(id("bildschirm", 0), r(c.x, c.y + 42.0, c.b, 34.0), tx("Wenn der Bildschirm aus ist", "When the screen is off"), &mut self.k.dunkel_bei_bildschirm_aus);
        self.geaendert |= ui.schalter(id("zeitplan", 0), r(c.x, c.y + 84.0, 220.0, 34.0), tx("Täglich in dieser Zeit", "Every day during"), &mut self.k.zeitplan_aktiv);
        for (i, (name, wert)) in [(tx("von", "from"), &mut self.k.dunkel_von), (tx("bis", "to"), &mut self.k.dunkel_bis)].into_iter().enumerate() {
            let x = c.x + 230.0 + i as f32 * 130.0;
            ui.leise(name, r(x, c.y + 84.0, 32.0, 34.0), 13.5, Lage::Rechts);
            let text = format!("{:02}:{:02}", *wert / 60, *wert % 60);
            if let Some(t) = ui.textfeld(id("zeit", i), r(x + 40.0, c.y + 84.0, 76.0, 34.0), &text, |c| c.is_ascii_digit() || c == ':', 5) {
                if let Some(neu) = uhrzeit(&t) {
                    *wert = neu;
                    self.geaendert = true;
                }
            }
        }
        y += 198.0;

        let c = ui.kasten(tx("Programm", "App"), r(a.x, y, a.b, 188.0));
        self.geaendert |= ui.schalter(id("kuerzel", 0), r(c.x, c.y, c.b, 34.0), tx("Tastenkürzel: Strg + Alt + F5 bis F8 für die Profile, F9 für das Licht", "Shortcuts: Ctrl + Alt + F5 to F8 for the profiles, F9 for the lights"), &mut self.k.tastenkuerzel);
        ui.text(tx("Sprache", "Language"), r(c.x, c.y + 46.0, 90.0, 34.0), 14.0, Lage::Links);
        const SPRACHEN: [Sprache; 3] = [Sprache::Automatisch, Sprache::Deutsch, Sprache::Englisch];
        if let Some(n) = ui.auswahl("sprache", r(c.x + 96.0, c.y + 46.0, 402.0, 34.0), &[tx("Wie Windows", "Same as Windows"), "Deutsch", "English"], SPRACHEN.iter().position(|s| *s == self.k.sprache).unwrap_or(0)) {
            (self.k.sprache, self.geaendert, ui.nochmal) = (SPRACHEN[n], true, true);
            sprache::setzen(self.k.sprache);
        }
        if ui.knopf(id("protokoll", 0), r(c.x, c.y + 92.0, 170.0, 34.0), tx("Protokoll öffnen", "Open log"), false) {
            self.auftrag = Some(Auftrag::Protokoll);
        }
        ui.leise(&format!("Version {}", env!("CARGO_PKG_VERSION")), r(c.x + 190.0, c.y + 92.0, c.b - 190.0, 34.0), 12.5, Lage::Rechts);
        y + 188.0
    }

    /// Alles, was erkannt wurde, mit Schaltern für das, was Frostwave bedienen kann.
    fn geraeteliste(&mut self, ui: &mut Ui, a: R) -> f32 {
        let liste = std::mem::take(&mut self.status.geraete);
        let hoch = 62.0 + 38.0 * liste.len() as f32 + 58.0;
        let c = ui.kasten(tx("Geräte", "Devices"), r(a.x, a.y, a.b, hoch));
        for (i, g) in liste.iter().enumerate() {
            if geraetezeile(ui, i, r(c.x, c.y + i as f32 * 38.0, c.b, 34.0), g, &mut self.k.geraete) {
                (self.geaendert, self.ziel) = (true, 0);
            }
        }
        let y = c.y + liste.len() as f32 * 38.0 + 8.0;
        if ui.knopf(id("suchen", 0), r(c.x, y, 170.0, 34.0), tx("Neu suchen", "Search again"), false) {
            self.kern.neu_suchen();
        }
        ui.leise(tx("Für weitere RGB-Geräte OpenRGB starten und dort den SDK-Server einschalten.", "For more RGB devices, start OpenRGB and switch on its SDK server."), r(c.x + 190.0, y, c.b - 190.0, 34.0), 12.5, Lage::Rechts);
        self.status.geraete = liste;
        a.y + hoch
    }
}

/// Eine Zeile der Geräteliste, auch für das Setup. Ergebnis: Wurde umgeschaltet?
pub fn geraetezeile(ui: &mut Ui, i: usize, a: R, g: &geraete::Geraet, wahl: &mut std::collections::BTreeMap<String, bool>) -> bool {
    let rechts = ui.z.breite(g.text(), 12.5, false) + 4.0;
    ui.leise(g.text(), r(a.x + a.b - rechts, a.y, rechts, a.h), 12.5, Lage::Rechts);
    let links = r(a.x, a.y, a.b - rechts - 10.0, a.h);
    let s = ui.skin;
    let mut an = g.gewaehlt(wahl);
    let neu = if g.steuerbar() {
        ui.schalter(id("geraet", i), links, &format!("        {}", g.name), &mut an)
    } else {
        ui.leise(&g.name, r(links.x + 86.0, links.y, links.b - 86.0, links.h), 14.0, Lage::Links);
        false
    };
    ui.symbol(g.symbol(), r(links.x + 52.0, links.y, 26.0, links.h), 15.0, if an { s.akzent } else { s.leise });
    if neu {
        wahl.insert(g.id.clone(), an);
    }
    neu
}

/// „7“, „730“, „7:30“ oder „07:30“ in Minuten seit Mitternacht.
fn uhrzeit(t: &str) -> Option<i32> {
    let (h, m) = match t.split_once(':') {
        Some((h, m)) => (h.parse().ok()?, if m.is_empty() { 0 } else { m.parse().ok()? }),
        None => {
            let n: i32 = t.parse().ok()?;
            if t.len() <= 2 { (n, 0) } else { (n / 100, n % 100) }
        }
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// Kühlkurve mit verschiebbaren Punkten.
#[allow(clippy::too_many_arguments)]
fn kurve(ui: &mut Ui, name: &str, a: R, titel: &str, punkte: &mut [(i32, i32)], (min, max): (i32, i32), schritt: i32, linien: i32, jetzt: Option<i32>) -> bool {
    const T: (i32, i32) = (30, 95);
    let s = ui.skin;
    ui.leise(titel, r(a.x, a.y, a.b, 18.0), 12.5, Lage::Links);
    let d = r(a.x + 40.0, a.y + 30.0, a.b - 56.0, a.h - 56.0);
    let px = |t: i32| d.x + d.b * (t - T.0) as f32 / (T.1 - T.0) as f32;
    let py = |w: i32| d.y + d.h - d.h * (w - min) as f32 / (max - min) as f32;
    let mut w = (min + linien - 1) / linien * linien;
    while w <= max {
        ui.z.linie((d.x, py(w)), (d.x + d.b, py(w)), s.text.mit(0.13), 1.0);
        ui.leise(&w.to_string(), r(a.x - 6.0, py(w) - 8.0, 40.0, 16.0), 11.0, Lage::Rechts);
        w += linien;
    }
    for t in (T.0..=T.1).step_by(10) {
        ui.leise(&format!("{t}°"), r(px(t) - 20.0, d.y + d.h + 6.0, 40.0, 16.0), 11.0, Lage::Mitte);
    }
    let mut neu = false;
    for i in 0..punkte.len() {
        let (x, y) = (px(punkte[i].0), py(punkte[i].1));
        if let Some((mx, my)) = ui.ziehen(id(name, i), r(x - 14.0, y - 14.0, 28.0, 28.0)) {
            // Punkte bleiben in ihrer Reihenfolge, und die Kurve fällt nie
            let links = if i > 0 { punkte[i - 1] } else { (T.0 - 2, min) };
            let rechts = if i + 1 < punkte.len() { punkte[i + 1] } else { (T.1 + 2, max) };
            let t = (T.0 as f32 + (mx - d.x) / d.b * (T.1 - T.0) as f32).round() as i32;
            let w = ((min as f32 + (d.y + d.h - my) / d.h * (max - min) as f32) / schritt as f32).round() as i32 * schritt;
            let p = (t.clamp(links.0 + 2, rechts.0 - 2), w.clamp(links.1, rechts.1));
            neu |= p != punkte[i];
            punkte[i] = p;
        }
    }
    let mut linie: Vec<(f32, f32)> = vec![(d.x, py(punkte[0].1))];
    linie.extend(punkte.iter().map(|p| (px(p.0), py(p.1))));
    linie.push((d.x + d.b, py(punkte[punkte.len() - 1].1)));
    ui.z.unter_kurve(&linie, d.y + d.h, s.akzent.mit(0.26));
    ui.z.vieleck(&linie, false, None, Some((s.akzent, 2.5)));
    if let Some(t) = jetzt.filter(|t| (T.0..=T.1).contains(t)) {
        ui.z.linie((px(t), d.y), (px(t), d.y + d.h), s.text.mit(0.55), 1.0);
        ui.leise(&tf!("jetzt {t} °C", "now {t} °C"), r(px(t) - 50.0, d.y - 18.0, 100.0, 16.0), 11.0, Lage::Mitte);
    }
    for p in punkte.iter() {
        ui.z.kreis(px(p.0), py(p.1), 8.0, s.akzent);
        ui.z.kreis(px(p.0), py(p.1), 4.0, s.auf_aktiv);
    }
    neu
}

impl Ui {
    /// Eintrag der Navigation: nur gewählt oder unter der Maus mit Fläche.
    fn knopf_nav(&mut self, id: u64, a: R, gewaehlt: bool) -> bool {
        let (heiss, klick) = self.eigene(id, a);
        let s = self.skin;
        let radius = s.radius.min(12.0);
        if gewaehlt {
            self.aktivflaeche(a, radius, heiss);
        } else if heiss {
            self.z.flaeche(a, radius, s.text.mit(0.13));
        }
        klick
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn uhrzeiten() {
        use super::uhrzeit;
        assert_eq!([uhrzeit("7"), uhrzeit("730"), uhrzeit("07:05"), uhrzeit("2359")], [Some(420), Some(450), Some(425), Some(1439)]);
        assert_eq!([uhrzeit("24"), uhrzeit("1260"), uhrzeit("")], [None; 3]);
    }
}

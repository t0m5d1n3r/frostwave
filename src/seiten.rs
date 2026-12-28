//! Inhalt des Fensters: Navigation, Kopf und die Seiten.

use crate::{
    anzeige,
    bericht::{self, Hardware},
    bild,
    effekte::{self, Animation, Farbe, LEDS_JE_LUEFTER},
    eingabe::{self, Dpi},
    film::{self, Film},
    geraete::{self, Umfang, Weg},
    grafik::{self, Grenzen},
    kern::{Filmstand, Kern, Koppelstand, Messung, Status, Taktstand},
    konfig::*,
    luefter::{Herkunft, MAX_UPM, MIN_PUMPE, MIN_UPM},
    ram, skins::{self, Ton, NAV, SKINS},
    sprache::{self, tf, tx, Sprache},
    steuerungen,
    ui::*,
    uebertakten::{Spielraum, Stell, STELLEN},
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
    /// Hardware-Bericht schreiben und zum Lesen öffnen
    Bericht,
    /// Bericht kopieren und das Formular auf GitHub öffnen
    BerichtSenden,
    Bild,
    /// GIF oder Bild für das Display der Tastatur wählen
    Film,
    Uebertragen,
    /// Rückfrage vor dem Entkoppeln oder vor dem Übernehmen fremder Lüfter
    Koppeln,
}

const SEITEN: [(&str, char); 8] = [("Übersicht", '\u{E80F}'), ("Kühlung", '\u{E9CA}'), ("Licht", '\u{E793}'), ("Spiele", '\u{E7FC}'), ("System", '\u{E713}'), ("Tastatur", '\u{E765}'), ("Grafikkarte", '\u{E7F4}'), ("Eingabegeräte", '\u{E962}')];
/// Namen der mitgelieferten Animationen, in der Reihenfolge von `film::eigene`
fn filmnamen() -> [&'static str; 6] {
    [tx("Warp", "Warp"), tx("Puls", "Pulse"), tx("Datenregen", "Data rain"), tx("Equalizer", "Equaliser"), tx("Wellenfeld", "Wave field"), tx("Eiskristall", "Ice crystal")]
}

const GRAFIK: usize = 6;
pub const EINGABE: usize = 7;
/// Reihenfolge in der Navigation; System steht immer ganz unten
const REIHE: [usize; 8] = [0, 1, GRAFIK, 2, 3, 5, EINGABE, 4];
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
    /// Beginn der Vorschau für das Display der Tastatur, und für Prüfbilder eine feste Zeit
    offen_seit: std::time::Instant,
    pub standzeit: Option<f32>,
    /// Animationen für das Display: die mitgelieferten, dahinter eine eigene Datei
    filme: Vec<(String, Film)>,
    filmbilder: Vec<ID2D1Bitmap>,
    film: usize,
    film_quelle: Option<std::path::PathBuf>,
    /// Lüftergruppe, zu der gerade nachgefragt wird: koppeln oder lösen
    pub koppelwahl: Option<(String, bool)>,
    /// Auf der Seite gewählt, aber noch nicht an Maus oder Tastatur übertragen: DPI und Abtastrate
    /// Am Regler gewählte, noch nicht angewendete Übertaktung
    taktwahl: Option<Taktung>,
    eingabewahl: std::collections::BTreeMap<(String, u8), eingabe::Wunsch>,
    /// Freiwillige Ergänzung zum Hardware-Bericht
    pub notiz: String,
    /// Wird erst auf der Seite System gelesen, neben der Bedienung
    pub hardware: Arc<OnceLock<Hardware>>,
    hardware_laeuft: bool,
    pub bericht: Berichtstand,
    /// Die Seite System soll zur Karte „Hardware melden“ rollen
    zum_bericht: bool,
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

/// Wie weit der Hardware-Bericht ist.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Berichtstand {
    #[default]
    Offen,
    /// Geschrieben und zum Lesen geöffnet
    Gezeigt,
    /// In der Zwischenablage, Formular geöffnet
    Kopiert,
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
            farbe: 0, farbton: None, vorschau: None, vorschau_fuer: None, hintergrund: None, standzeit: None, filme: vec![], filmbilder: vec![], film: 0, film_quelle: None, koppelwahl: None, taktwahl: None, eingabewahl: Default::default(), notiz: String::new(), hardware: Default::default(), hardware_laeuft: false, bericht: Default::default(), zum_bericht: false, offen_seit: std::time::Instant::now(), logo: None, kacheln: vec![], kachelbilder: Default::default(), kacheln_laufen: false, inhalt_hoehe: 0.0, warnung_bild: false, pixel: (0, 0),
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

    /// Legt eine Datei hinter die mitgelieferten Animationen und wählt sie aus.
    pub fn film_laden(&mut self, datei: &std::path::Path) -> Result<(), String> {
        let f = bild::filmbilder(datei, self.k.anzeige.fuellen)?;
        self.filme_bereit();
        self.filme.truncate(filmnamen().len());
        self.filme.push((datei.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()), f));
        (self.film, self.film_quelle) = (self.filme.len() - 1, Some(datei.to_path_buf()));
        Ok(())
    }
    fn filme_bereit(&mut self) {
        if !self.filme.is_empty() {
            return;
        }
        self.filme = filmnamen().iter().map(|n| n.to_string()).zip(film::eigene()).collect();
        // Zuletzt übertragen: eine mitgelieferte oder die eigene Datei von damals
        if let Some(f) = std::fs::read(self.kern.filmdatei()).ok().and_then(|d| Film::aus_daten(&d)) {
            self.film = self.filme.iter().position(|x| x.1 == f).unwrap_or_else(|| {
                self.filme.push((self.k.anzeige.film.clone(), f));
                self.filme.len() - 1
            });
        }
    }
    pub fn film_uebertragen(&mut self) {
        let Some((name, f)) = self.filme.get(self.film) else { return };
        (self.k.anzeige.film, self.k.anzeige.inhalt, self.geaendert) = (name.clone(), Inhalt::Eigene, true);
        self.kern.film_senden(f.daten());
        self.status.film = Filmstand::Laeuft(0.0);
    }

    /// Bericht und Adresse des Formulars dazu
    pub fn berichtstext(&self) -> (String, String) {
        let h = self.hardware.get_or_init(bericht::sammeln);
        let g = &self.status.geraete;
        (bericht::text(h, &self.notiz, g, &self.k.geraete, &self.status.hinweise), bericht::adresse(&self.notiz, &bericht::offene(h, g)))
    }

    pub fn koppeln(&mut self) {
        let Some((gruppe, verbinden)) = self.koppelwahl.take() else { return };
        self.kern.koppeln(gruppe, verbinden);
        self.status.kopplung = Koppelstand::Laeuft;
    }

    /// Gibt alles frei, was an die Zeichenfläche gebunden ist.
    pub fn vergessen(&mut self) {
        self.filmbilder.clear();
        (self.hintergrund, self.kacheln, self.vorschau) = (None, vec![], None);
        (self.kachelbilder, self.kacheln_laufen) = (Default::default(), false);
        (self.vorschau_fuer, self.logo) = (None, None);
    }

    /// Was es hier zu bedienen gibt; nur dafür erscheinen Seiten und Schalter.
    fn umfang(&self) -> Umfang {
        let s = &self.status;
        let mut u = Umfang::von(&s.geraete, &self.k.geraete);
        // Auf fremden Mainboards zeigt erst ein Messwert, ob sich die Temperatur wirklich lesen lässt
        u.temperatur &= s.geraete.is_empty() || s.geraete.iter().any(|g| g.id == geraete::PUMPE) || s.cpu.is_some() || self.verlauf.iter().any(|m| m.0 > 0);
        u
    }
    fn sichtbar(seite: usize, u: &Umfang) -> bool {
        match seite {
            1 | 3 => u.kuehlung(),
            2 => u.licht,
            5 => u.display,
            GRAFIK => u.grafik,
            EINGABE => u.eingabe,
            _ => true,
        }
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
            let glas = (self.k.skin != skins::EIGENER && !ui.skin.eckig()).then(|| skins::milchglas(&p, pixel.0 as usize, pixel.1 as usize, massstab, ui.skin.karte));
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
            5 => self.tastatur(ui, a),
            GRAFIK => self.grafik(ui, a),
            EINGABE => self.eingabe(ui, a),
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

    /// Läuft gerade die Vorschau für das Display der Tastatur?
    pub fn filmvorschau(&self) -> bool {
        self.seite == 5 && self.k.anzeige.steuern && self.k.anzeige.inhalt == Inhalt::Eigene
    }

    fn navigation(&mut self, ui: &mut Ui) {
        let s = ui.skin;
        let u = self.umfang();
        if !Self::sichtbar(self.seite, &u) && !self.status.geraete.is_empty() {
            self.seite_waehlen(ui, 0);
        }
        let seiten: Vec<usize> = REIHE.into_iter().filter(|&n| Self::sichtbar(n, &u) || n == self.seite).collect();
        let zeile = if seiten.len() > 5 { 42.0 } else { 46.0 };
        let hoch = (120.0 + seiten.len() as f32 * zeile).max(345.0);
        // Hinter den Einträgen etwas beruhigen, damit sie auf jedem Material lesbar bleiben
        if s.hell {
            ui.z.verlauf(r(0.0, 0.0, NAV, hoch), 0.0, &[Ton(1.0, 1.0, 1.0, 0.45), Ton(1.0, 1.0, 1.0, 0.0)], true);
        } else {
            let dicht = if self.k.skin == skins::EIGENER || s.eckig() { 0.62 } else { 0.34 };
            ui.z.verlauf(r(0.0, 0.0, NAV, hoch), 0.0, &[Ton(0.0, 0.0, 0.0, dicht), Ton(0.0, 0.0, 0.0, dicht), Ton(0.0, 0.0, 0.0, 0.0)], true);
        }
        if let Some((b, _)) = &self.logo {
            ui.z.bild(b, r(20.0, 23.0, 30.0, 30.0));
        }
        ui.titel("Frostwave", r(60.0, 20.0, NAV - 64.0, 36.0), 21.0, s.text);
        ui.z.verlauf(r(22.0, 58.0, 60.0, 3.0), 1.5, &[s.akzent, s.aktiv], false);
        let stelle = seiten.iter().position(|&n| n == self.seite).unwrap_or(0);
        ui.aktivflaeche(r(12.0, 80.0 + stelle as f32 * zeile, NAV - 24.0, zeile - 5.0), s.radius.min(12.0), false);
        for (platz, i) in seiten.into_iter().enumerate() {
            let (name, symbol) = &SEITEN[i];
            let a = r(12.0, 80.0 + platz as f32 * zeile, NAV - 24.0, zeile - 5.0);
            let gewaehlt = platz == stelle;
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
        // Die Profile betreffen nur die Kühlung
        if !self.umfang().kuehlung() {
            return;
        }
        let jetzt = PROFILE.iter().position(|p| p.0 == self.k.profil).unwrap_or(0);
        if let Some(n) = ui.auswahl("profil", r(a.x, a.y, a.b, a.h), &PROFILE.map(|p| sprache::name(p.1)), jetzt) {
            self.k.profil = PROFILE[n].0;
            self.geaendert = true;
        }
    }

    // ---- Übersicht ----

    fn uebersicht(&mut self, ui: &mut Ui, a: R, h: f32) -> f32 {
        let (s, u) = (self.status.clone(), self.umfang());
        let mut y = a.y;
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
        let mut karten = vec![
            (u.temperatur, tx("Prozessor", "Processor"), s.cpu.map_or(strich(), |t| t.to_string()), "°C", if s.cpu.is_none() { tx("gerade nicht messbar", "not available right now").into() } else if !u.kuehlung() { String::new() } else if self.k.drosselschutz { tf!("Drosselschutz ab {} °C", "Throttle guard at {} °C", self.k.drosselschutz_temperatur) } else { tx("Drosselschutz aus", "Throttle guard off").into() }),
            (u.luefter, tx("Lüfter", "Fans"), upm, tx("U/min", "rpm"), if alle.is_empty() { tx("nichts gewählt", "none selected").into() } else { tf!("Soll {} · {} Lüfter", "Target {} · {} fans", s.luefter_soll, alle.len()) }),
            (u.pumpe, tx("Wasserpumpe", "Water pump"), s.pumpe_upm.map_or(strich(), |u| u.to_string()), tx("U/min", "rpm"), if s.pumpe_upm.is_some() { tf!("Leistung {} %", "Power {} %", s.pumpe_soll) } else { tx("nicht gesteuert", "not controlled").into() }),
            (u.kuehlung(), tx("Betrieb", "Mode"), modus.0, "", modus.1),
        ];
        if let Some(g) = s.grafik.filter(|_| u.grafik) {
            karten.insert(1, (true, tx("Grafikkarte", "Graphics card"), g.werte.temperatur.map_or(strich(), |t| t.to_string()), "°C", g.werte.auslastung.map_or(String::new(), |l| tf!("Auslastung {l} %", "Load {l} %"))));
        }
        karten.retain(|k| k.0);
        y += messkarten(ui, r(a.x, y, a.b, 0.0), &karten.into_iter().map(|k| (k.1, k.2, k.3, k.4)).collect::<Vec<_>>());
        for (wer, text) in &s.hinweise {
            ui.karte(r(a.x, y, a.b, 44.0));
            ui.symbol('\u{E7BA}', r(a.x + 14.0, y, 30.0, 44.0), 16.0, ui.skin.akzent);
            ui.text(&format!("{}: {text}", sprache::name(wer)), r(a.x + 50.0, y, a.b - 66.0, 44.0), 13.5, Lage::Links);
            y += 56.0;
        }

        if !u.kuehlung() {
            let c = ui.kasten(if u.licht || u.grafik || u.eingabe { tx("Lüfter oder Pumpe fehlen?", "Fans or pump missing?") } else { tx("Hier gibt es noch nichts zu steuern", "Nothing to control here yet") }, r(a.x, y, a.b, 146.0));
            ui.absatz(tx("Frostwave zeigt nur, was es auf diesem PC steuern kann. Fehlt etwas, melde deine Hardware, damit sie eingebaut werden kann. Ist ein Gerät in der Liste nur ausgeschaltet, schalte es auf der Seite System ein.", "Frostwave only shows what it can control on this PC. If something is missing, report your hardware so that support can be added. If a device in the list is just switched off, turn it on on the System page."), r(c.x, c.y, c.b, 40.0), 13.0);
            if ui.knopf(id("zum-bericht", 0), r(c.x, c.y + 50.0, 210.0, 34.0), tx("Hardware melden …", "Report hardware …"), true) {
                self.seite_waehlen(ui, 4);
                self.zum_bericht = true;
            }
            y += 162.0;
        }

        let hoehe = (h + ui.scroll - y - 26.0 - 82.0 - 16.0).clamp(190.0, 520.0);
        let grafik: Vec<i32> = if u.grafik { self.verlauf.iter().map(|m| m.3).collect() } else { vec![] };
        let warm = u.temperatur || grafik.iter().any(|t| *t > 0);
        let breit = if warm && u.kuehlung() { (a.b - 16.0) / 2.0 } else { a.b };
        if warm {
            let c = ui.kasten(if u.temperatur { tx("Temperatur, letzte Stunde (°C)", "Temperature, last hour (°C)") } else { tx("Grafikkarte, letzte Stunde (°C)", "Graphics card, last hour (°C)") }, r(a.x, y, breit, hoehe));
            let temperatur: Vec<i32> = self.verlauf.iter().map(|m| m.0).collect();
            let mut reihen = vec![];
            if grafik.iter().any(|t| *t > 0) {
                reihen.push(("GPU", &grafik, if u.temperatur { ui.skin.leise } else { ui.skin.akzent }));
            }
            if u.temperatur {
                reihen.push(("CPU", &temperatur, ui.skin.akzent));
            }
            self.diagramm(ui, c, &reihen, 30, 90, 20);
        }
        if u.kuehlung() {
            let c = ui.kasten(tx("Drehzahl, letzte Stunde (U/min)", "Speed, last hour (rpm)"), r(a.x + a.b - breit, y, breit, hoehe));
            let luefter: Vec<i32> = self.verlauf.iter().map(|m| m.1).collect();
            let pumpe: Vec<i32> = self.verlauf.iter().map(|m| m.2).collect();
            let oben = (luefter.iter().chain(&pumpe).max().copied().unwrap_or(0) / 1000 + 1) * 1000;
            let mut reihen = vec![];
            if u.pumpe {
                reihen.push((tx("Pumpe", "Pump"), &pumpe, ui.skin.leise));
            }
            if u.luefter {
                reihen.push((tx("Lüfter", "Fans"), &luefter, ui.skin.akzent));
            }
            self.diagramm(ui, c, &reihen, 0, oben.max(2000), oben.max(2000) / 4);
        }
        if warm || u.kuehlung() {
            y += hoehe + 16.0;
        }

        if !u.licht {
            return y - 16.0;
        }
        ui.karte(r(a.x, y, a.b, 66.0));
        self.geaendert |= ui.schalter(id("licht-an", 0), r(a.x + 20.0, y + 15.0, 190.0, 36.0), tx("Beleuchtung", "Lighting"), &mut self.k.licht_an);
        if self.k.tastenkuerzel {
            ui.leise(if u.kuehlung() { tx("Strg + Alt + F5 bis F8 wechselt das Profil, F9 schaltet das Licht", "Ctrl + Alt + F5 to F8 switches the profile, F9 toggles the lights") } else { tx("Strg + Alt + F9 schaltet das Licht", "Ctrl + Alt + F9 toggles the lights") }, r(a.x + 220.0, y, a.b - 240.0, 66.0), 12.5, Lage::Rechts);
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

    /// Alle bekannten Gruppen in fester Reihenfolge, auch gerade getrennte. Daraus ergibt sich ihre Nummer. Gemerkte
    /// Gruppen zählen nur, solange ihr Controller da ist.
    fn gruppennamen(&self) -> Vec<String> {
        let da = |n: &String| self.status.geraete.is_empty() || self.status.geraete.iter().any(|g| g.gewaehlt(&self.k.geraete) && if steuerungen::kurzname(n).is_some() { n.starts_with(&format!("{}:", g.id)) } else { g.id == geraete::LIANLI });
        let mut namen: Vec<String> = self.status.gruppen.iter().map(|g| g.0.clone()).chain(self.k.gruppen.keys().filter(|n| da(n)).cloned()).collect();
        namen.sort();
        namen.dedup();
        namen
    }

    // ---- Kühlung ----

    fn kuehlung(&mut self, ui: &mut Ui, a: R) -> f32 {
        let (s, u) = (self.status.clone(), self.umfang());
        let halb = (a.b - 16.0) / 2.0;
        let namen = self.gruppennamen();
        let paar = u.luefter as u8 as f32 + u.pumpe as u8 as f32;
        let h1 = (60.0 + 44.0 * (namen.len() as f32 + u.pumpe as u8 as f32)).max(104.0 + 44.0 * paar);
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
        if u.pumpe {
            ui.text(tx("Pumpe in %", "Pump in %"), r(c.x, zy, 130.0, 34.0), 14.0, Lage::Links);
            self.geaendert |= ui.zahl("pumpe", 0, c.x + 132.0, zy, &mut self.k.pumpe_prozent, MIN_PUMPE, 100, 5);
            ui.leise(&s.pumpe_upm.map_or(tx("getrennt", "offline").into(), |u| tf!("{u} U/min", "{u} rpm")), r(c.x + 288.0, zy, c.b - 288.0, 34.0), 12.5, Lage::Rechts);
        } else if namen.is_empty() {
            ui.leise(tx("Noch keine Lüfter verbunden", "No fans connected yet"), r(c.x, zy, c.b, 34.0), 13.0, Lage::Links);
        }

        let c = ui.kasten(tx("Werte, solange ein Spiel läuft", "Values while a game is running"), r(a.x + halb + 16.0, y, halb, h1));
        if u.luefter {
            ui.text(tx("Lüfter in U/min", "Fans in rpm"), r(c.x, c.y, 130.0, 34.0), 14.0, Lage::Links);
            self.geaendert |= ui.zahl("spiel-upm", 0, c.x + 132.0, c.y, &mut self.k.spiel_luefter_upm, MIN_UPM, MAX_UPM, 50);
        }
        if u.pumpe {
            let zy = c.y + 44.0 * (paar - 1.0);
            ui.text(tx("Pumpe in %", "Pump in %"), r(c.x, zy, 130.0, 34.0), 14.0, Lage::Links);
            self.geaendert |= ui.zahl("spiel-pumpe", 0, c.x + 132.0, zy, &mut self.k.spiel_pumpe_prozent, MIN_PUMPE, 100, 5);
        }
        ui.leise(tx("Gilt im Profil Automatik. Eigene Werte je Spiel: Seite Spiele.", "Used by the Automatic profile. For values per game, see Games."), r(c.x, c.y + 44.0 * paar + 2.0, c.b, 30.0), 12.5, Lage::Links);
        y += h1 + 16.0;

        // Drosselschutz und Kurven richten sich nach der Temperatur; ohne sie bliebe jeder Schalter wirkungslos
        if u.temperatur {
            y = self.nach_temperatur(ui, r(a.x, y, a.b, 0.0), &u);
        }
        if !u.pumpe {
            return y - 16.0;
        }
        ui.karte(r(a.x, y, a.b, 66.0));
        self.geaendert |= ui.schalter(id("schutz", 0), r(a.x + 20.0, y + 15.0, a.b - 40.0, 36.0), tx("Pumpenschutz: volle Kühlung und Hinweis, wenn sich die Wasserpumpe nicht dreht", "Pump protection: full cooling and a warning if the water pump stops turning"), &mut self.k.schutz_aktiv);
        y + 66.0
    }

    /// Drosselschutz und Kühlkurven. Ergebnis: Oberkante der nächsten Karte
    fn nach_temperatur(&mut self, ui: &mut Ui, a: R, u: &Umfang) -> f32 {
        let mut y = a.y;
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
        let kb = if u.luefter && u.pumpe { (a.b - 56.0) / 2.0 } else { a.b - 40.0 };
        if u.luefter {
            self.geaendert |= kurve(ui, "kurve-l", r(a.x + 20.0, y + 54.0, kb, H - 68.0), tx("Lüfter (U/min)", "Fans (rpm)"), &mut self.k.kurve_luefter, (MIN_UPM, 2200), 50, 500, t);
        }
        if u.pumpe {
            self.geaendert |= kurve(ui, "kurve-p", r(a.x + a.b - 20.0 - kb, y + 54.0, kb, H - 68.0), tx("Pumpe (%)", "Pump (%)"), &mut self.k.kurve_pumpe, (MIN_PUMPE, 100), 5, 20, t);
        }
        y + H + 16.0
    }

    // ---- Grafikkarte ----

    fn grafik(&mut self, ui: &mut Ui, a: R) -> f32 {
        let mut y = a.y;
        let g = self.status.grafik.unwrap_or_default();
        let (w, strich) = (g.werte, || "–".to_string());
        let zahl = |z: Option<i32>| z.map_or(strich(), |z| z.to_string());
        let mut karten = vec![
            (tx("Temperatur", "Temperature"), zahl(w.temperatur), "°C", w.takt.map_or(String::new(), |t| tf!("Takt {t} MHz", "Clock {t} MHz"))),
            (tx("Auslastung", "Load"), zahl(w.auslastung), "%", w.speicher.map_or(String::new(), |(b, v)| tf!("Speicher {},{} von {} GB", "Memory {}.{} of {} GB", b / 1024, b % 1024 * 10 / 1024, (v + 512) / 1024))),
            match w.watt {
                Some(l) => (tx("Leistung", "Power"), l.to_string(), "W", g.grenzen.leistung.map_or(String::new(), |l| tf!("Vorgabe {} W", "Default {} W", l.0 / 1000))),
                None => (tx("Leistung", "Power"), zahl(w.leistung), "%", String::new()),
            },
            match w.luefter {
                Some(l) => (tx("Lüfter", "Fans"), l.to_string(), "%", w.upm.map_or(String::new(), |u| tf!("{u} U/min", "{u} rpm"))),
                None => (tx("Lüfter", "Fans"), zahl(w.upm), tx("U/min", "rpm"), if w.upm == Some(0) { tx("stehen gerade", "stopped right now").into() } else { String::new() }),
            },
        ];
        karten.retain(|k| k.1 != "–" || k.0 == tx("Temperatur", "Temperature"));
        y += messkarten(ui, r(a.x, y, a.b, 0.0), &karten);

        let name = self.status.geraete.iter().find(|g| g.id == geraete::GRAFIK).map_or(String::new(), |g| g.name.clone());
        if !self.status.geraete.iter().any(|g| g.id == geraete::GRAFIK && g.steuerbar()) {
            let c = ui.kasten(&name, r(a.x, y, a.b, 112.0));
            ui.absatz(tx("Von dieser Grafikkarte zeigt Frostwave nur Messwerte. Ihr Treiber bietet nichts an, das sich stellen ließe.", "Frostwave only shows readings for this graphics card. Its driver offers nothing that could be set."), r(c.x, c.y, c.b, 40.0), 13.0);
            return y + 112.0;
        }
        if g.grenzen.luefter > 0 {
            y = self.grafikluefter(ui, r(a.x, y, a.b, 0.0), &g.grenzen, g.soll);
        }
        if let Some((min, max)) = g.grenzen.leistung_prozent() {
            let c = ui.kasten(tx("Leistungsgrenze", "Power limit"), r(a.x, y, a.b, 146.0));
            let mut p = self.k.grafik.leistung.clamp(min, max);
            if ui.regler(id("grafik-leistung", 0), r(c.x, c.y, c.b - 330.0, 34.0), &mut p, min, max, 1) {
                (self.k.grafik.leistung, self.geaendert) = (p, true);
            }
            ui.text(&g.grenzen.milliwatt(p).filter(|_| !g.grenzen.nur_prozent).map_or(format!("{p} %"), |mw| format!("{p} % · {} W", mw / 1000)), r(c.x + c.b - 315.0, c.y, 160.0, 34.0), 14.0, Lage::Links);
            if ui.knopf(id("grafik-leistung", 1), r(c.x + c.b - 140.0, c.y, 140.0, 34.0), tx("Vorgabe (100 %)", "Default (100 %)"), self.k.grafik.leistung == 100) && self.k.grafik.leistung != 100 {
                (self.k.grafik.leistung, self.geaendert) = (100, true);
            }
            ui.absatz(tx("Weniger Leistung macht die Karte kühler und leiser und kostet oft nur wenig Tempo. Mehr als erlaubt lässt der Treiber nicht zu. Beim Beenden gilt wieder die Vorgabe.", "Less power makes the card cooler and quieter, often with little loss of speed. The driver never allows more than the card permits. The default returns when Frostwave closes."), r(c.x, c.y + 44.0, c.b, 40.0), 12.5);
            y += 162.0;
        }
        if g.grenzen.uebertaktbar() {
            y = self.uebertakten(ui, r(a.x, y, a.b, 0.0), &g.grenzen, &w);
        }
        ui.karte(r(a.x, y, a.b, 50.0));
        ui.leise(&tf!("{name} · Noch nicht an echter Hardware erprobt.", "{name} · Not yet tested on real hardware."), r(a.x + 20.0, y, a.b - 40.0, 50.0), 12.5, Lage::Links);
        y + 50.0
    }

    fn uebertakten(&mut self, ui: &mut Ui, a: R, grenzen: &Grenzen, w: &grafik::Werte) -> f32 {
        let titel = tx("Übertakten", "Overclocking");
        if !self.k.grafik.takt_verstanden {
            let c = ui.kasten(titel, r(a.x, a.y, a.b, 178.0));
            ui.absatz(tx("Zu hohe Werte lassen Bildfehler entstehen, Spiele abstürzen oder den PC einfrieren; ungespeicherte Arbeit geht dabei verloren. Mehr Takt und Spannung bedeuten mehr Hitze, können die Lebensdauer der Karte verkürzen und die Garantie kosten. Frostwave lässt nur zu, was der Treiber erlaubt, und wendet nach einem Absturz nichts von allein wieder an.", "Values that are too high cause picture errors, crash games or freeze the PC, and unsaved work is lost. Higher clocks and voltage mean more heat, can shorten the life of the card and may void its warranty. Frostwave only allows what the driver permits and never reapplies anything by itself after a crash."), r(c.x, c.y, c.b, 80.0), 13.0);
            if ui.knopf(id("takt-verstanden", 0), r(c.x, c.y + 82.0, 260.0, 34.0), tx("Verstanden, freischalten", "I understand, unlock"), true) {
                (self.k.grafik.takt_verstanden, self.geaendert, ui.nochmal) = (true, true, true);
            }
            return a.y + 194.0;
        }
        let stellen: Vec<(Stell, Spielraum)> = STELLEN.into_iter().zip(grenzen.takt).filter_map(|(s, b)| Some((s, b?))).collect();
        let zeilen = stellen.len() as f32 + grenzen.hoechstens.is_some() as u8 as f32;
        let hoch = 60.0 + 26.0 + zeilen * 44.0 + 140.0;
        let c = ui.kasten(titel, r(a.x, a.y, a.b, hoch));
        let jetzt = [w.takt.map(|t| tf!("Kern {t} MHz", "core {t} MHz")), w.speichertakt.map(|t| tf!("Speicher {t} MHz", "memory {t} MHz"))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        ui.leise(&if jetzt.is_empty() { String::new() } else { tf!("Gerade: {jetzt}", "Right now: {jetzt}") }, r(c.x, c.y - 4.0, c.b, 24.0), 12.5, Lage::Links);
        let mut y = c.y + 26.0;

        let gespeichert = self.k.grafik.takt.passend(grenzen);
        let aktiv = match &self.status.takt { Taktstand::An(t) => Some(*t), _ => None };
        let mut wahl = self.taktwahl.unwrap_or(gespeichert).passend(grenzen);
        let vorher = wahl;
        for (i, (s, b)) in stellen.iter().enumerate() {
            ui.text(s.name(), r(c.x, y, 150.0, 34.0), 14.0, Lage::Links);
            let wert = wahl.wert_mut(*s);
            ui.zahl("takt", i, c.x + 152.0, y, wert, b.min, b.max, b.schritt);
            let ende = if b.normal != 0 { format!("{wert:+} = {} {}", b.normal + *wert, b.einheit) } else { format!("{wert:+} {}", b.einheit) };
            ui.regler(id("takt-regler", i), r(c.x + 316.0, y, c.b - 316.0 - 180.0, 34.0), wert, b.min, b.max, b.schritt);
            ui.text(&ende, r(c.x + c.b - 170.0, y, 170.0, 34.0), 13.0, Lage::Rechts);
            y += 44.0;
        }
        if let Some((min, max)) = grenzen.hoechstens {
            let mut an = wahl.hoechstens > 0;
            if ui.schalter(id("takt-hoechstens", 0), r(c.x, y, 290.0, 34.0), tx("Kerntakt begrenzen", "Limit core clock"), &mut an) {
                // Etwas unter dem Höchstwert, damit der Schalter gleich etwas bewirkt
                wahl.hoechstens = if an { (max * 9 / 10 / 15 * 15).max(min) } else { 0 };
            }
            if an && wahl.hoechstens > 0 {
                ui.zahl("takt-max", 0, c.x + 316.0, y, &mut wahl.hoechstens, min, max, 15);
                ui.text("MHz", r(c.x + 474.0, y, 60.0, 34.0), 13.0, Lage::Links);
            }
            y += 44.0;
        }
        if wahl != vorher {
            (self.taktwahl, ui.nochmal) = (Some(wahl), true);
        }

        let laeuft = self.status.takt == Taktstand::Laeuft;
        let leer = wahl == Taktung::default();
        let offen = wahl != aktiv.unwrap_or_default() && !laeuft;
        if ui.knopf(id("takt-anwenden", 0), r(c.x, y, 140.0, 34.0), tx("Anwenden", "Apply"), offen) && offen {
            (self.k.grafik.takt, self.taktwahl, self.geaendert) = (wahl, None, true);
            self.kern.takten(wahl);
            self.status.takt = if leer { Taktstand::Aus } else { Taktstand::Laeuft };
        }
        let ruhe = leer && aktiv.is_none() && !laeuft;
        if ui.knopf(id("takt-anwenden", 1), r(c.x + 150.0, y, 140.0, 34.0), tx("Zurücksetzen", "Reset"), false) && !ruhe {
            (self.k.grafik.takt, self.taktwahl, self.geaendert) = (Taktung::default(), None, true);
            self.kern.takten(Taktung::default());
            self.status.takt = Taktstand::Aus;
        }
        let text: String = match &self.status.takt {
            Taktstand::Laeuft => tx("Wird angewendet …", "Applying …").into(),
            Taktstand::Fehler(e) => e.clone(),
            Taktstand::Verloren => tx("Aus: Der Treiber hat neu gestartet, oder ein anderes Programm hat die Werte geändert. Nimm im Zweifel weniger.", "Off: the driver restarted, or another program changed the values. If in doubt, use less.").into(),
            Taktstand::Gesperrt => tx("Nach einem Absturz nicht wieder angewendet. Nimm im Zweifel weniger.", "Not reapplied after a crash. If in doubt, use less.").into(),
            Taktstand::Wartet => tx("Wartet, solange ein anderes Programm für die Grafikkarte läuft.", "Waiting while another graphics card tool is running.").into(),
            _ if offen => tx("Gewählt, aber noch nicht angewendet.", "Selected, but not applied yet.").into(),
            Taktstand::An(_) => tx("Angewendet.", "Applied.").into(),
            Taktstand::Aus => tx("Die Karte läuft wie ab Werk.", "The card runs at factory settings.").into(),
        };
        let kurz = r(c.x + 304.0, y - 3.0, c.b - 304.0, 40.0);
        if text.chars().count() > 70 { ui.absatz(&text, kurz, 12.5) } else { ui.leise(&text, r(kurz.x, y, kurz.b, 34.0), 12.5, Lage::Links) }
        y += 42.0;
        self.geaendert |= ui.schalter(id("takt-start", 0), r(c.x, y, c.b, 34.0), tx("Beim Start von Frostwave wieder anwenden", "Apply again when Frostwave starts"), &mut self.k.grafik.takt_beim_start);
        let tipp = if grenzen.hoechstens.is_some() {
            tx("In kleinen Schritten erhöhen und jedes Mal im Spiel testen. Kühler und leiser: Kerntakt etwas erhöhen und zugleich begrenzen, dann braucht die Karte für denselben Takt weniger Spannung. Der Speichertakt zählt wie in MSI Afterburner. Beim Beenden gelten wieder die Werte ab Werk.", "Increase in small steps and test in a game each time. Cooler and quieter: raise the core clock a little and limit it at the same time, so the card needs less voltage for the same clock. Memory clock counts as in MSI Afterburner. Factory settings return when Frostwave closes.")
        } else {
            tx("In kleinen Schritten erhöhen und jedes Mal im Spiel testen. Beim Beenden gelten wieder die Werte ab Werk.", "Increase in small steps and test in a game each time. Factory settings return when Frostwave closes.")
        };
        ui.absatz(tipp, r(c.x, y + 42.0, c.b, 60.0), 12.5);
        a.y + hoch + 16.0
    }

    fn grafikluefter(&mut self, ui: &mut Ui, a: R, grenzen: &Grenzen, soll: Option<i32>) -> f32 {
        const ARTEN: [Luefterart; 3] = [Luefterart::Automatik, Luefterart::Fest, Luefterart::Kurve];
        let art = self.k.grafik.luefter;
        let hoch = match art { Luefterart::Automatik => 134.0, Luefterart::Fest => 178.0, Luefterart::Kurve => 400.0 };
        let c = ui.kasten(tx("Lüfter der Grafikkarte", "Graphics card fans"), r(a.x, a.y, a.b, hoch));
        let namen = [tx("Automatik der Karte", "Card automatic"), tx("Fester Wert", "Fixed value"), tx("Eigene Kurve", "Own curve")];
        if let Some(n) = ui.auswahl("grafik-luefter", r(c.x, c.y, 520.0, 36.0), &namen, ARTEN.iter().position(|x| *x == art).unwrap_or(0)) {
            (self.k.grafik.luefter, self.geaendert, ui.nochmal) = (ARTEN[n], true, true);
        }
        ui.leise(&soll.map_or(tx("Die Karte regelt selbst", "The card is in control").into(), |s| tf!("Frostwave stellt {s} %", "Frostwave sets {s} %")), r(c.x + 530.0, c.y, c.b - 530.0, 36.0), 13.0, Lage::Rechts);
        let y = c.y + 48.0;
        let (min, max) = (grenzen.prozent.0.max(20), grenzen.prozent.1.max(30));
        let schutz = tx("Ab 75 °C dreht Frostwave die Lüfter höher, ab 88 °C voll auf, auch wenn hier weniger eingestellt ist. Beim Beenden regelt wieder die Karte.", "From 75 °C Frostwave speeds the fans up, from 88 °C to full, even if less is set here. The card takes over again when Frostwave closes.");
        match art {
            Luefterart::Automatik => ui.leise(tx("Frostwave liest nur mit und ändert nichts an den Lüftern.", "Frostwave only reads and does not change the fans."), r(c.x, y, c.b, 24.0), 12.5, Lage::Links),
            Luefterart::Fest => {
                ui.text(tx("Leistung in %", "Power in %"), r(c.x, y, 130.0, 34.0), 14.0, Lage::Links);
                self.geaendert |= ui.zahl("grafik-prozent", 0, c.x + 132.0, y, &mut self.k.grafik.prozent, min, max, 5);
                ui.absatz(schutz, r(c.x, y + 42.0, c.b, 40.0), 12.5);
            }
            Luefterart::Kurve => {
                self.geaendert |= kurve(ui, "kurve-g", r(c.x, y, c.b, 248.0), tx("Lüfter (%) nach Temperatur der Karte", "Fans (%) by card temperature"), &mut self.k.grafik.kurve, (0, 100), 5, 20, self.status.grafik.and_then(|g| g.werte.temperatur));
                ui.absatz(schutz, r(c.x, y + 256.0, c.b, 40.0), 12.5);
            }
        }
        a.y + hoch + 16.0
    }

    // ---- Mäuse und Tastaturen ----

    fn eingabe(&mut self, ui: &mut Ui, a: R) -> f32 {
        let mut y = a.y;
        let liste = self.status.eingaben.clone();
        if liste.is_empty() {
            ui.karte(r(a.x, y, a.b, 62.0));
            ui.leise(tx("Geräte werden gelesen …", "Reading devices …"), r(a.x + 20.0, y, a.b - 40.0, 62.0), 13.5, Lage::Links);
            y += 78.0;
        }
        for (i, e) in liste.iter().enumerate() {
            let Some(t) = &e.teil else {
                let c = ui.kasten(&e.name, r(a.x, y, a.b, 92.0));
                ui.leise(e.hinweis.as_deref().unwrap_or(""), r(c.x, c.y, c.b, 30.0), 13.5, Lage::Links);
                y += 108.0;
                continue;
            };
            let grenzen = t.dpi.grenzen();
            let (hat_dpi, hat_hz) = (grenzen.is_some(), t.hz.len() > 1);
            let schluessel = (e.id.clone(), t.nr);
            let mut wahl = self.eingabewahl.get(&schluessel).copied().unwrap_or_default();
            // Was inzwischen so im Gerät steht, ist keine Änderung mehr
            if t.lesbar {
                wahl = wahl.ohne(&t.werte);
            }
            let stufen = wahl.stufen.or(t.werte.stufen).filter(|_| hat_dpi);
            let dpizeilen = stufen.map_or(hat_dpi as usize, |s| s.zahl + 1);
            let zeilen = (dpizeilen + hat_hz as usize + t.werte.ruhe.is_some() as usize + t.werte.warnung.is_some() as usize) as f32;
            let unten = if zeilen > 0.0 { 84.0 } else { 0.0 };
            let hoch = 92.0 + zeilen * 46.0 + unten;
            let c = ui.kasten(&e.name, r(a.x, y, a.b, hoch));
            let akku = t.werte.akku.map(|p| if t.werte.laedt { tf!("Akku {p} %, lädt", "Battery {p} %, charging") } else { tf!("Akku {p} %", "Battery {p} %") });
            ui.text(akku.as_deref().unwrap_or(tx("Kein Akkustand", "No battery level")), r(c.x, c.y, 240.0, 30.0), 14.0, Lage::Links);
            let hinweis = e.hinweis.clone().map_or(String::new(), |h| tf!("{h}. Gezeigt sind die letzten Werte.", "{h}. Showing the last known values."));
            ui.leise(&hinweis, r(c.x + 240.0, c.y, c.b - 240.0, 30.0), 12.5, Lage::Rechts);
            let mut zy = c.y + 42.0;

            if let (Some(mut s), Some((min, max))) = (stufen, grenzen) {
                let vorher = s;
                ui.text(tx("DPI-Stufen", "DPI stages"), r(c.x, zy, 120.0, 34.0), 14.0, Lage::Links);
                if let Some(n) = ui.auswahl(&format!("stufen{i}"), r(c.x + 132.0, zy, c.b - 126.0, 34.0), &["1", "2", "3", "4", "5"], s.zahl - 1) {
                    s = s.mit_zahl(n + 1, max);
                }
                zy += 46.0;
                // Eine eben erst gewählte Stufe hat hier noch keinen Platz; sie erscheint beim nächsten Bild
                for j in 0..vorher.zahl {
                    let platz = i * eingabe::STUFEN_MAX + j;
                    if j < s.zahl {
                        let n = j + 1;
                        ui.text(&tf!("Stufe {n}", "Stage {n}"), r(c.x, zy, 120.0, 34.0), 14.0, Lage::Links);
                        let mut d = s.dpi[j].clamp(min, max);
                        let mut neu = ui.zahl("stufe", platz, c.x + 132.0, zy, &mut d, min, max, 50);
                        let oben = max.min(6400);
                        let mut k = d.min(oben);
                        if ui.regler(id("stufe-regler", platz), r(c.x + 300.0, zy, c.b - 420.0, 34.0), &mut k, min, oben, 50) {
                            (d, neu) = (k, true);
                        }
                        if neu {
                            s.dpi[j] = t.dpi.passend(d);
                        }
                        let aktiv = s.aktiv == j;
                        if ui.knopf(id("stufe-aktiv", platz), r(c.x + c.b - 104.0, zy, 104.0, 34.0), if aktiv { tx("Aktiv", "Active") } else { tx("Wählen", "Select") }, aktiv) {
                            s.aktiv = j;
                        }
                    }
                    zy += 46.0;
                }
                if s != vorher {
                    (wahl.stufen, ui.nochmal) = (Some(s), true);
                }
            } else if let Some((min, max)) = grenzen {
                ui.text("DPI", r(c.x, zy, 120.0, 34.0), 14.0, Lage::Links);
                let mut d = wahl.dpi.or(t.werte.dpi).unwrap_or(t.dpi.passend(800)).clamp(min, max);
                let neu = if let Dpi::Liste(l) = &t.dpi {
                    let mut l = l.clone();
                    l.sort_unstable();
                    let namen: Vec<String> = l.iter().map(|d| d.to_string()).collect();
                    let namen: Vec<&str> = namen.iter().map(|n| n.as_str()).collect();
                    let da = wahl.dpi.or(t.werte.dpi).and_then(|d| l.iter().position(|x| *x == d)).unwrap_or(usize::MAX);
                    ui.auswahl(&format!("dpi{i}"), r(c.x + 132.0, zy, c.b - 132.0, 34.0), &namen, da).inspect(|n| d = l[*n]).is_some()
                } else {
                    let schritt = match &t.dpi { Dpi::Bereiche(b) => b.iter().map(|b| b.2).max().unwrap_or(50).max(50), _ => 50 };
                    let neu = ui.zahl("dpi", i, c.x + 132.0, zy, &mut d, min, max, schritt);
                    let oben = max.min(6400);
                    let mut k = d.min(oben);
                    let zog = oben > min && ui.regler(id("dpi-regler", i), r(c.x + 300.0, zy, c.b - 300.0, 34.0), &mut k, min, oben, schritt);
                    if zog {
                        d = k;
                    }
                    neu || zog
                };
                if neu {
                    wahl.dpi = Some(t.dpi.passend(d));
                    ui.nochmal = true;
                }
                zy += 46.0;
            }
            if hat_hz {
                ui.text(tx("Abtastrate", "Polling rate"), r(c.x, zy, 120.0, 34.0), 14.0, Lage::Links);
                let namen: Vec<String> = t.hz.iter().map(|h| format!("{h} Hz")).collect();
                let namen: Vec<&str> = namen.iter().map(|n| n.as_str()).collect();
                let da = wahl.hz.or(t.werte.hz).and_then(|h| t.hz.iter().position(|x| *x == h)).unwrap_or(usize::MAX);
                if let Some(n) = ui.auswahl(&format!("hz{i}"), r(c.x + 132.0, zy, c.b - 126.0, 34.0), &namen, da) {
                    (wahl.hz, ui.nochmal) = (Some(t.hz[n]), true);
                }
                zy += 46.0;
            }
            let mut reihe = |ui: &mut Ui, name: &str, titel: &str, einheit: &str, teiler: i32, moeglich: &[i32], jetzt: Option<i32>, wunsch: &mut Option<i32>| {
                if jetzt.is_none() {
                    return;
                }
                ui.text(titel, r(c.x, zy, 128.0, 34.0), 14.0, Lage::Links);
                let namen: Vec<String> = moeglich.iter().map(|w| format!("{} {einheit}", w / teiler)).collect();
                let namen: Vec<&str> = namen.iter().map(|n| n.as_str()).collect();
                let da = wunsch.or(jetzt).and_then(|w| moeglich.iter().position(|x| *x == w)).unwrap_or(usize::MAX);
                if let Some(n) = ui.auswahl(&format!("{name}{i}"), r(c.x + 132.0, zy, c.b - 126.0, 34.0), &namen, da) {
                    (*wunsch, ui.nochmal) = (Some(moeglich[n]), true);
                }
                zy += 46.0;
            };
            reihe(ui, "ruhe", tx("Schläft nach", "Sleeps after"), "min", 60, &eingabe::RUHEZEITEN, t.werte.ruhe, &mut wahl.ruhe);
            reihe(ui, "warnung", tx("Akkuwarnung ab", "Battery alert at"), "%", 1, &eingabe::WARNUNGEN, t.werte.warnung, &mut wahl.warnung);
            if zeilen > 0.0 {
                let etwas = wahl != Default::default();
                let (id_status, nr_status, stand) = &self.status.eingabe;
                let stand = if *id_status == e.id && *nr_status == t.nr { stand.clone() } else { Koppelstand::Ruhe };
                let laeuft = stand == Koppelstand::Laeuft;
                if ui.knopf(id("uebernehmen", i), r(c.x, zy, 150.0, 34.0), tx("Übernehmen", "Apply"), etwas && !laeuft) && etwas && !laeuft {
                    self.kern.eingabe_setzen(e.id.clone(), t.nr, wahl);
                    self.status.eingabe = (e.id.clone(), t.nr, Koppelstand::Laeuft);
                }
                let text = match stand {
                    Koppelstand::Laeuft => tx("Wird übertragen …", "Transferring …").into(),
                    Koppelstand::Fehler(e) => e,
                    _ if etwas => tx("Geändert, aber noch nicht übertragen.", "Changed, but not transferred yet.").into(),
                    Koppelstand::Fertig(_) if !t.lesbar => tx("Gesendet. Ob es angekommen ist, verrät diese Maus nicht.", "Sent. This mouse does not confirm that it arrived.").into(),
                    Koppelstand::Fertig(t) => t.into(),
                    Koppelstand::Ruhe if !t.lesbar => tx("Diese Maus verrät nicht, was gerade eingestellt ist.", "This mouse does not report its current settings.").into(),
                    Koppelstand::Ruhe => String::new(),
                };
                ui.leise(&text, r(c.x + 166.0, zy, c.b - 166.0, 34.0), 12.5, Lage::Links);
                ui.leise(eingabe::haltbarkeit(&e.id, stufen.is_some()), r(c.x, zy + 42.0, c.b, 20.0), 12.5, Lage::Links);
            }
            if wahl == Default::default() {
                self.eingabewahl.remove(&schluessel);
            } else {
                self.eingabewahl.insert(schluessel, wahl);
            }
            y += hoch + 16.0;
        }
        ui.karte(r(a.x, y, a.b, 50.0));
        ui.leise(tx("Noch nicht an echter Hardware erprobt. Frostwave ändert hier nur etwas, wenn du auf Übernehmen klickst.", "Not yet tested on real hardware. Frostwave only changes something here when you click Apply."), r(a.x + 20.0, y, a.b - 40.0, 50.0), 12.5, Lage::Links);
        y + 50.0
    }

    // ---- Licht ----

    fn ziele(&self) -> Vec<Ziel> {
        let z = |wo, name: &str, eigene, luefter, leds| Ziel { wo, name: name.into(), eigene, luefter, leds };
        if self.k.synchron {
            return vec![z(Wo::Gemeinsam, tx("Alle Geräte", "All devices"), None, self.umfang().luefterlicht, 16)];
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
        if self.k.synchron && self.umfang().luefterlicht {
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
        let (mut y, u) = (a.y, self.umfang());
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
            let mut neu = false;
            if u.luefter {
                let x = c.x + c.b - if u.pumpe { 412.0 } else { 190.0 };
                ui.leise(tx("U/min", "rpm"), r(x - 58.0, zy, 50.0, 34.0), 12.5, Lage::Rechts);
                neu |= ui.zahl("sw-upm", i, x, zy, &mut w.upm, MIN_UPM, MAX_UPM, 50);
            }
            if u.pumpe {
                ui.leise(tx("Pumpe %", "Pump %"), r(c.x + c.b - 254.0, zy, 56.0, 34.0), 12.5, Lage::Rechts);
                neu |= ui.zahl("sw-pumpe", i, c.x + c.b - 190.0, zy, &mut w.pumpe, MIN_PUMPE, 100, 5);
            }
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

    // ---- Tastatur ----

    fn tastatur(&mut self, ui: &mut Ui, a: R) -> f32 {
        let mut y = a.y;
        ui.karte(r(a.x, y, a.b, 62.0));
        self.geaendert |= ui.schalter(id("display", 0), r(a.x + 20.0, y + 13.0, 330.0, 36.0), tx("Display der Tastatur steuern", "Control the keyboard display"), &mut self.k.anzeige.steuern);
        if let Some(p) = self.status.akku {
            ui.leise(&tf!("Akku der Tastatur: {p} %", "Keyboard battery: {p} %"), r(a.x + 360.0, y, a.b - 380.0, 62.0), 13.5, Lage::Rechts);
        }
        y += 78.0;
        if !self.k.anzeige.steuern {
            ui.karte(r(a.x, y, a.b, 62.0));
            ui.leise(tx("Das Display zeigt, was in der Tastatur eingestellt ist.", "The display shows whatever is set in the keyboard."), r(a.x + 20.0, y, a.b - 40.0, 62.0), 13.5, Lage::Links);
            return y + 62.0;
        }

        let c = ui.kasten(tx("Anzeige", "Display"), r(a.x, y, a.b, 262.0));
        const INHALTE: [Inhalt; 5] = [Inhalt::Systemwerte, Inhalt::Uhr, Inhalt::Akku, Inhalt::Eigene, Inhalt::Animation];
        let namen = [tx("Systemwerte", "System values"), tx("Uhr", "Clock"), tx("Akku", "Battery"), tx("Animationen und GIFs", "Animations and GIFs"), tx("Werksanimation", "Factory animation")];
        if let Some(n) = ui.auswahl("inhalt", r(c.x, c.y, c.b + 6.0, 36.0), &namen, INHALTE.iter().position(|i| *i == self.k.anzeige.inhalt).unwrap_or(0)) {
            (self.k.anzeige.inhalt, self.geaendert) = (INHALTE[n], true);
        }
        // Sinngemäße Vorschau; die Schriften des Displays gehören der Tastatur
        let d = r(c.x + (c.b - 468.0) / 2.0, c.y + 52.0, 468.0, 144.0);
        ui.z.flaeche(d, 14.0, Ton(0.01, 0.01, 0.012, 1.0));
        ui.z.rahmen(d, 14.0, ui.skin.text.mit(0.28), 1.0);
        let deckung = 0.35 + 0.65 * self.k.anzeige.helligkeit as f32 / 100.0;
        let hell = Ton(1.0, 1.0, 1.0, deckung);
        let feld = |i: usize, n: usize| r(d.x + 16.0 + i as f32 * (d.b - 32.0) / n as f32, d.y, (d.b - 32.0) / n as f32, d.h);
        let zeigen = |ui: &mut Ui, f: R, oben: &str, unten: &str| {
            ui.farbig(oben, r(f.x, f.y + 22.0, f.b, 24.0), 15.0, Lage::Mitte, hell.mit(deckung * 0.75));
            ui.farbig(unten, r(f.x, f.y + 52.0, f.b, 58.0), 40.0, Lage::Mitte, hell);
        };
        match self.k.anzeige.inhalt {
            Inhalt::Systemwerte => {
                let werte = self.k.anzeige.werte.clone();
                for (i, &n) in werte.iter().enumerate() {
                    let wert = self.status.anzeige.iter().find(|w| w.0 == n).and_then(|w| w.1).map_or("–".into(), |w| w.to_string());
                    zeigen(ui, feld(i, werte.len()), anzeige::name(n), &format!("{wert} {}", anzeige::WERTE[n].einheit));
                }
            }
            Inhalt::Uhr => {
                let t = crate::system::ortszeit();
                let zeit = if self.k.anzeige.zwoelf_stunden { format!("{}:{:02} {}", (t[3] + 11) % 12 + 1, t[4], if t[3] < 12 { "AM" } else { "PM" }) } else { format!("{:02}:{:02}", t[3], t[4]) };
                zeigen(ui, d, &tf!("{:02}.{:02}.{}", "{1:02}/{0:02}/{2}", t[2], t[1], t[0]), &zeit);
            }
            Inhalt::Akku => zeigen(ui, d, tx("Akku", "Battery"), &self.status.akku.map_or("–".into(), |p| format!("{p} %"))),
            Inhalt::Eigene => {
                self.filme_bereit();
                let zeit = self.standzeit.unwrap_or_else(|| self.offen_seit.elapsed().as_secs_f32());
                if self.filmbilder.len() != self.filme.len() {
                    self.filmbilder = self.filme.iter().filter_map(|f| ui.z.bild_erzeugen(&f.1.vorschau(zeit), film::B, film::H)).collect();
                }
                for (bild, (_, f)) in self.filmbilder.iter().zip(&self.filme) {
                    let _ = unsafe { bild.CopyFromMemory(None, f.vorschau(zeit).as_ptr().cast(), film::B as u32 * 4) };
                }
                if let Some(b) = self.filmbilder.get(self.film) {
                    ui.z.bild(b, r(d.x + 13.0, d.y + 4.0, 442.0, 136.0));
                }
            }
            Inhalt::Animation => zeigen(ui, d, tx("Animation der Tastatur", "Keyboard animation"), &(self.k.anzeige.animation + 1).to_string()),
        }
        y += 278.0;

        let halb = (a.b - 16.0) / 2.0;
        const HOCH: f32 = 276.0;
        if self.k.anzeige.inhalt == Inhalt::Eigene {
            y = self.filmwahl(ui, r(a.x, y, a.b, 0.0)) + 16.0;
        }
        match self.k.anzeige.inhalt {
            Inhalt::Eigene => {
                let c = ui.kasten(tx("Gut zu wissen", "Good to know"), r(a.x, y, halb, HOCH));
                ui.absatz(tx("In der Tastatur ist Platz für eine Animation. Eine neue ersetzt die alte; danach läuft sie dort von selbst und kostet den PC keine Leistung. Längere GIFs werden auf 36 Bilder gekürzt, die Dauer bleibt gleich. Das Display zeigt 208 × 64 Punkte in 16 Graustufen.", "The keyboard has room for one animation. A new one replaces the old one; it then runs by itself and costs the PC nothing. Longer GIFs are reduced to 36 frames of the same total length. The display shows 208 × 64 pixels in 16 shades of grey."), r(c.x, c.y, c.b, 160.0), 13.0);
            }
            Inhalt::Systemwerte => {
                let c = ui.kasten(tx("Werte (einer oder zwei)", "Values (one or two)"), r(a.x, y, halb, HOCH));
                for n in 0..anzeige::WERTE.len() {
                    let b = (c.b + 8.0) / 2.0;
                    let k = r(c.x + (n % 2) as f32 * b, c.y + (n / 2) as f32 * 42.0, b - 8.0, 34.0);
                    let an = self.k.anzeige.werte.iter().position(|w| *w == n);
                    if ui.knopf(id("wert", n), k, anzeige::name(n), an.is_some()) {
                        let w = &mut self.k.anzeige.werte;
                        match an {
                            Some(i) if w.len() > 1 => drop(w.remove(i)),
                            Some(_) => {}
                            None => {
                                if w.len() == 2 {
                                    w.pop();
                                }
                                w.push(n);
                            }
                        }
                        (self.geaendert, ui.nochmal) = (true, true);
                    }
                }
                let fehlt = self.status.anzeige.iter().find(|(n, w)| w.is_none() && self.k.anzeige.werte.contains(n));
                let hinweis = match fehlt {
                    Some((3..=5, _)) => tx("Diesen Wert meldet die Grafikkarte nicht.", "The graphics card does not report this value."),
                    Some(_) => tx("Ein Wert ist auf diesem PC nicht messbar.", "One value cannot be measured on this PC."),
                    None => "",
                };
                ui.leise(hinweis, r(c.x, c.y + 170.0, c.b, 34.0), 12.5, Lage::Links);
            }
            Inhalt::Uhr => {
                let c = ui.kasten(tx("Uhr", "Clock"), r(a.x, y, halb, HOCH));
                if let Some(n) = ui.auswahl("stunden", r(c.x, c.y, c.b + 6.0, 34.0), &[tx("24 Stunden", "24 hours"), tx("12 Stunden", "12 hours")], self.k.anzeige.zwoelf_stunden as usize) {
                    (self.k.anzeige.zwoelf_stunden, self.geaendert) = (n == 1, true);
                }
            }
            Inhalt::Akku => {
                let c = ui.kasten(tx("Akku", "Battery"), r(a.x, y, halb, HOCH));
                ui.leise(tx("Der Ladestand wird jede Minute gelesen.", "The charge level is read every minute."), r(c.x, c.y, c.b, 34.0), 13.0, Lage::Links);
            }
            Inhalt::Animation => {
                let c = ui.kasten(tx("Animation aus der Tastatur", "Animation stored in the keyboard"), r(a.x, y, halb, HOCH));
                if let Some(n) = ui.auswahl("animation", r(c.x, c.y, c.b + 6.0, 34.0), &["1", "2", "3", "4", "5"], self.k.anzeige.animation as usize) {
                    (self.k.anzeige.animation, self.geaendert) = (n as i32, true);
                }
                ui.absatz(tx("Diese fünf stecken fest in der Tastatur und lassen sich nicht auslesen, deshalb gibt es dafür kein Vorschaubild. Mit Vorschau: „Animationen und GIFs“.", "These five are built into the keyboard and cannot be read out, so there is no preview picture for them. With preview: “Animations and GIFs”."), r(c.x, c.y + 48.0, c.b, 90.0), 12.5);
            }
        }
        let c = ui.kasten(tx("Verhalten", "Behaviour"), r(a.x + halb + 16.0, y, halb, HOCH));
        ui.text(tx("Helligkeit", "Brightness"), r(c.x, c.y, 96.0, 32.0), 14.0, Lage::Links);
        self.geaendert |= ui.regler(id("display-hell", 0), r(c.x + 100.0, c.y, c.b - 156.0, 32.0), &mut self.k.anzeige.helligkeit, 10, 100, 10);
        ui.fett(&format!("{} %", self.k.anzeige.helligkeit), r(c.x + c.b - 50.0, c.y, 50.0, 32.0), 14.0, Lage::Rechts);
        self.geaendert |= ui.schalter(id("display-weg", 0), r(c.x, c.y + 46.0, c.b, 34.0), tx("Aus, wenn du weg bist", "Off while you are away"), &mut self.k.anzeige.aus_bei_abwesenheit);
        ui.absatz(tx("Gilt für Sperre, dunklen Bildschirm und Zeitplan, wie auf der Seite System eingestellt. Ohne Frostwave zeigt das Display eine Animation.", "Applies when locked, when the screen is off and on schedule, as set on the System page. Without Frostwave the display shows an animation."), r(c.x, c.y + 88.0, c.b, 80.0), 12.5);
        y + HOCH
    }

    /// Galerie der Animationen für das Display, eigene Datei und Übertragung. Ergebnis: Unterkante
    fn filmwahl(&mut self, ui: &mut Ui, a: R) -> f32 {
        const SPALTEN: usize = 4;
        let hoch = 44.0 + 2.0 * 98.0 + 58.0;
        let c = ui.kasten(tx("Animation auswählen", "Choose an animation"), r(a.x, a.y, a.b, hoch));
        let b = (c.b + 14.0) / SPALTEN as f32;
        let kh = (b - 14.0) * film::H as f32 / film::B as f32;
        for i in 0..=self.filme.len().min(filmnamen().len() + 1) {
            let k = r(c.x + (i % SPALTEN) as f32 * b, c.y + (i / SPALTEN) as f32 * 98.0, b - 14.0, kh);
            let (heiss, klick) = ui.eigene(id("film", i), r(k.x, k.y, k.b, kh + 24.0));
            let gewaehlt = i == self.film && i < self.filme.len();
            ui.z.flaeche(k, 5.0, Ton(0.01, 0.01, 0.012, 1.0));
            if let Some(bild) = self.filmbilder.get(i) {
                ui.z.bild(bild, k.innen(2.0));
            } else {
                ui.symbol('\u{E710}', k, 20.0, ui.skin.akzent);
            }
            ui.z.rahmen(k, 5.0, if gewaehlt { ui.skin.akzent } else { ui.skin.text.mit(if heiss { 0.6 } else { 0.25 }) }, if gewaehlt { 2.5 } else { 1.0 });
            let name = self.filme.get(i).map_or_else(|| tx("GIF oder Bild laden …", "Load GIF or picture …").to_string(), |f| f.0.clone());
            let kurz = if name.chars().count() > 28 { name.chars().take(26).chain(['…']).collect() } else { name };
            let t = r(k.x, k.y + kh + 4.0, k.b, 20.0);
            if gewaehlt { ui.fett(&kurz, t, 13.0, Lage::Mitte) } else { ui.leise(&kurz, t, 13.0, Lage::Mitte) }
            if klick {
                if i < self.filme.len() { self.film = i } else { self.auftrag = Some(Auftrag::Film) }
            }
        }
        let y = c.y + 2.0 * 98.0 + 6.0;
        let laeuft = matches!(self.status.film, Filmstand::Laeuft(_));
        if let Filmstand::Laeuft(anteil) = self.status.film {
            let l = r(c.x, y + 13.0, 330.0, 8.0);
            ui.z.flaeche(l, 4.0, ui.skin.text.mit(0.15));
            ui.z.flaeche(r(l.x, l.y, (l.b * anteil).max(8.0), l.h), 4.0, ui.skin.akzent);
        } else if ui.knopf(id("senden", 0), r(c.x, y, 230.0, 34.0), tx("Auf die Tastatur übertragen …", "Transfer to keyboard …"), true) {
            self.auftrag = Some(Auftrag::Uebertragen);
        }
        let eigene = self.film >= filmnamen().len();
        if !laeuft && eigene {
            if ui.knopf(id("film-neu", 0), r(c.x + 240.0, y, 130.0, 34.0), tx("Andere Datei …", "Other file …"), false) {
                self.auftrag = Some(Auftrag::Film);
            }
            if let Some(datei) = self.film_quelle.clone() {
                if let Some(n) = ui.auswahl("film-lage", r(c.x + 380.0, y, 196.0, 34.0), &[tx("Ganz", "Whole"), tx("Füllend", "Fill")], self.k.anzeige.fuellen as usize) {
                    (self.k.anzeige.fuellen, self.geaendert, ui.nochmal) = (n == 1, true, true);
                    let _ = self.film_laden(&datei);
                }
            }
        }
        let text = match &self.status.film {
            Filmstand::Laeuft(anteil) => tf!("Übertragung läuft: {:.0} %. Bitte die Tastatur eingeschaltet lassen.", "Transferring: {:.0} %. Please keep the keyboard switched on.", anteil * 100.0),
            Filmstand::Fertig => tx("Fertig übertragen.", "Transfer complete.").into(),
            Filmstand::Fehler(e) => tf!("Nicht übertragen: {e}", "Not transferred: {e}"),
            Filmstand::Ruhe if self.k.anzeige.film.is_empty() => tx("Noch nichts übertragen", "Nothing transferred yet").into(),
            Filmstand::Ruhe => tf!("In der Tastatur: {}", "In the keyboard: {}", self.k.anzeige.film),
        };
        let links = if laeuft { 340.0 } else if !eigene { 240.0 } else { 584.0 };
        ui.leise(&text, r(c.x + links, y, c.b - links, 34.0), 12.5, Lage::Rechts);
        a.y + hoch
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
        let (mut y, u) = (a.y, self.umfang());
        const SPALTEN: usize = 6;
        let b = (a.b - 40.0 + 12.0) / SPALTEN as f32;
        let kh = (b - 12.0) * KH as f32 / KB as f32;
        let hoch = 52.0 + 2.0 * (kh + 40.0);
        let c = ui.kasten(tx("Aussehen", "Appearance"), r(a.x, y, a.b, hoch));
        for (i, (s, nummer)) in SKINS.iter().zip(skins::NUMMERN).enumerate() {
            let k = r(c.x + (i % SPALTEN) as f32 * b, c.y + (i / SPALTEN) as f32 * (kh + 40.0), b - 12.0, kh);
            let (heiss, klick) = ui.eigene(id("skin", i), r(k.x, k.y, k.b, kh + 30.0));
            if klick && self.k.skin != nummer {
                (self.k.skin, self.geaendert) = (nummer, true);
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
            let gewaehlt = nummer == self.k.skin;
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
        if self.status.geraete.iter().any(|g| g.id == geraete::LIANLI && g.gewaehlt(&self.k.geraete)) {
            y = self.funkluefter(ui, r(a.x, y, a.b, 0.0)) + 16.0;
        }
        if std::mem::take(&mut self.zum_bericht) {
            (ui.scroll, ui.nochmal) = (y - a.y - 8.0, true);
        }
        y = self.melden(ui, r(a.x, y, a.b, 0.0)) + 16.0;
        if u.licht {
            y = self.licht_aus(ui, r(a.x, y, a.b, 0.0)) + 16.0;
        }

        let c = ui.kasten(tx("Programm", "App"), r(a.x, y, a.b, 188.0));
        let tasten = match (u.kuehlung(), u.licht) {
            (true, true) => tx("Tastenkürzel: Strg + Alt + F5 bis F8 für die Profile, F9 für das Licht", "Shortcuts: Ctrl + Alt + F5 to F8 for the profiles, F9 for the lights"),
            (true, false) => tx("Tastenkürzel: Strg + Alt + F5 bis F8 für die Profile", "Shortcuts: Ctrl + Alt + F5 to F8 for the profiles"),
            _ => tx("Tastenkürzel: Strg + Alt + F9 für das Licht", "Shortcut: Ctrl + Alt + F9 for the lights"),
        };
        if u.kuehlung() || u.licht {
            self.geaendert |= ui.schalter(id("kuerzel", 0), r(c.x, c.y, c.b, 34.0), tasten, &mut self.k.tastenkuerzel);
        } else {
            ui.leise(tx("Frostwave läuft, steuert hier aber nichts.", "Frostwave is running but controls nothing here."), r(c.x, c.y, c.b, 34.0), 13.0, Lage::Links);
        }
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

    /// Wann das Licht von selbst ausgeht. Ergebnis: Unterkante
    fn licht_aus(&mut self, ui: &mut Ui, a: R) -> f32 {
        let c = ui.kasten(tx("Licht automatisch ausschalten", "Turn lights off automatically"), r(a.x, a.y, a.b, 182.0));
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
        a.y + 182.0
    }

    /// Gekoppelte und neue Funklüfter. Ergebnis: Unterkante
    fn funkluefter(&mut self, ui: &mut Ui, a: R) -> f32 {
        let (namen, laeuft) = (self.gruppennamen(), self.status.kopplung == Koppelstand::Laeuft);
        // Nummer, Adresse, Anzahl, Herkunft; ohne Herkunft gehört die Gruppe zu diesem PC
        let eigene = self.status.gruppen.iter().filter(|g| steuerungen::kurzname(&g.0).is_none()).map(|g| (namen.iter().position(|n| *n == g.0).unwrap_or(0) + 1, g.0.clone(), g.1, None));
        let zeilen: Vec<_> = eigene.chain(self.status.freie.iter().map(|f| (0, f.name.clone(), f.anzahl, Some(f.herkunft)))).collect();
        let hoch = 58.0 + 42.0 * zeilen.len() as f32 + 40.0;
        let c = ui.kasten(tx("Lian-Li-Funklüfter", "Lian Li wireless fans"), r(a.x, a.y, a.b, hoch));
        for (i, (nummer, name, anzahl, herkunft)) in zeilen.into_iter().enumerate() {
            let y = c.y + i as f32 * 42.0;
            let titel = if herkunft.is_none() { tf!("Lüftergruppe {nummer}", "Fan group {nummer}") } else { tx("Weitere Lüfter", "Other fans").into() };
            ui.symbol('\u{E9CA}', r(c.x, y, 26.0, 34.0), 15.0, if herkunft.is_none() { ui.skin.akzent } else { ui.skin.leise });
            ui.text(&titel, r(c.x + 36.0, y, 150.0, 34.0), 14.0, Lage::Links);
            let kennung = &name[name.len().saturating_sub(5)..];
            ui.leise(&if anzahl == 1 { tf!("1 Lüfter · {kennung}", "1 fan · {kennung}") } else { tf!("{anzahl} Lüfter · {kennung}", "{anzahl} fans · {kennung}") }, r(c.x + 190.0, y, 150.0, 34.0), 12.5, Lage::Links);
            let text = match herkunft {
                None => tx("Gekoppelt", "Paired"),
                Some(Herkunft::Frei) => tx("Noch nicht gekoppelt", "Not paired yet"),
                Some(Herkunft::Fremd) => tx("War mit einem anderen Controller gekoppelt", "Was paired with another controller"),
                Some(Herkunft::Belegt) => tx("Gehört zu einem anderen Controller, der gerade läuft", "Belongs to another controller that is running"),
            };
            ui.leise(text, r(c.x + 340.0, y, c.b - 340.0 - if herkunft == Some(Herkunft::Belegt) { 0.0 } else { 146.0 }, 34.0), 12.5, Lage::Rechts);
            if laeuft || herkunft == Some(Herkunft::Belegt) {
                continue;
            }
            let knopf = match herkunft {
                None => tx("Entkoppeln …", "Unpair …"),
                Some(Herkunft::Frei) => tx("Koppeln", "Pair"),
                _ => tx("Koppeln …", "Pair …"),
            };
            if ui.knopf(id("koppeln", i), r(c.x + c.b - 130.0, y, 130.0, 34.0), knopf, herkunft.is_some()) {
                self.koppelwahl = Some((name, herkunft.is_some()));
                if herkunft == Some(Herkunft::Frei) { self.koppeln() } else { self.auftrag = Some(Auftrag::Koppeln) }
            }
        }
        let text = match &self.status.kopplung {
            Koppelstand::Laeuft => tx("Verbindung wird umgestellt, das dauert ein paar Sekunden …", "Changing the connection, this takes a few seconds …"),
            Koppelstand::Fertig(t) => t,
            Koppelstand::Fehler(e) => e,
            Koppelstand::Ruhe => tx("Neue Lüfter erscheinen hier von selbst, sobald sie Strom haben.", "New fans appear here on their own once they have power."),
        };
        ui.leise(text, r(c.x, a.y + hoch - 44.0, c.b, 30.0), 12.5, Lage::Links);
        a.y + hoch
    }

    /// Zeigt von selbst, was sich noch nicht steuern lässt, und meldet es auf Wunsch. Ergebnis: Unterkante
    fn melden(&mut self, ui: &mut Ui, a: R) -> f32 {
        const Z: f32 = 32.0;
        const HOECHSTENS: usize = 8;
        if !self.hardware_laeuft && self.hardware.get().is_none() {
            self.hardware_laeuft = true;
            let (ziel, fertig) = (self.hardware.clone(), ui.z.neu_melder());
            std::thread::spawn(move || {
                ziel.get_or_init(bericht::sammeln);
                fertig();
            });
        }
        // Solange die Gerätesuche läuft, sähe alles nach „nicht steuerbar“ aus
        let offen = self.hardware.get().filter(|_| !self.status.geraete.is_empty()).map(|h| bericht::offene(h, &self.status.geraete));
        let n = offen.as_ref().map_or(0, Vec::len);
        let zeilen = if n > HOECHSTENS { HOECHSTENS + 1 } else { n.max(1) };
        let hoch = 206.0 + zeilen as f32 * Z;
        let c = ui.kasten(tx("Noch nicht steuerbar", "No control yet"), r(a.x, a.y, a.b, hoch));
        ui.absatz(tx("Frostwave liest deine Hardware selbst aus. Diese Geräte hat es gefunden, kann sie aber noch nicht steuern. Mit einem Bericht hilfst du, sie einzubauen. Du siehst ihn vorher und schickst ihn selbst ab; das Programm sendet nichts.", "Frostwave reads your hardware on its own. It has found these devices but cannot control them yet. A report helps to add them. You see it first and send it yourself; the app sends nothing."), r(c.x, c.y, c.b, 40.0), 13.0);
        let y = c.y + 48.0;
        let zeile = |i: usize| r(c.x, y + i as f32 * Z, c.b, Z);
        match &offen {
            None => ui.leise(tx("Hardware wird gelesen …", "Reading hardware …"), zeile(0), 13.5, Lage::Links),
            Some(v) if v.is_empty() => ui.leise(tx("Alles Gefundene lässt sich steuern.", "Everything found can be controlled."), zeile(0), 13.5, Lage::Links),
            Some(v) => {
                for (i, o) in v.iter().take(HOECHSTENS).enumerate() {
                    let f = zeile(i);
                    let symbol = if o.grafik { '\u{E7F4}' } else { geraete::symbol(o.art) };
                    ui.symbol(symbol, r(f.x, f.y, 26.0, f.h), 15.0, ui.skin.akzent);
                    ui.text(&o.name, r(f.x + 36.0, f.y, f.b - 240.0, f.h), 14.0, Lage::Links);
                    let art = if o.grafik { tx("Grafikkarte", "Graphics card") } else if o.art == geraete::Art::Luefter { tx("Steuerung", "Controller") } else { geraete::art_name(o.art) };
                    ui.leise(&if o.kennung.is_empty() { art.to_string() } else { format!("{art} · {}", o.kennung) }, r(f.x + f.b - 200.0, f.y, 200.0, f.h), 12.5, Lage::Rechts);
                }
                if n > HOECHSTENS {
                    ui.leise(&tf!("und {} weitere, alle im Bericht", "and {} more, all in the report", n - HOECHSTENS), r(c.x + 36.0, zeile(HOECHSTENS).y, c.b - 36.0, Z), 13.0, Lage::Links);
                }
            }
        }
        let y = y + zeilen as f32 * Z + 8.0;
        ui.text(tx("Fehlt etwas in der Liste?", "Is something missing?"), r(c.x, y, 190.0, 34.0), 14.0, Lage::Links);
        let feld = r(c.x + 196.0, y, c.b - 196.0, 34.0);
        if let Some(t) = ui.textfeld(id("notiz", 0), feld, &self.notiz, |c| !c.is_control(), 80) {
            // Eine andere Ergänzung braucht einen neuen Bericht
            (self.notiz, self.bericht) = (t.trim().into(), Berichtstand::Offen);
        }
        if self.notiz.is_empty() && !ui.tippt() {
            ui.leise(tx("freiwillig, etwa Lüfter direkt am Mainboard: Die melden ihr Modell nicht", "optional, for example fans on motherboard headers: they do not report their model"), feld, 13.0, Lage::Mitte);
        }
        let y = y + 46.0;
        let gezeigt = self.bericht != Berichtstand::Offen;
        if ui.knopf(id("bericht", 0), r(c.x, y, 180.0, 34.0), tx("1. Bericht ansehen", "1. View report"), !gezeigt) {
            self.auftrag = Some(Auftrag::Bericht);
        }
        if gezeigt && ui.knopf(id("bericht", 1), r(c.x + 190.0, y, 270.0, 34.0), tx("2. Kopieren und GitHub öffnen", "2. Copy and open GitHub"), self.bericht == Berichtstand::Gezeigt) {
            self.auftrag = Some(Auftrag::BerichtSenden);
        }
        let (links, text) = match self.bericht {
            Berichtstand::Offen => (190.0, tx("Öffnet den ganzen Bericht als Text. Gesendet wird dabei nichts.", "Opens the whole report as text. Nothing is sent.")),
            Berichtstand::Gezeigt => (470.0, tx("Änderungen im Editor vorher speichern.", "Save your changes in the editor first.")),
            Berichtstand::Kopiert => (470.0, tx("Im Formular unter „Hardware-Bericht“ Strg + V drücken.", "In the form, press Ctrl + V under “Hardware report”.")),
        };
        ui.leise(text, r(c.x + links, y, c.b - links, 34.0), 12.5, Lage::Rechts);
        a.y + hoch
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
            (self.hardware, self.hardware_laeuft) = (Default::default(), false);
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
        if heiss && !gewaehlt {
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

/// Große Werte nebeneinander: Name, Wert, Einheit, Zusatz. Ergebnis: Höhe samt Abstand, 0 ohne Karten
fn messkarten(ui: &mut Ui, a: R, karten: &[(&str, String, &str, String)]) -> f32 {
    if karten.is_empty() {
        return 0.0;
    }
    let abstand = if karten.len() > 4 { 12.0 } else { 16.0 };
    let rand = if karten.len() > 4 { 14.0 } else { 18.0 };
    let b = (a.b + abstand) / karten.len() as f32 - abstand;
    for (i, (name, wert, einheit, klein)) in karten.iter().enumerate() {
        let c = r(a.x + i as f32 * (b + abstand), a.y, b, 122.0);
        ui.karte(c);
        let innen = r(c.x + rand, c.y, c.b - 2.0 * rand + 4.0, c.h);
        ui.leise(name, r(innen.x, c.y + 14.0, innen.b, 20.0), 13.0, Lage::Links);
        if einheit.is_empty() {
            ui.titel(wert, r(innen.x, c.y + 38.0, innen.b, 44.0), 21.0, ui.skin.akzent);
        } else {
            ui.ziffern(wert, r(innen.x, c.y + 36.0, innen.b, 50.0), 40.0);
            ui.leise(einheit, r(innen.x, c.y + 52.0, innen.b, 24.0), 13.0, Lage::Rechts);
        }
        ui.leise(klein, r(innen.x, c.y + 90.0, innen.b + rand - 6.0, 20.0), 12.5, Lage::Links);
    }
    138.0
}

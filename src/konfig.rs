//! Einstellungen. Das Dateiformat ist zur ersten Version des Programms kompatibel.

use crate::{luefter::MIN_PUMPE, sprache::Sprache};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Bereich {
    #[default]
    Alles,
    Aussen,
    Mitte,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Licht {
    pub effekt: String,
    pub farben: Vec<String>,
    /// 1 (langsam) bis 5 (schnell)
    pub tempo: i32,
    pub helligkeit: i32,
    pub rueckwaerts: bool,
    /// nur Lüfter
    pub bereich: Bereich,
    /// nur ARGB-Anschlüsse
    pub leds: i32,
}

impl Default for Licht {
    fn default() -> Self {
        Licht {
            effekt: "Farbwelle".into(),
            farben: ["#FF0091", "#8C00FF", "#4B00D9", "#FFFFFF"].map(String::from).to_vec(),
            tempo: 3,
            helligkeit: 100,
            rueckwaerts: false,
            bereich: Bereich::Alles,
            leds: 60,
        }
    }
}

impl Licht {
    pub fn aus() -> Licht {
        Licht { effekt: "Aus".into(), ..Default::default() }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Gruppe {
    pub upm: i32,
    pub licht: Licht,
}

impl Default for Gruppe {
    fn default() -> Self {
        let farben = ["#E100FF", "#FF0096", "#00B4FF", "#FFFFFF"].map(String::from).to_vec();
        Gruppe { upm: 800, licht: Licht { effekt: "Runway".into(), farben, ..Default::default() } }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Inhalt {
    #[default]
    Systemwerte,
    Uhr,
    Akku,
    Animation,
    /// Selbst übertragene Animation
    Eigene,
}

/// Display der Tastatur
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Anzeige {
    pub steuern: bool,
    pub inhalt: Inhalt,
    /// Ein oder zwei Nummern aus `anzeige::WERTE`
    pub werte: Vec<usize>,
    pub zwoelf_stunden: bool,
    pub animation: i32,
    /// Name der übertragenen Animation
    pub film: String,
    /// Eigene Bilder füllend zuschneiden, statt sie ganz zu zeigen
    pub fuellen: bool,
    pub helligkeit: i32,
    /// Aus, solange auch die Beleuchtung wegen Abwesenheit aus wäre
    pub aus_bei_abwesenheit: bool,
}

impl Default for Anzeige {
    fn default() -> Self {
        Anzeige { steuern: true, inhalt: Inhalt::Systemwerte, werte: vec![0], zwoelf_stunden: false, animation: 0, film: String::new(), fuellen: false, helligkeit: 100, aus_bei_abwesenheit: true }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Luefterart {
    /// Die Karte regelt selbst; Frostwave liest nur mit
    #[default]
    Automatik,
    Fest,
    Kurve,
}

/// Übertaktung, gezählt ab der Vorgabe der Karte: 0 heißt „wie ab Werk“
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Taktung {
    pub kern: i32,
    /// MHz wie in MSI Afterburner. Der frühere Schlüssel „Speicher“ zählte bei NVIDIA doppelt und gilt nicht mehr.
    #[serde(rename = "SpeicherMhz")]
    pub speicher: i32,
    pub spannung: i32,
    pub temperatur: i32,
    /// Höchster Kerntakt in MHz; 0 = keine Grenze
    pub hoechstens: i32,
}

/// Grafikkarte. Mit den Vorgaben schreibt Frostwave nichts an die Karte.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Grafik {
    pub luefter: Luefterart,
    pub prozent: i32,
    /// Lüfterleistung in Prozent nach der Temperatur der Karte
    pub kurve: Vec<(i32, i32)>,
    /// Leistungsgrenze in Prozent der Vorgabe
    pub leistung: i32,
    /// Zuletzt angewendete Werte; ohne `takt_beim_start` gelten sie nur, bis Frostwave endet
    pub takt: Taktung,
    pub takt_beim_start: bool,
    /// Der Hinweis auf die Risiken ist bestätigt; vorher gibt es kein Übertakten
    pub takt_verstanden: bool,
}

impl Default for Grafik {
    fn default() -> Self {
        Grafik { luefter: Luefterart::Automatik, prozent: 50, kurve: vec![(45, 30), (60, 45), (72, 65), (83, 90)], leistung: 100, takt: Taktung::default(), takt_beim_start: false, takt_verstanden: false }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Profil {
    #[default]
    Automatik,
    Leise,
    Leistung,
    Manuell,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Spielwerte {
    pub upm: i32,
    pub pumpe: i32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Konfig {
    /// Nur noch aus alten Dateien: false entspricht dem Profil Manuell.
    #[serde(skip_serializing)]
    pub automatik: Option<bool>,
    pub sprache: Sprache,
    pub profil: Profil,
    pub skin: usize,
    /// Größe des eigenen Bildes, (0, 0) = keins
    pub bild_groesse: (u32, u32),
    pub bild_farben: [String; 2],
    pub bild_hell: bool,
    /// Deckkraft der Karten über dem eigenen Bild in Prozent
    pub bild_deckkraft: i32,
    /// 0 = automatisch, 1 = füllen, 2 = ganz zeigen
    pub bild_einpassung: usize,

    pub pumpe_prozent: i32,
    pub gruppen: BTreeMap<String, Gruppe>,
    pub spiel_luefter_upm: i32,
    pub spiel_pumpe_prozent: i32,
    /// Eigene Werte für einzelne Spiele, Schlüssel ist der Programmname in Kleinbuchstaben.
    pub spielwerte: BTreeMap<String, Spielwerte>,
    pub wartezeit_nach_spielende_sekunden: i32,
    pub spieleordner: Vec<String>,
    pub zusaetzliche_spiele: Vec<String>,
    pub kein_spiel: Vec<String>,

    /// Kühlkurven heben die Werte bei Wärme an, senken sie aber nie unter die eingestellten.
    pub kurve_aktiv: bool,
    pub kurve_luefter: Vec<(i32, i32)>,
    pub kurve_pumpe: Vec<(i32, i32)>,
    /// Volle Leistung, wenn die Pumpe steht
    pub schutz_aktiv: bool,
    /// Volle Leistung an der Drosselgrenze des Prozessors
    pub drosselschutz: bool,
    pub drosselschutz_temperatur: i32,
    pub drosselschutz_minuten: i32,

    pub licht_an: bool,
    pub dunkel_bei_sperre: bool,
    pub dunkel_bei_bildschirm_aus: bool,
    pub zeitplan_aktiv: bool,
    /// Minuten seit Mitternacht
    pub dunkel_von: i32,
    pub dunkel_bis: i32,
    pub tastenkuerzel: bool,

    pub mainboard: Licht,
    pub rgb: Vec<Licht>,
    pub argb: Vec<Licht>,
    pub ram: Licht,
    pub tastatur: Licht,
    pub synchron: bool,
    pub gemeinsam: Licht,
    pub versatz_ms: i32,
    /// Alle übrigen RGB-Geräte
    pub weitere: Licht,
    /// Gewählte und abgewählte Geräte; was hier fehlt, folgt der Vorgabe
    pub geraete: BTreeMap<String, bool>,
    pub anzeige: Anzeige,
    pub grafik: Grafik,
}

impl Default for Konfig {
    fn default() -> Self {
        Konfig {
            automatik: None,
            sprache: Sprache::Automatisch,
            profil: Profil::Automatik,
            skin: 0,
            bild_groesse: (0, 0),
            bild_farben: ["#5A6E8C".into(), "#C8DCF0".into()],
            bild_hell: false,
            bild_deckkraft: 70,
            bild_einpassung: 0,
            pumpe_prozent: 25,
            gruppen: BTreeMap::new(),
            spiel_luefter_upm: 1200,
            spiel_pumpe_prozent: 60,
            spielwerte: BTreeMap::new(),
            wartezeit_nach_spielende_sekunden: 15,
            spieleordner: vec![],
            zusaetzliche_spiele: vec![],
            kein_spiel: vec![],
            kurve_aktiv: true,
            kurve_luefter: vec![(40, 200), (65, 800), (80, 1200), (90, 1500)],
            kurve_pumpe: vec![(55, 5), (65, 30), (80, 60), (90, 75)],
            schutz_aktiv: true,
            drosselschutz: true,
            drosselschutz_temperatur: 90,
            drosselschutz_minuten: 5,
            licht_an: true,
            dunkel_bei_sperre: true,
            dunkel_bei_bildschirm_aus: true,
            zeitplan_aktiv: false,
            dunkel_von: 23 * 60,
            dunkel_bis: 7 * 60,
            tastenkuerzel: true,
            mainboard: Licht::default(),
            rgb: vec![Licht::default(); 2],
            argb: vec![Licht::default(); 2],
            ram: Licht { effekt: "Regenbogen".into(), ..Default::default() },
            tastatur: Licht::default(),
            synchron: true,
            gemeinsam: Licht::default(),
            versatz_ms: 0,
            weitere: Licht::default(),
            geraete: BTreeMap::new(),
            anzeige: Anzeige::default(),
            grafik: Grafik::default(),
        }
    }
}

/// Wert einer Kurve, zwischen den Punkten geradlinig.
pub fn kurvenwert(punkte: &[(i32, i32)], t: f64) -> f64 {
    let Some(&(t0, w0)) = punkte.first() else { return 0.0 };
    if t <= t0 as f64 {
        return w0 as f64;
    }
    for p in punkte.windows(2) {
        let ((a, x), (b, y)) = (p[0], p[1]);
        if t <= b as f64 {
            return x as f64 + (y - x) as f64 * (t - a as f64) / (b - a).max(1) as f64;
        }
    }
    punkte[punkte.len() - 1].1 as f64
}

impl Konfig {
    pub fn gruppe(&self, mac: &str) -> Gruppe {
        self.gruppen.get(mac).cloned().unwrap_or_default()
    }

    /// Beleuchtung, wie sie gerade gelten soll: mit eingerechnetem Synchronmodus, bei Dunkelheit alles aus.
    pub fn wirksam(&self, dunkel: bool) -> Konfig {
        let mut k = self.clone();
        if dunkel {
            k.synchron = true;
            k.gemeinsam = Licht::aus();
        }
        if k.synchron {
            let g = k.gemeinsam.clone();
            for a in &mut k.argb {
                *a = Licht { leds: a.leds, ..g.clone() };
            }
            k.rgb.iter_mut().for_each(|l| *l = g.clone());
            k.mainboard = g.clone();
            k.ram = g.clone();
            k.weitere = g.clone();
            k.tastatur = g;
        }
        k
    }

    pub fn luefter_licht(&self, mac: &str) -> Licht {
        if self.synchron { self.gemeinsam.clone() } else { self.gruppe(mac).licht }
    }

    pub fn im_zeitplan(&self, minute: i32) -> bool {
        let (von, bis) = (self.dunkel_von, self.dunkel_bis);
        self.zeitplan_aktiv && if von <= bis { (von..bis).contains(&minute) } else { minute >= von || minute < bis }
    }

    /// Bringt Angaben aus der Datei in die Grenzen, mit denen das Programm rechnet.
    fn geprueft(mut self) -> Konfig {
        if self.automatik.take() == Some(false) {
            self.profil = Profil::Manuell;
        }
        self.rgb.resize(2, Licht::default());
        self.argb.resize(2, Licht::default());
        self.pumpe_prozent = self.pumpe_prozent.clamp(MIN_PUMPE, 100);
        self.spiel_pumpe_prozent = self.spiel_pumpe_prozent.clamp(MIN_PUMPE, 100);
        self.drosselschutz_temperatur = self.drosselschutz_temperatur.clamp(75, 90);
        self.drosselschutz_minuten = self.drosselschutz_minuten.clamp(1, 30);
        self.bild_deckkraft = self.bild_deckkraft.clamp(40, 95);
        self.skin = crate::skins::gueltig(self.skin);
        self.anzeige.werte.retain(|n| *n < crate::anzeige::WERTE.len());
        self.anzeige.werte.truncate(2);
        if self.anzeige.werte.is_empty() {
            self.anzeige.werte = vec![0];
        }
        self.anzeige.helligkeit = self.anzeige.helligkeit.clamp(10, 100);
        self.anzeige.animation = self.anzeige.animation.clamp(0, crate::anzeige::ANIMATIONEN - 1);
        let vorgabe = Konfig::default();
        if self.kurve_pumpe == [(40, 20), (62, 30), (80, 60), (90, 75)] {
            // Unveränderte Vorgabe von Version 2.0; sie hätte die Pumpe nie unter 20 % gelassen
            self.kurve_pumpe = vorgabe.kurve_pumpe.clone();
        }
        self.grafik.prozent = self.grafik.prozent.clamp(20, 100);
        self.grafik.leistung = self.grafik.leistung.clamp(20, 150);
        for (kurve, standard) in [(&mut self.kurve_luefter, vorgabe.kurve_luefter), (&mut self.kurve_pumpe, vorgabe.kurve_pumpe), (&mut self.grafik.kurve, vorgabe.grafik.kurve)] {
            if kurve.len() < 2 || kurve.windows(2).any(|p| p[0].0 >= p[1].0) {
                *kurve = standard;
            }
        }
        let k = &mut self;
        let mut lichter: Vec<&mut Licht> = vec![&mut k.mainboard, &mut k.ram, &mut k.tastatur, &mut k.weitere, &mut k.gemeinsam];
        lichter.extend(k.rgb.iter_mut().chain(&mut k.argb).chain(k.gruppen.values_mut().map(|g| &mut g.licht)));
        for l in lichter {
            l.farben.resize(4, "#FFFFFF".into());
            l.tempo = l.tempo.clamp(1, 5);
            l.helligkeit = l.helligkeit.clamp(0, 100);
            l.leds = l.leds.clamp(1, 120);
        }
        self
    }

    pub fn lesen(text: &str) -> Result<Konfig, String> {
        serde_json::from_str::<Konfig>(text.trim_start_matches('\u{feff}')).map(Konfig::geprueft).map_err(|e| e.to_string())
    }

    pub fn laden(datei: &Path) -> Result<Konfig, String> {
        match fs::read_to_string(datei) {
            Ok(t) => Konfig::lesen(&t),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Konfig::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn speichern(&self, datei: &Path) -> io::Result<()> {
        let neu = datei.with_extension("json.tmp");
        fs::write(&neu, serde_json::to_string_pretty(self)?)?;
        fs::rename(neu, datei)
    }
}

//! Hält Lüfter, Pumpe und Beleuchtung auf den Sollwerten. Je ein Thread für Lüfter und Pumpe, Mainboard-LEDs,
//! RAM und Tastatur; jedes Gerät wird nur von genau einem davon angesprochen.

use crate::sprache::{self, tf, tx};
use crate::{anzeige::{self, Messgeraet}, drossel::Drosselschutz, effekte::{self, Animation}, eingabe::{self, Eingabe, Teilgeraet}, geraete::{self, Geraet, Weg}, grafik::{self, Karte}, konfig::*, lamparray::{self, LampArray}, luefter::*, openrgb::{OpenRgb, Regler, PORT}, ram::{self, Kurzweg, RamLicht}, spiele::Spielerkennung, steuerungen::Steuerung, system::*, uebertakten::{Stell, STELLEN}, usblicht::{Aura, Tastatur, SPALTEN}};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    fs,
    io::Write,
    path::PathBuf,
    sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed}, Arc, Mutex, OnceLock},
    thread::{self, sleep, JoinHandle},
    time::{Duration, Instant},
};

/// Eine Fassung der Einstellungen: wie gewählt und wie gerade wirksam.
pub struct Stand {
    pub k: Konfig,
    w: Konfig,
    nr: u64,
    pub geraete: Arc<Vec<Geraet>>,
}

impl Stand {
    /// Soll Frostwave dieses Gerät bedienen?
    fn aktiv(&self, id: &str) -> bool {
        match self.geraete.iter().find(|g| g.id == id) {
            Some(g) => g.gewaehlt(&self.k.geraete),
            // Ein ausdrücklich gewähltes Gerät darf fehlen; dann erklärt ein Hinweis, warum nichts passiert
            None => [geraete::AURA, geraete::LIANLI, geraete::AZOTH].contains(&id) && self.k.geraete.get(id) == Some(&true),
        }
    }
    fn aktive(&self, weg: Weg) -> Vec<String> {
        self.geraete.iter().filter(|g| g.weg == weg && g.gewaehlt(&self.k.geraete)).map(|g| g.id.clone()).collect()
    }
}

/// Ein Gerät kam dazu oder verschwand
static GERAETE_NEU: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Default)]
pub struct Status {
    pub spiel: Option<String>,
    /// Adresse, Anzahl der Lüfter, Drehzahlen
    pub gruppen: Vec<(String, usize, Vec<i32>)>,
    pub luefter_soll: i32,
    pub pumpe_upm: Option<i32>,
    pub pumpe_soll: i32,
    pub cpu: Option<i32>,
    pub hinweise: BTreeMap<&'static str, String>,
    pub schutz: bool,
    /// Anteil der zusätzlichen Kühlung durch den Drosselschutz, 0 bis 1, und restliche Haltezeit in Sekunden
    pub drossel: f64,
    pub drossel_rest: f64,
    pub dunkel: bool,
    pub geraete: Vec<Geraet>,
    /// Zuletzt für das Display der Tastatur gemessen: Nummer und Wert
    pub anzeige: Vec<(usize, Option<i32>)>,
    pub akku: Option<i32>,
    pub film: Filmstand,
    /// Lian-Li-Lüfter in Reichweite, die nicht zu diesem PC gehören
    pub freie: Vec<Freie>,
    pub kopplung: Koppelstand,
    pub grafik: Option<Grafikstand>,
    pub takt: Taktstand,
    pub eingaben: Vec<Eingabestand>,
    /// Letzte Änderung an einer Maus oder Tastatur: Kennung, Nummer und wie es ausging
    pub eingabe: (String, u8, Koppelstand),
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Grafikstand {
    pub werte: grafik::Werte,
    pub grenzen: grafik::Grenzen,
    /// Von Frostwave eingestellte Lüfterleistung; None = die Karte regelt selbst
    pub soll: Option<i32>,
}

/// Wie es um die Übertaktung der Grafikkarte steht
#[derive(Clone, Default, PartialEq, Debug)]
pub enum Taktstand {
    #[default]
    Aus,
    Laeuft,
    An(Taktung),
    /// Ein anderes Programm für die Grafikkarte läuft
    Wartet,
    /// Die Karte steht von allein nicht mehr auf den Werten
    Verloren,
    /// Nach einem Absturz nicht wieder angewendet
    Gesperrt,
    Fehler(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Eingabestand {
    pub id: String,
    pub name: String,
    /// None, solange das Gerät noch nie geantwortet hat
    pub teil: Option<Teilgeraet>,
    /// Warum gerade keine neuen Werte kommen
    pub hinweis: Option<String>,
}

/// Koppeln oder Entkoppeln von Funklüftern, ebenso Änderungen an Mäusen und Tastaturen
#[derive(Clone, Default, PartialEq, Debug)]
pub enum Koppelstand {
    #[default]
    Ruhe,
    Laeuft,
    Fertig(&'static str),
    Fehler(String),
}

/// Übertragung einer Animation in die Tastatur
#[derive(Clone, Default, PartialEq, Debug)]
pub enum Filmstand {
    #[default]
    Ruhe,
    Laeuft(f32),
    Fertig,
    Fehler(String),
}

/// Messwerte alle 5 Sekunden: CPU-Temperatur, Lüfter- und Pumpendrehzahl, GPU-Temperatur.
pub type Messung = (i32, i32, i32, i32);
const VERLAUF_LAENGE: usize = 720;

const LCONNECT: u32 = 1;
const ASUS_LUEFTER: u32 = 2;
const ASUS_LICHT: u32 = 4;
const KUEHLUNG: u32 = 8;
/// Kein Konflikt, sondern ein Weg zu weiteren Geräten
const OPENRGB: u32 = 16;
const GRAFIKPROGRAMM: u32 = 32;
/// Ab hier ein Bit je Hersteller von Mäusen und Tastaturen
const EINGABEPROGRAMME: u32 = 64;

pub struct Kern {
    ordner: PathBuf,
    /// Selbst gefundene Geräte und die Regler von OpenRGB
    gefunden: Mutex<(Vec<Geraet>, Vec<Regler>)>,
    stand: Mutex<Arc<Stand>>,
    nr: AtomicU64,
    status: Mutex<Status>,
    verlauf: Mutex<VecDeque<Messung>>,
    meldungen: Mutex<Vec<String>>,
    /// Wird nach jeder neuen Meldung aufgerufen
    pub melder: OnceLock<Box<dyn Fn() + Send + Sync>>,
    takt: Takt,
    ende: Ereignis,
    wecken: Ereignis,
    herstellerprogramme: AtomicU32,
    /// Zählt hoch, wenn alle Geräte neu eingerichtet werden müssen
    neustarts: AtomicU32,
    pub gesperrt: AtomicBool,
    pub bildschirm_aus: AtomicBool,
    dunkel: AtomicBool,
    /// Niemand schaut hin: PC gesperrt, Bildschirm aus oder nach Zeitplan
    abwesend: AtomicBool,
    im_spiel: AtomicBool,
    protokoll: Mutex<()>,
    /// Wartet auf die Übertragung in die Tastatur
    film: Mutex<Option<Vec<u8>>>,
    /// Gewünschte Kopplung: Adresse der Gruppe, koppeln oder lösen
    kopplung: Mutex<Option<(String, bool)>>,
    /// Gewünschte Änderung an Maus oder Tastatur: Kennung, Nummer, DPI, Abtastrate
    eingabe: Mutex<Option<(String, u8, eingabe::Wunsch)>>,
    eingabe_wecken: Ereignis,
    grafik_wecken: Ereignis,
    /// Das Fenster ist offen, also will jemand alle Werte sehen
    fenster: AtomicBool,
    /// Gewünschte Übertaktung; None = Karte läuft wie ab Werk
    taktwunsch: Mutex<Option<Taktung>>,
    /// Bis wann die Seite mit Maus und Tastatur offen ist; so lange kommen die Werte öfter
    eingabe_offen: Mutex<Option<Instant>>,
}

/// Zieldrehzahl je Gruppe und Pumpenleistung.
struct Soll {
    upm: i32,
    /// Es gelten die normalen Werte je Gruppe
    normal: bool,
    pumpe: i32,
}

const LEISE: Spielwerte = Spielwerte { upm: 600, pumpe: 25 };
const LEISTUNG: Spielwerte = Spielwerte { upm: MAX_UPM, pumpe: 100 };

fn soll(k: &Konfig, spiel: Option<&str>) -> Soll {
    let fest = |w: Spielwerte| Soll { upm: w.upm, normal: false, pumpe: w.pumpe };
    match (k.profil, spiel) {
        (Profil::Leise, _) => fest(LEISE),
        (Profil::Leistung, _) => fest(LEISTUNG),
        (Profil::Automatik, Some(s)) => fest(k.spielwerte.get(&s.to_lowercase()).copied().unwrap_or(Spielwerte { upm: k.spiel_luefter_upm, pumpe: k.spiel_pumpe_prozent })),
        _ => Soll { upm: 0, normal: true, pumpe: k.pumpe_prozent },
    }
}

/// Setzt einen Wert der Kurve stufig um, damit die Drehzahl nicht ständig nachgeregelt wird.
fn stufe(alt: &mut i32, neu: f64, schritt: i32) -> i32 {
    if (neu - *alt as f64).abs() >= schritt as f64 {
        *alt = (neu / schritt as f64).round() as i32 * schritt;
    }
    *alt
}

/// Merkt sich, wann eine Aufgabe nach einem Fehler wieder an der Reihe ist.
#[derive(Default)]
struct Versuch(Option<Instant>);

struct Regelung {
    k: Arc<Kern>,
    lian: Option<LianLi>,
    pumpe: Option<Pumpe>,
    /// Temperatur auf anderen Mainboards; innen None, wenn es dort nicht geht
    fuehler: Option<Option<Fuehler>>,
    steuerungen: Vec<Steuerung>,
    /// Drehzahl der Pumpe an einer solchen Steuerung
    fremde_pumpe: Option<i32>,
    animationen: HashMap<String, (Licht, usize, Animation, [u8; 4])>,
    /// Zuletzt in den Lüftern abgelegte Werte
    gespeichert: Option<String>,
    erkennung: Spielerkennung,
    spiel: Option<String>,
    spiel_gesehen: Instant,
    geprueft: Option<Instant>,
    cpu: Option<i32>,
    pumpe_upm: Option<i32>,
    pumpe_gesetzt: i32,
    temperatur: Option<f64>,
    kurve_luefter: i32,
    kurve_pumpe: i32,
    drossel: Drosselschutz,
    gemessen: Option<Instant>,
    steht: u32,
    schutz: bool,
    /// Mehr als der Wert, bei dem die Pumpe stehen blieb; gilt, bis ihre Einstellungen sich ändern
    pumpe_mindest: i32,
    mindest_fuer: (i32, i32),
}

impl Kern {
    pub fn neu(ordner: PathBuf) -> Arc<Kern> {
        let geladen = Konfig::laden(&ordner.join("config.json"));
        let k = geladen.clone().unwrap_or_default();
        sprache::setzen(k.sprache);
        let kern = Arc::new(Kern {
            stand: Mutex::new(Arc::new(Stand { w: k.wirksam(!k.licht_an), k, nr: 0, geraete: Default::default() })),
            gefunden: Default::default(),
            ordner,
            nr: AtomicU64::new(0),
            status: Default::default(),
            verlauf: Default::default(),
            meldungen: Default::default(),
            melder: OnceLock::new(),
            takt: Takt::neu(),
            ende: Ereignis::neu(true),
            wecken: Ereignis::neu(false),
            herstellerprogramme: AtomicU32::new(0),
            neustarts: AtomicU32::new(0),
            gesperrt: AtomicBool::new(false),
            bildschirm_aus: AtomicBool::new(false),
            dunkel: AtomicBool::new(false),
            abwesend: AtomicBool::new(false),
            im_spiel: AtomicBool::new(false),
            protokoll: Mutex::new(()),
            film: Default::default(),
            kopplung: Default::default(),
            eingabe: Default::default(),
            eingabe_wecken: Ereignis::neu(false),
            grafik_wecken: Ereignis::neu(false),
            fenster: AtomicBool::new(false),
            taktwunsch: Default::default(),
            eingabe_offen: Default::default(),
        });
        if let Err(e) = geladen {
            // Die unlesbare Datei aufheben, statt sie beim nächsten Speichern zu überschreiben
            let _ = fs::copy(kern.ordner.join("config.json"), kern.ordner.join("config-unlesbar.json"));
            kern.log(&tf!("FEHLER Einstellungen nicht lesbar, es gelten die Vorgaben: {e}", "ERROR Settings unreadable, using defaults: {e}"));
        }
        kern
    }

    pub fn stand(&self) -> Arc<Stand> {
        self.stand.lock().unwrap().clone()
    }
    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
    pub fn verlauf(&self) -> Vec<Messung> {
        self.verlauf.lock().unwrap().iter().copied().collect()
    }
    pub fn takt(&self) -> &Takt {
        &self.takt
    }
    pub fn meldungen_holen(&self) -> Vec<String> {
        std::mem::take(&mut self.meldungen.lock().unwrap())
    }
    /// Aufbereitete Kopie des eigenen Bildes.
    pub fn bilddatei(&self) -> PathBuf {
        self.ordner.join("eigenes-bild.jpg")
    }
    /// Die zuletzt in die Tastatur übertragene Animation.
    pub fn filmdatei(&self) -> PathBuf {
        self.ordner.join("display.film")
    }
    pub fn film_senden(&self, daten: Vec<u8>) {
        self.status.lock().unwrap().film = Filmstand::Laeuft(0.0);
        *self.film.lock().unwrap() = Some(daten);
    }
    /// Koppelt eine Gruppe von Funklüftern mit diesem PC oder löst sie davon.
    pub fn koppeln(&self, gruppe: String, verbinden: bool) {
        self.status.lock().unwrap().kopplung = Koppelstand::Laeuft;
        *self.kopplung.lock().unwrap() = Some((gruppe, verbinden));
        self.wecken.setzen();
    }
    /// Stellt DPI und Abtastrate einer Maus oder Tastatur ein.
    pub fn eingabe_setzen(&self, id: String, nr: u8, wunsch: eingabe::Wunsch) {
        self.status.lock().unwrap().eingabe = (id.clone(), nr, Koppelstand::Laeuft);
        *self.eingabe.lock().unwrap() = Some((id, nr, wunsch));
        self.eingabe_wecken.setzen();
    }
    /// Übertaktet die Grafikkarte; mit den Vorgaben läuft sie wieder wie ab Werk.
    pub fn takten(&self, t: Taktung) {
        self.takt_sperren(false);
        let an = t != Taktung::default();
        *self.taktwunsch.lock().unwrap() = an.then_some(t);
        self.status.lock().unwrap().takt = if an { Taktstand::Laeuft } else { Taktstand::Aus };
    }
    fn sperrdatei(&self) -> PathBuf {
        self.ordner.join("uebertakten-gesperrt.txt")
    }
    fn takt_gesperrt(&self) -> bool {
        self.sperrdatei().exists()
    }
    fn takt_sperren(&self, ja: bool) {
        drop(if ja { fs::write(self.sperrdatei(), "") } else { fs::remove_file(self.sperrdatei()) });
    }
    pub fn fenster_offen(&self, ja: bool) {
        self.fenster.store(ja, Relaxed);
        self.grafik_wecken.setzen();
    }
    /// Die Seite mit Maus und Tastatur ist gerade zu sehen.
    pub fn eingabe_ansehen(&self) {
        let neu = self.eingabe_offen.lock().unwrap().replace(Instant::now() + Duration::from_secs(3)).is_none_or(|t| t < Instant::now());
        if neu {
            self.eingabe_wecken.setzen();
        }
    }
    /// Eine Datei im Ordner der Einstellungen.
    pub fn datei(&self, name: &str) -> PathBuf {
        self.ordner.join(name)
    }
    pub fn logdatei(&self) -> PathBuf {
        self.ordner.join("protokoll.txt")
    }

    /// Neue Einstellungen sofort anwenden.
    pub fn uebernehmen(&self, k: Konfig) {
        self.anwenden(Some(k));
        self.wecken.setzen();
    }

    pub fn speichern(&self) -> Ergebnis<()> {
        self.stand().k.speichern(&self.ordner.join("config.json")).map_err(|e| tf!("Die Einstellungen ließen sich nicht speichern: {e}", "The settings could not be saved: {e}"))
    }

    fn anwenden(&self, neu: Option<Konfig>) {
        let mut stand = self.stand.lock().unwrap();
        let k = neu.unwrap_or_else(|| stand.k.clone());
        let zeit = ortszeit();
        let abwesend = k.dunkel_bei_sperre && self.gesperrt.load(Relaxed)
            || k.dunkel_bei_bildschirm_aus && self.bildschirm_aus.load(Relaxed)
            || k.im_zeitplan(zeit[3] as i32 * 60 + zeit[4] as i32);
        self.abwesend.store(abwesend, Relaxed);
        let dunkel = !k.licht_an || abwesend;
        self.dunkel.store(dunkel, Relaxed);
        let w = k.wirksam(dunkel);
        let geraete = {
            let g = self.gefunden.lock().unwrap();
            geraete::vereinen(&g.0, &g.1)
        };
        let geraete = if geraete == *stand.geraete { stand.geraete.clone() } else { Arc::new(geraete) };
        if w == stand.w && k == stand.k && geraete == stand.geraete {
            return;
        }
        // Die Lichtthreads richten nur dann neu ein, wenn sich an der Beleuchtung etwas geändert hat
        let licht = |k: &Konfig| (k.synchron, k.versatz_ms, k.mainboard.clone(), k.rgb.clone(), k.argb.clone(), k.ram.clone(), k.tastatur.clone(), k.weitere.clone(), k.geraete.clone());
        let nr = stand.nr + (licht(&w) != licht(&stand.w) || geraete != stand.geraete) as u64;
        *stand = Arc::new(Stand { k, w, nr, geraete });
        self.nr.store(nr, Relaxed);
    }

    /// Bildschirm, Sperre oder Energiezustand haben sich geändert.
    pub fn lage_geaendert(&self) {
        self.wecken.setzen();
    }

    /// Sieht nach, welche Geräte angeschlossen sind.
    fn umsehen(&self) {
        let neu = geraete::suchen(false);
        let mut g = self.gefunden.lock().unwrap();
        if g.0 != neu {
            self.log(&geraete::liste(&neu));
            g.0 = neu;
        }
        drop(g);
        self.anwenden(None);
    }

    fn openrgb_melden(&self, regler: Vec<Regler>) {
        let mut g = self.gefunden.lock().unwrap();
        if g.1 != regler {
            self.log(&tf!("OpenRGB: {} Geräte", "OpenRGB: {} devices", regler.len()));
            g.1 = regler;
            drop(g);
            self.anwenden(None);
        }
    }

    pub fn neu_suchen(&self) {
        GERAETE_NEU.store(true, Relaxed);
        self.wecken.setzen();
    }

    /// Das Gerät ist abgewählt oder fehlt, also gibt es dazu nichts mehr zu melden.
    fn hinweis_weg(&self, wer: &str) {
        self.status.lock().unwrap().hinweise.remove(wer);
    }

    /// Nach dem Energiesparmodus sind Geräte neu verbunden und der Chip evtl. zurückgesetzt.
    pub fn nach_standby(&self) {
        self.neustarts.fetch_add(1, Relaxed);
        self.wecken.setzen();
    }

    pub fn start(self: &Arc<Kern>) -> Vec<JoinHandle<()>> {
        self.log(&tf!("Gestartet (Version {})", "Started (version {})", env!("CARGO_PKG_VERSION")));
        self.herstellerprogramme_suchen();
        self.anwenden(None);
        grafik::notfall_einrichten();
        geraetewechsel_melden(|| GERAETE_NEU.store(true, Relaxed));
        let faden = |name: &str, f: fn(Arc<Kern>)| {
            let k = self.clone();
            thread::Builder::new().name(name.into()).stack_size(1024 * 1024).spawn(move || f(k)).expect("Thread")
        };
        vec![faden("Regelung", regelung), faden("Mainboard", board_schleife), faden("RAM", ram_schleife), faden("Tastatur", tastatur_schleife), faden("RGB-Geräte", lampen_schleife), faden("OpenRGB", openrgb_schleife), faden("Grafikkarte", grafik_schleife), faden("Eingabegeräte", eingabe_schleife)]
    }

    /// Beendet die Überwachung; danach gelten wieder die normalen Werte.
    pub fn stopp(&self, faeden: Vec<JoinHandle<()>>) {
        self.ende.setzen();
        faeden.into_iter().for_each(|f| drop(f.join()));
        self.log(tx("Beendet", "Stopped"));
    }

    fn herstellerprogramme_suchen(&self) {
        let mut gefunden = 0;
        prozesse(|name, _| {
            gefunden |= eingabe::programm_bit(name, EINGABEPROGRAMME) | match name {
                "L-Connect-Service.exe" => LCONNECT,
                "AsusFanControlService.exe" | "AISuite3.exe" | "DipAwayMode.exe" => ASUS_LUEFTER,
                "LightingService.exe" => ASUS_LICHT,
                "NZXT CAM.exe" | "iCUE.exe" => KUEHLUNG,
                "OpenRGB.exe" => OPENRGB,
                "MSIAfterburner.exe" | "FanControl.exe" | "PrecisionX_x64.exe" | "GPUTweakIII.exe" => GRAFIKPROGRAMM,
                _ => 0,
            }
        });
        self.herstellerprogramme.store(gefunden, Relaxed);
    }

    /// Führt eine Aufgabe aus, solange kein Herstellerdienst dieselbe Hardware bedient. Gleichzeitige Zugriffe
    /// könnten sich in die Quere kommen. Nach Fehlern folgt der nächste Versuch in 5 Sekunden.
    fn versuchen(&self, wer: &'static str, konflikt: u32, v: &mut Versuch, aufgabe: impl FnOnce() -> Ergebnis<()>) -> bool {
        if v.0.is_some_and(|t| t > Instant::now()) {
            return false;
        }
        let ergebnis = if self.herstellerprogramme.load(Relaxed) & konflikt != 0 {
            Err(tf!("wartet, solange {} läuft", "waiting while {} is running", match konflikt {
                LCONNECT => "L-Connect",
                ASUS_LUEFTER => tx("die ASUS-Lüftersteuerung", "the ASUS fan control"),
                KUEHLUNG => "NZXT CAM / iCUE",
                GRAFIKPROGRAMM => tx("ein anderes Programm für die Grafikkarte", "another graphics card tool"),
                _ => tx("der ASUS-Lichtdienst", "the ASUS lighting service"),
            }))
        } else {
            aufgabe()
        };
        let Err(e) = ergebnis else {
            v.0 = None;
            if self.status.lock().unwrap().hinweise.remove(wer).is_some() {
                self.log(&tf!("{}: wieder in Ordnung", "{}: working again", sprache::name(wer)));
            }
            return true;
        };
        v.0 = Some(Instant::now() + Duration::from_secs(5));
        let alt = self.status.lock().unwrap().hinweise.insert(wer, e.clone());
        if alt.as_ref() != Some(&e) {
            self.log(&format!("{} {}: {e}", if e.starts_with(tx("wartet", "waiting")) { tx("Hinweis", "Note") } else { tx("FEHLER", "ERROR") }, sprache::name(wer)));
        }
        false
    }

    fn melden(&self, text: &str) {
        self.log(text);
        self.meldungen.lock().unwrap().push(text.into());
        if let Some(f) = self.melder.get() {
            f();
        }
    }

    pub fn log(&self, text: &str) {
        let _einer = self.protokoll.lock().unwrap();
        let datei = self.logdatei();
        if fs::metadata(&datei).is_ok_and(|m| m.len() > 500_000) {
            let _ = fs::rename(&datei, datei.with_extension("alt.txt"));
        }
        let t = ortszeit();
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(datei) {
            let _ = writeln!(f, "{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {text}\r", t[0], t[1], t[2], t[3], t[4], t[5]);
        }
    }

    // Im Gerät dauerhaft gespeichert wird nur bei einer Änderung, nicht bei jedem Start: das schont dessen Speicher.
    fn einmalig(&self, geraet: &str, licht: &impl serde::Serialize, tun: impl FnOnce(bool) -> Ergebnis<()>) -> Ergebnis<()> {
        let datei = self.ordner.join(format!("gespeichert-{geraet}.txt"));
        let soll = serde_json::to_string(licht).unwrap_or_default();
        // Dunkelheit ist nur vorübergehend und gehört nicht in den Speicher der Geräte
        let neu = !self.dunkel.load(Relaxed) && fs::read_to_string(&datei).ok().as_ref() != Some(&soll);
        tun(neu)?;
        if neu {
            let _ = fs::write(datei, soll);
        }
        Ok(())
    }

    /// Zeigt laufend das jeweils aktuelle Bild, bis sich die Beleuchtung ändert. Kommt das Gerät nicht mit, fallen
    /// Bilder aus, der Takt bleibt. Mindestens zweimal je Sekunde kommt ein Aufruf ohne Bild, für alles Übrige.
    fn mitspielen(&self, wer: &str, s: &Stand, konflikt: u32, licht: &Licht, leds: usize, ms: f64, mut zeigen: impl FnMut(Option<&[u8]>) -> Ergebnis<()>) -> Ergebnis<()> {
        let wecker = Wecker::neu();
        let grund = effekte::streifen(licht, leds, true);
        let neustart = self.neustarts.load(Relaxed);
        let mut gezaehlt = Some((Instant::now(), 0));
        loop {
            // Im Spiel höchstens 10 Bilder je Sekunde, damit dem Spiel möglichst wenig Rechenzeit fehlt
            let spiel = self.im_spiel.load(Relaxed);
            let a = grund.abgetastet(if spiel { 100.0 } else { ms }, effekte::finden(&licht.effekt).weich);
            let mut vorher = usize::MAX;
            while spiel == self.im_spiel.load(Relaxed) {
                if self.nr.load(Relaxed) != s.nr || self.neustarts.load(Relaxed) != neustart || self.herstellerprogramme.load(Relaxed) & konflikt != 0 {
                    return Ok(());
                }
                let (n, bis) = self.takt.bild(a.bilder, a.ms, s.w.versatz_ms as f64);
                if n != vorher {
                    zeigen(Some(a.bild(n)))?;
                    vorher = n;
                    if let Some((seit, bilder)) = &mut gezaehlt {
                        *bilder += 1;
                        if *bilder == 100 {
                            self.log(&tf!("{}: {:.0} Bilder je Sekunde", "{}: {:.0} frames per second", sprache::name(wer), 99.0 / seit.elapsed().as_secs_f64()));
                            gezaehlt = None;
                        }
                    }
                }
                zeigen(None)?;
                let warten = if a.bilder == 1 { 500.0 } else { self.takt.bild(a.bilder, a.ms, s.w.versatz_ms as f64).1.min(bis).clamp(1.0, 500.0) };
                if self.ende.warten(0) || wecker.warten(&self.ende, (warten * 1000.0) as u64) {
                    return Ok(());
                }
            }
        }
    }
}

// ---- Lüfter, Pumpe, Spielerkennung ----

fn regelung(k: Arc<Kern>) {
    let mut r = Regelung {
        lian: None, pumpe: None, fuehler: None, steuerungen: vec![], fremde_pumpe: None, animationen: HashMap::new(), gespeichert: None, erkennung: Default::default(), spiel: None,
        spiel_gesehen: Instant::now(), geprueft: None, cpu: None, pumpe_upm: None, pumpe_gesetzt: 0, temperatur: None,
        kurve_luefter: 0, kurve_pumpe: 0, drossel: Default::default(), gemessen: None, steht: 0, schutz: false, pumpe_mindest: MIN_PUMPE, mindest_fuer: (0, 0), k: k.clone(),
    };
    let mut v: [Versuch; 3] = Default::default();
    let mut neustarts = 0;
    let mut runde = 0u32;
    GERAETE_NEU.store(true, Relaxed);
    loop {
        if neustarts != k.neustarts.load(Relaxed) {
            neustarts = k.neustarts.load(Relaxed);
            (r.lian, r.pumpe, r.fuehler, r.steuerungen, v) = (None, None, None, vec![], Default::default());
        }
        if GERAETE_NEU.swap(false, Relaxed) { k.umsehen() } else { k.anwenden(None) }
        r.durchlauf(&mut v);
        if runde % 5 == 0 {
            let s = k.status.lock().unwrap();
            let alle: Vec<i32> = s.gruppen.iter().flat_map(|g| g.2.iter().copied()).collect();
            let messung = (s.cpu.unwrap_or(0), alle.iter().sum::<i32>() / alle.len().max(1) as i32, s.pumpe_upm.unwrap_or(0), s.grafik.and_then(|g| g.werte.temperatur).unwrap_or(0));
            drop(s);
            let mut v = k.verlauf.lock().unwrap();
            if v.len() == VERLAUF_LAENGE {
                v.pop_front();
            }
            v.push_back(messung);
        }
        runde += 1;
        if Ereignis::eines(&[&k.ende, &k.wecken], 1000) == Some(0) {
            break;
        }
    }

    // Ohne das Programm sollen die normalen Werte gelten
    (r.spiel, r.schutz, r.temperatur) = (None, false, None);
    let stand = k.stand();
    r.steuerungen.iter_mut().for_each(verlassen);
    let mut normal = stand.k.clone();
    (normal.profil, normal.schutz_aktiv, normal.drosselschutz) = (Profil::Manuell, false, false);
    // Ohne das Programm bemerkt niemand eine stehende Pumpe
    normal.pumpe_prozent = normal.pumpe_prozent.max(20);
    for i in 0..5 {
        // Funk kann einzelne Pakete verlieren
        let fertig = !stand.aktiv(geraete::LIANLI) || r.luefter(&normal).unwrap_or(true);
        if i == 0 && stand.aktiv(geraete::PUMPE) {
            let _ = r.pumpe_setzen(&normal);
        }
        if fertig {
            break;
        }
        sleep(Duration::from_millis(500));
    }
}

/// Werte für die Zeit ohne Frostwave: Dann regelt niemand nach, also lieber etwas mehr Kühlung.
fn verlassen(s: &mut Steuerung) {
    let kanaele: Vec<(String, i32)> = s.kanaele().map(|c| (c.id.clone(), c.prozent.max(if c.pumpe { 70 } else { 50 }))).collect();
    for (id, prozent) in kanaele {
        let _ = s.setzen(&id, prozent);
    }
}

impl Regelung {
    fn durchlauf(&mut self, [vl, vp, vs]: &mut [Versuch; 3]) {
        let kern = self.k.clone();
        let stand = kern.stand();
        let k = &stand.k;
        self.spiel_pruefen(k);
        if stand.aktiv(geraete::PUMPE) {
            if !kern.versuchen("Pumpe", ASUS_LUEFTER, vp, || self.pumpe_setzen(k)) {
                (self.pumpe, self.pumpe_upm, self.cpu) = (None, None, None);
            }
        } else {
            kern.hinweis_weg("Pumpe");
            if let Some(p) = self.pumpe.take() {
                let _ = p.setzen(k.pumpe_prozent.max(20));
            }
            (self.cpu, self.pumpe_upm) = (self.temperatur_messen(&stand), self.fremde_pumpe);
            self.waerme(k);
            self.pumpe_gesetzt = if self.fremde_pumpe.is_some() { self.pumpenziel(k) } else { 0 };
        }
        if !stand.aktiv(geraete::LIANLI) {
            self.lian = None;
            kern.hinweis_weg("Lüfter");
        } else if !kern.versuchen("Lüfter", LCONNECT, vl, || self.luefter(k).map(|_| ())) {
            self.lian = None;
        }
        self.koppeln();
        let gewaehlt = stand.aktive(Weg::Steuerung);
        self.steuerungen.retain_mut(|s| {
            let bleibt = gewaehlt.iter().any(|id| id == s.kennung());
            if !bleibt {
                verlassen(s);
            }
            bleibt
        });
        if gewaehlt.is_empty() {
            self.fremde_pumpe = None;
            kern.hinweis_weg("Lüftersteuerung");
        } else if !kern.versuchen("Lüftersteuerung", KUEHLUNG, vs, || self.steuerungen_bedienen(k, &gewaehlt)) {
            (self.steuerungen, self.fremde_pumpe) = (vec![], None);
        }
        let mut s = kern.status.lock().unwrap();
        s.spiel = self.spiel.clone();
        s.gruppen = self.lian.iter().flat_map(|l| l.gruppen().map(|(n, g)| (n.clone(), g.anzahl, g.upm.clone()))).collect();
        s.gruppen.extend(self.steuerungen.iter().flat_map(|x| x.kanaele().filter(|c| !c.pumpe).map(|c| (c.id.clone(), 1, c.upm.into_iter().collect()))));
        s.freie = self.lian.iter().flat_map(|l| l.freie()).collect();
        if s.freie.iter().any(|f| f.herkunft == Herkunft::Frei) {
            s.hinweise.insert("Neue Lüfter", tx("gefunden, aber noch nicht gekoppelt. Das geht auf der Seite System unter Lian-Li-Funklüfter.", "found but not paired yet. You can do that on the System page under Lian Li wireless fans.").into());
        } else {
            s.hinweise.remove("Neue Lüfter");
        }
        s.geraete = stand.geraete.to_vec();
        (s.pumpe_upm, s.cpu, s.pumpe_soll, s.schutz) = (self.pumpe_upm, self.cpu, self.pumpe_gesetzt, self.schutz);
        s.dunkel = kern.dunkel.load(Relaxed);
        let ziel = soll(k, self.spiel.as_deref());
        (s.drossel, s.drossel_rest) = (self.drossel.anteil, self.drossel.rest);
        s.luefter_soll = self.luefterziel(if ziel.normal { k.gruppen.values().map(|g| g.upm).max().unwrap_or(800) } else { ziel.upm });
    }

    fn koppeln(&mut self) {
        let Some((gruppe, verbinden)) = self.k.kopplung.lock().unwrap().take() else { return };
        let ergebnis = match &mut self.lian {
            Some(l) => l.koppeln(&gruppe, verbinden),
            None => Err(tx("Der Lian-Li-Controller ist gerade nicht erreichbar", "The Lian Li controller is not available right now").into()),
        };
        let stand = match ergebnis {
            Ok(()) => {
                let text = if verbinden { tx("Gekoppelt. Drehzahl und Licht stellt Frostwave jetzt ein.", "Paired. Frostwave is now setting speed and lighting.") } else { tx("Entkoppelt.", "Unpaired.") };
                self.k.log(&tf!("Lüfter {gruppe}: {text}", "Fans {gruppe}: {text}"));
                Koppelstand::Fertig(text)
            }
            Err(e) => {
                self.k.log(&tf!("FEHLER Lüfter {gruppe} koppeln: {e}", "ERROR pairing fans {gruppe}: {e}"));
                Koppelstand::Fehler(e)
            }
        };
        self.k.status.lock().unwrap().kopplung = stand;
    }

    fn spiel_pruefen(&mut self, k: &Konfig) {
        if self.geprueft.is_some_and(|t| t.elapsed() < Duration::from_millis(2900)) {
            return;
        }
        self.geprueft = Some(Instant::now());
        self.k.herstellerprogramme_suchen();
        if let Some(gefunden) = self.erkennung.laufendes(k) {
            self.spiel_gesehen = Instant::now();
            if self.spiel.as_ref() != Some(&gefunden) {
                let w = soll(k, Some(&gefunden));
                let text = if w.normal { tx("das Profil Manuell bleibt", "the Manual profile stays").into() } else { tf!("{} U/min, Pumpe {} %", "{} rpm, pump {} %", w.upm, w.pumpe) };
                self.k.log(&tf!("Spiel erkannt: {gefunden} -> {text}", "Game detected: {gefunden} -> {text}"));
            }
            self.spiel = Some(gefunden);
        } else if self.spiel.is_some() && self.spiel_gesehen.elapsed() >= Duration::from_secs(k.wartezeit_nach_spielende_sekunden.max(0) as u64) {
            self.k.log(&tf!("Spiel beendet: {} -> normale Werte", "Game closed: {} -> normal values", self.spiel.take().unwrap_or_default()));
        }
        self.k.im_spiel.store(self.spiel.is_some(), Relaxed);
    }

    fn pumpe_setzen(&mut self, k: &Konfig) -> Ergebnis<()> {
        if self.pumpe.is_none() {
            self.pumpe = Some(Pumpe::neu()?);
        }
        let p = self.pumpe.as_ref().unwrap();
        let cpu = p.cpu()?;
        self.cpu = (1..=120).contains(&cpu).then_some(cpu);
        self.pumpe_upm = Some(p.upm()?);
        self.waerme(k);
        let ziel = self.pumpenziel(k);
        if self.pumpe.as_ref().unwrap().setzen(ziel)? {
            self.k.log(&tf!("Pumpe: {ziel} % gesetzt", "Pump: set to {ziel} %"));
        }
        self.pumpe_gesetzt = ziel;
        Ok(())
    }

    /// Auf anderen Mainboards; klappt es nicht, bleibt die Temperatur einfach leer.
    fn temperatur_messen(&mut self, stand: &Stand) -> Option<i32> {
        if !stand.geraete.iter().any(|g| g.id == geraete::BOARD && g.weg == Weg::Messen || g.id == geraete::PUMPE) || self.k.herstellerprogramme.load(Relaxed) & ASUS_LUEFTER != 0 {
            return None;
        }
        let f = self.fuehler.get_or_insert_with(|| Fuehler::neu().ok()).as_ref()?;
        f.cpu().ok().filter(|t| (1..=120).contains(t))
    }

    fn steuerungen_bedienen(&mut self, k: &Konfig, gewaehlt: &[String]) -> Ergebnis<()> {
        for id in gewaehlt {
            if !self.steuerungen.iter().any(|s| s.kennung() == id) {
                let Some(a) = hid_suchen(id, |a| a.aus > 0) else { continue };
                let s = Steuerung::neu(&a)?;
                self.k.log(&tf!("Lüftersteuerung: {}", "Fan controller: {}", s.kanaele().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")));
                self.steuerungen.push(s);
            }
        }
        let (ziel, pumpe) = (soll(k, self.spiel.as_deref()), self.pumpenziel(k));
        let mut steuerungen = std::mem::take(&mut self.steuerungen);
        self.fremde_pumpe = None;
        let mut alles = Ok(());
        for s in &mut steuerungen {
            alles = alles.and(s.abfragen());
            let kanaele: Vec<(String, bool, Option<i32>)> = s.kanaele().map(|c| (c.id.clone(), c.pumpe, c.upm)).collect();
            for (id, ist_pumpe, upm) in kanaele {
                // Diese Steuerungen kennen nur Prozent; die Drehzahl bezieht sich auf die Höchstdrehzahl der Lian-Li-Lüfter
                let prozent = if ist_pumpe { pumpe } else { self.luefterziel(if ziel.normal { k.gruppe(&id).upm } else { ziel.upm }) * 100 / MAX_UPM };
                alles = alles.and(s.setzen(&id, prozent));
                if ist_pumpe && self.fremde_pumpe.is_none() {
                    self.fremde_pumpe = upm;
                }
            }
        }
        self.steuerungen = steuerungen;
        alles
    }

    /// Schutzfunktionen und Kühlkurven nach der aktuellen Temperatur.
    fn waerme(&mut self, k: &Konfig) {
        self.schutz_pruefen(k);

        // Kurz anhaltende Spitzen der Temperatur sollen die Drehzahl nicht hochziehen; herunter geht es noch viel
        // langsamer als herauf, damit die Lüfter nicht pendeln
        self.temperatur = match (self.cpu, self.temperatur) {
            (Some(t), Some(alt)) => Some(alt + (t as f64 - alt) * if t as f64 > alt { 0.15 } else { 0.015 }),
            (Some(t), None) => Some(t as f64),
            (None, _) => None,
        };
        match self.temperatur {
            Some(t) if k.kurve_aktiv && k.profil != Profil::Manuell => {
                stufe(&mut self.kurve_luefter, kurvenwert(&k.kurve_luefter, t), 50);
                stufe(&mut self.kurve_pumpe, kurvenwert(&k.kurve_pumpe, t), 5);
            }
            _ => (self.kurve_luefter, self.kurve_pumpe) = (0, 0),
        }
    }

    fn pumpenziel(&self, k: &Konfig) -> i32 {
        if self.schutz { 100 } else { self.drossel.anheben(soll(k, self.spiel.as_deref()).pumpe.max(self.kurve_pumpe), 100) }.clamp(self.pumpe_mindest, 100)
    }

    /// Drosselschutz und Schutz bei stehender Pumpe.
    fn schutz_pruefen(&mut self, k: &Konfig) {
        let dt = self.gemessen.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f64().min(5.0));
        let vorher = self.drossel.anteil;
        // Ohne steuerbare Kühlung gäbe es nichts hochzudrehen, also auch nichts zu melden
        if !k.drosselschutz || !geraete::Umfang::von(&self.k.stand().geraete, &k.geraete).kuehlung() {
            self.drossel = Default::default();
        } else if let Some(t) = self.cpu {
            self.drossel.schritt(t, k.drosselschutz_temperatur, k.drosselschutz_minuten, dt);
            if self.drossel.anteil == 1.0 && vorher < 1.0 {
                self.k.melden(&tf!("Drosselschutz: Der Prozessor hat {t} °C erreicht. Die Kühlung läuft mindestens {:.0} Minuten auf voller Leistung.", "Throttle guard: The processor has reached {t} °C. Cooling runs at full power for at least {:.0} minutes.", self.drossel.rest / 60.0));
            } else if self.drossel.anteil == 0.75 && vorher == 1.0 {
                self.k.log(tx("Drosselschutz: Der Prozessor ist abgekühlt, die Kühlung geht in Stufen zurück", "Throttle guard: The processor has cooled down, cooling is stepping back"));
            } else if self.drossel.anteil == 0.0 && vorher > 0.0 {
                self.k.log(tx("Drosselschutz beendet", "Throttle guard finished"));
            }
        }

        self.steht = if self.pumpe_upm.is_some_and(|u| u < 300) { self.steht + 1 } else { 0 };
        if self.mindest_fuer != (k.pumpe_prozent, k.spiel_pumpe_prozent) {
            (self.mindest_fuer, self.pumpe_mindest) = ((k.pumpe_prozent, k.spiel_pumpe_prozent), MIN_PUMPE);
        }
        if k.schutz_aktiv && self.steht >= 10 && !self.schutz {
            self.schutz = true;
            // Danach nicht wieder auf denselben zu kleinen Wert zurück, sonst ginge es ständig hin und her
            self.pumpe_mindest = (self.pumpe_gesetzt + 5).clamp(MIN_PUMPE, 100);
            self.k.melden(&tf!("Pumpenschutz: Bei {} % dreht sich die Wasserpumpe nicht ({} U/min). Sie läuft jetzt kurz mit voller Leistung an und bekommt danach mindestens {} %.", "Pump protection: At {} % the water pump does not turn ({} rpm). It now starts briefly at full power and then gets at least {} %.", self.pumpe_gesetzt, self.pumpe_upm.unwrap_or(0), self.pumpe_mindest));
        } else if self.schutz && (!k.schutz_aktiv || self.steht == 0) {
            self.schutz = false;
            self.k.melden(tx("Schutz beendet: Die Wasserpumpe läuft wieder.", "Protection finished: The water pump is running again."));
        }
    }

    fn luefterziel(&self, grund: i32) -> i32 {
        if self.schutz { MAX_UPM } else { self.drossel.anheben(grund.max(self.kurve_luefter), MAX_UPM) }
    }

    /// Ergebnis: Haben alle Gruppen ihre Werte übernommen?
    fn luefter(&mut self, k: &Konfig) -> Ergebnis<bool> {
        if self.lian.is_none() {
            self.lian = Some(LianLi::neu()?);
        }
        let l = self.lian.as_mut().unwrap();
        l.abfragen(&self.k.takt)?;
        let ziel = soll(k, self.spiel.as_deref());
        let dunkel = self.k.dunkel.load(Relaxed);
        let namen: Vec<(String, usize)> = l.gruppen().map(|(n, g)| (n.clone(), g.anzahl)).collect();
        let (mut fertig, mut normal) = (true, ziel.normal && !self.schutz && !dunkel);
        for (name, anzahl) in &namen {
            let eigene = k.gruppe(name).upm;
            let grund = if ziel.normal { eigene } else { ziel.upm };
            let upm = if self.schutz { MAX_UPM } else { self.drossel.anheben(grund.max(self.kurve_luefter), MAX_UPM) };
            normal &= upm == eigene;
            fertig &= l.drehzahl(name, upm)?;

            let licht = if dunkel { Licht::aus() } else { k.luefter_licht(name) };
            let aktuell = self.animationen.get(name).is_some_and(|a| a.0 == licht && a.1 == *anzahl);
            if !aktuell {
                let a = effekte::erzeugen(&licht, *anzahl);
                let kennung = a.kennung();
                self.animationen.insert(name.clone(), (licht, *anzahl, a, kennung));
            }
            let a = &self.animationen[name];
            fertig &= l.licht(name, &a.2, a.3)?;
        }
        l.uhr()?;
        // Nur die normalen Werte dauerhaft in den Lüftern ablegen, nie die vorübergehenden, und nur nach einer Änderung
        if fertig && normal && !namen.is_empty() {
            let werte: Vec<_> = namen.iter().map(|(n, _)| (n, k.gruppe(n).upm, k.luefter_licht(n))).collect();
            let werte = serde_json::to_string(&werte).unwrap_or_default();
            let datei = self.k.ordner.join("gespeichert-luefter.txt");
            if self.gespeichert.is_none() {
                self.gespeichert = Some(fs::read_to_string(&datei).unwrap_or_default());
            }
            if self.gespeichert.as_ref() != Some(&werte) {
                l.speichern()?;
                let _ = fs::write(datei, &werte);
                self.gespeichert = Some(werte);
                self.k.log(tx("Lüfter: Einstellungen übertragen und im Lüfter gespeichert", "Fans: settings transferred and stored in the fans"));
            }
        }
        Ok(fertig)
    }
}

// ---- Beleuchtung ----

fn board_schleife(k: Arc<Kern>) {
    let (mut v, mut aura, mut gemeldet) = (Versuch::default(), None::<Aura>, false);
    while !k.ende.warten(0) {
        let s = k.stand();
        if !s.aktiv(geraete::AURA) {
            if let Some(mut a) = aura.take() {
                let _ = a.eigenbetrieb(&s.w, false);
            }
            k.pausieren("Mainboard-LEDs", &s);
            continue;
        }
        let ok = k.versuchen("Mainboard-LEDs", ASUS_LICHT, &mut v, || {
            if aura.is_none() {
                aura = Some(Aura::neu()?);
            }
            let a: &mut Aura = aura.as_mut().unwrap();
            if !gemeldet {
                k.log(&tf!("Mainboard-LEDs: {}", "Motherboard LEDs: {}", a.aufbau()));
                gemeldet = true;
            }
            k.einmalig("mainboard", &(&s.w.mainboard, &s.w.rgb, &s.w.argb), |neu| if neu { a.eigenbetrieb(&s.w, true) } else { Ok(()) })?;
            a.einrichten(&s.w)
        }) && k.versuchen("Mainboard-LEDs", ASUS_LICHT, &mut v, || board_abspielen(&k, &s, aura.as_mut().unwrap()));
        if !ok {
            aura = None;
            k.ende.warten(1000);
        }
    }
    // Beim Beenden den Controller wieder allein weiterleuchten lassen
    if let Some(a) = &mut aura {
        let _ = a.eigenbetrieb(&k.stand().w, false);
    }
}

fn board_abspielen(k: &Kern, s: &Stand, a: &mut Aura) -> Ergebnis<()> {
    let wecker = Wecker::neu();
    let neustart = k.neustarts.load(Relaxed);
    while k.nr.load(Relaxed) == s.nr && k.herstellerprogramme.load(Relaxed) & ASUS_LICHT == 0 {
        if k.neustarts.load(Relaxed) != neustart {
            return Err(tx("wartet nach dem Energiesparmodus auf den Controller", "waiting for the controller after sleep mode").into());
        }
        let warten = a.abspielen(&k.takt, s.w.versatz_ms as f64)?;
        if wecker.warten(&k.ende, (warten * 1000.0) as u64) {
            break;
        }
    }
    Ok(())
}

fn ram_schleife(k: Arc<Kern>) {
    // Armoury Crate zeigt am RAM rund 15 Bilder je Sekunde; jedes weitere kostet Rechenzeit
    const BILD_MS: f64 = 66.0;
    let (mut v, mut ram, mut neustart) = (Versuch::default(), None::<RamLicht>, 0);
    while !k.ende.warten(0) {
        let s = k.stand();
        if neustart != k.neustarts.load(Relaxed) {
            (neustart, ram) = (k.neustarts.load(Relaxed), None);
        }
        if !s.aktiv(geraete::RAM) {
            if let Some(mut r) = ram.take() {
                let _ = r.setzen(&s.w.ram);
            }
            k.pausieren("RAM-LEDs", &s);
            continue;
        }
        let ok = k.versuchen("RAM-LEDs", ASUS_LICHT, &mut v, || {
            if ram.is_none() {
                ram = Some(RamLicht::neu(Box::new(Bios::neu()?))?);
            }
            let r = ram.as_mut().unwrap();
            if !s.w.synchron {
                r.setzen(&s.w.ram)?;
            }
            k.log(&tf!("RAM-LEDs: {} Module auf {} gesetzt{}", "Memory LEDs: {} modules set to {}{}", r.anzahl(), sprache::name(&s.w.ram.effekt), if s.w.synchron { tx(" (synchron)", " (synced)") } else { "" }));
            Ok(())
        }) && k.versuchen("RAM-LEDs", ASUS_LICHT, &mut v, || {
            let r = ram.as_mut().unwrap();
            if s.w.synchron { k.mitspielen("RAM-LEDs", &s, ASUS_LICHT, &s.w.ram, ram::LEDS_JE_MODUL, BILD_MS, |b| {
                let Some(b) = b else { return Ok(()) };
                let vorher = r.kurzweg;
                r.bild(b)?;
                if r.kurzweg != vorher {
                    k.log(if r.kurzweg == Kurzweg::Geht { tx("RAM-LEDs: Bilder werden verkürzt übertragen", "Memory LEDs: using short transfers") } else { tx("RAM-LEDs: Bilder werden einzeln übertragen", "Memory LEDs: using full transfers") });
                }
                Ok(())
            }) } else { k.stillhalten(&s, ASUS_LICHT) }
        });
        if !ok {
            ram = None;
            k.ende.warten(1000);
        }
    }
    // Ohne das Programm sollen die Module selbst weiterleuchten
    let s = k.stand();
    if let (Some(r), true) = (&mut ram, s.w.synchron) {
        let _ = r.setzen(&s.w.ram);
    }
}

fn tastatur_schleife(k: Arc<Kern>) {
    let (mut v, mut tastatur, mut neustart, mut display) = (Versuch::default(), None::<Tastatur>, 0, Display::default());
    while !k.ende.warten(0) {
        let s = k.stand();
        if neustart != k.neustarts.load(Relaxed) {
            (neustart, tastatur) = (k.neustarts.load(Relaxed), None);
        }
        if !s.aktiv(geraete::AZOTH) {
            if let Some(mut t) = tastatur.take() {
                let _ = t.setzen(&s.w.tastatur, false);
                display.verlassen(&k, &mut t);
            }
            k.pausieren("Tastatur", &s);
            continue;
        }
        let ok = k.versuchen("Tastatur", ASUS_LICHT, &mut v, || {
            let frisch = tastatur.is_none();
            if frisch {
                tastatur = Some(Tastatur::neu()?);
            }
            let t: &mut Tastatur = tastatur.as_mut().unwrap();
            // Auch im Synchronmodus einmal den ähnlichsten eigenen Effekt ablegen, für die Zeit ohne Programm
            // Nach dem Verbinden gleich mit Antwort senden: Eine schlafende Tastatur soll nicht erst als bereit gelten
            k.einmalig("tastatur", &s.w.tastatur, |neu| {
                if neu || frisch || !s.w.synchron {
                    // Direkt nach dem Verbinden kann noch die Antwort auf ein altes Bild dazwischenkommen
                    return t.setzen(&s.w.tastatur, neu).or_else(|e| {
                        if !frisch {
                            return Err(e);
                        }
                        sleep(Duration::from_millis(200));
                        t.setzen(&s.w.tastatur, neu)
                    });
                }
                Ok(())
            })?;
            k.log(&tf!("Tastatur: {} gesetzt{}", "Keyboard: set to {}{}", sprache::name(&s.w.tastatur.effekt), if s.w.synchron { tx(" (synchron)", " (synced)") } else { "" }));
            Ok(())
        }) && k.versuchen("Tastatur", ASUS_LICHT, &mut v, || {
            let t = tastatur.as_mut().unwrap();
            if s.w.synchron { k.mitspielen("Tastatur", &s, ASUS_LICHT, &s.w.tastatur, SPALTEN, 52.0, |b| match b {
                Some(b) => t.bild(b),
                None => display.bedienen(&k, t),
            }) } else { k.stillhalten_mit(&s, ASUS_LICHT, || display.bedienen(&k, t)) }
        });
        if !ok {
            tastatur = None;
            k.ende.warten(1000);
        }
    }
    let s = k.stand();
    if let Some(t) = &mut tastatur {
        if s.w.synchron {
            let _ = t.setzen(&s.w.tastatur, false);
        }
        display.verlassen(&k, t);
    }
}

/// Was der Tastaturthread nebenbei für das Display erledigt.
#[derive(Default)]
struct Display {
    messgeraet: Messgeraet,
    gemessen: Option<(Anzeige, bool, Instant)>,
    akku: Option<Instant>,
    /// Frostwave hat das Display übernommen
    bedient: bool,
}

impl Display {
    /// Alle zwei Sekunden messen und zeigen, nach einer Änderung der Einstellungen sofort.
    fn bedienen(&mut self, k: &Kern, t: &mut Tastatur) -> Ergebnis<()> {
        if let Some(daten) = k.film.lock().unwrap().take() {
            self.film(k, t, &daten);
        }
        let s = k.stand();
        let (a, abwesend) = (&s.k.anzeige, k.abwesend.load(Relaxed));
        if self.gemessen.as_ref().is_some_and(|(alt, weg, seit)| seit.elapsed() < Duration::from_secs(2) && alt == a && *weg == abwesend) {
            return Ok(());
        }
        self.gemessen = Some((a.clone(), abwesend, Instant::now()));
        if self.akku.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            self.akku = Some(Instant::now());
            if let Some(akku) = t.akku() {
                k.status.lock().unwrap().akku = Some(akku);
            }
        }
        if !a.steuern {
            self.verlassen(k, t);
            return Ok(());
        }
        let (cpu, akku) = { let s = k.status.lock().unwrap(); (s.cpu, s.akku) };
        let werte: Vec<(usize, Option<i32>)> = if a.inhalt == Inhalt::Systemwerte { a.werte.iter().map(|&n| (n, self.messgeraet.messen(n, cpu))).collect() } else { vec![] };
        k.status.lock().unwrap().anzeige = werte.clone();
        if !std::mem::replace(&mut self.bedient, true) {
            k.log(tx("Tastatur: Display wird mit Werten versorgt", "Keyboard: display is being updated"));
        }
        t.anzeigen(!(abwesend && a.aus_bei_abwesenheit), a.helligkeit, anzeige::paket(a, &werte, akku))
    }

    fn film(&mut self, k: &Kern, t: &mut Tastatur, daten: &[u8]) {
        let zeit = Instant::now();
        let melden = |s: Filmstand| k.status.lock().unwrap().film = s;
        match t.film_senden(daten, |anteil| { melden(Filmstand::Laeuft(anteil)); !k.ende.warten(0) }) {
            Ok(()) => {
                let _ = fs::write(k.filmdatei(), daten);
                k.log(&tf!("Tastatur: Animation übertragen ({} kB in {:.0} s)", "Keyboard: animation transferred ({} kB in {:.0} s)", daten.len() / 1024, zeit.elapsed().as_secs_f64()));
                melden(Filmstand::Fertig);
            }
            Err(e) => {
                k.log(&tf!("FEHLER Tastatur: Animation nicht übertragen: {e}", "ERROR Keyboard: animation not transferred: {e}"));
                melden(Filmstand::Fehler(e));
            }
        }
        self.gemessen = None;
    }

    /// Ohne Frostwave blieben die letzten Werte stehen, deshalb zeigt das Display dann eine Animation.
    fn verlassen(&mut self, k: &Kern, t: &mut Tastatur) {
        if std::mem::take(&mut self.bedient) {
            let a = &k.stand().k.anzeige;
            let zuletzt = if a.inhalt == Inhalt::Eigene { anzeige::EIGENES_BILD.to_vec() } else { anzeige::animation(a.animation) };
            let _ = t.anzeigen(true, a.helligkeit, Some(zuletzt));
        }
    }
}

/// Geräte nach dem offenen Standard LampArray, alle zusammen in einem Thread.
fn lampen_schleife(k: Arc<Kern>) {
    const WER: &str = "RGB-Geräte";
    let (mut v, mut neustart) = (Versuch::default(), 0);
    let mut offen: Vec<(String, HidAngaben, LampArray)> = vec![];
    while !k.ende.warten(0) {
        let s = k.stand();
        if neustart != k.neustarts.load(Relaxed) {
            neustart = k.neustarts.load(Relaxed);
            offen.clear();
        }
        let ids = s.aktive(Weg::LampArray);
        offen.retain(|(id, a, l)| {
            let bleibt = ids.contains(id);
            if !bleibt {
                l.freigeben(a);
            }
            bleibt
        });
        if ids.is_empty() {
            k.pausieren(WER, &s);
            continue;
        }
        let ok = k.versuchen(WER, 0, &mut v, || {
            for id in &ids {
                if !offen.iter().any(|o| &o.0 == id) {
                    let Some(a) = hid_suchen(id, |a| (a.seite, a.nutzung) == (0x59, 1)) else { continue };
                    let l = LampArray::neu(&a)?;
                    offen.push((id.clone(), a, l));
                }
            }
            if offen.is_empty() { Err(tx("wartet auf das Gerät", "waiting for the device").into()) } else { Ok(()) }
        }) && k.versuchen(WER, 0, &mut v, || {
            let ms = offen.iter().fold(40.0, |m: f64, o| m.max(o.2.ms));
            k.mitspielen(WER, &s, 0, &s.w.weitere, lamparray::SPALTEN, ms, |b| b.map_or(Ok(()), |b| offen.iter_mut().try_for_each(|(_, a, l)| l.bild(b, a.merkmal))))
        });
        if !ok {
            offen.clear();
            k.ende.warten(1000);
        }
    }
    offen.iter().for_each(|(_, a, l)| l.freigeben(a));
}

/// Geräte anderer Hersteller über OpenRGB, solange es läuft.
fn openrgb_schleife(k: Arc<Kern>) {
    const WER: &str = "OpenRGB";
    let mut v = Versuch::default();
    let mut verbindung: Option<OpenRgb> = None;
    while !k.ende.warten(0) {
        if k.herstellerprogramme.load(Relaxed) & OPENRGB == 0 {
            verbindung = None;
            k.openrgb_melden(vec![]);
            k.hinweis_weg(WER);
            k.ende.warten(3000);
            continue;
        }
        let ok = k.versuchen(WER, 0, &mut v, || {
            if verbindung.is_none() {
                let o = OpenRgb::neu(PORT)?;
                k.openrgb_melden(o.regler.clone());
                verbindung = Some(o);
            }
            let s = k.stand();
            let o = verbindung.as_mut().unwrap();
            if o.uebernehmen(|r| s.aktiv(&r.geraet().id))? == 0 {
                k.ende.warten(1500);
                return o.liste_pruefen();
            }
            k.mitspielen(WER, &s, 0, &s.w.weitere, lamparray::SPALTEN, 40.0, |b| b.map_or(Ok(()), |b| o.bild(b)))
        });
        if !ok {
            verbindung = None;
            k.ende.warten(1000);
        }
    }
}

// ---- Grafikkarte ----

/// Was Frostwave an der Grafikkarte übernommen hat. Es steht auch in einer Datei: Endet das Programm unsauber, gibt der
/// nächste Start die Karte frei.
struct Uebernommen {
    datei: PathBuf,
    teile: BTreeSet<&'static str>,
    /// Damit derselbe Fehler nicht alle zwei Sekunden im Protokoll steht
    fehler: Option<String>,
}
const LUEFTER: &str = "luefter";
const LEISTUNGSGRENZE: &str = "leistung";
const HOECHSTTAKT: &str = "hoechstens";
fn teil(s: Stell) -> &'static str {
    ["kern", "speicher", "spannung", "temperatur"][s as usize]
}
impl Uebernommen {
    fn neu(datei: PathBuf) -> Uebernommen {
        let t = fs::read_to_string(&datei).unwrap_or_default();
        let mut teile = BTreeSet::new();
        for wort in t.split_whitespace() {
            let (name, wert) = wort.split_once('=').unwrap_or((wort, ""));
            teile.extend([LUEFTER, LEISTUNGSGRENZE, HOECHSTTAKT].into_iter().chain(STELLEN.map(teil)).find(|n| *n == name));
            if let (true, Ok(t)) = (name == teil(Stell::Temperatur), wert.parse()) {
                grafik::temperatur_vorgabe_setzen(t);
            }
        }
        Uebernommen { teile, datei, fehler: None }
    }
    fn hat(&self, teil: &str) -> bool {
        self.teile.contains(teil)
    }
    fn takt(&self) -> bool {
        self.hat(HOECHSTTAKT) || STELLEN.iter().any(|s| self.hat(teil(*s)))
    }
    /// Vor dem ersten Befehl mit `true` aufrufen, nach der Rückgabe mit `false`
    fn merken(&mut self, name: &'static str, ja: bool) {
        if !(if ja { self.teile.insert(name) } else { self.teile.remove(name) }) {
            return;
        }
        let worte: Vec<String> = self.teile.iter().map(|n| match grafik::temperatur_vorgabe().filter(|_| *n == teil(Stell::Temperatur)) {
            Some(t) => format!("{n}={t}"),
            None => n.to_string(),
        }).collect();
        // Bis auf die Platte, denn gleich darauf könnte der PC einfrieren
        drop(if worte.is_empty() { fs::remove_file(&self.datei) } else { fs::File::create(&self.datei).and_then(|mut f| f.write_all(worte.join(" ").as_bytes()).and_then(|_| f.sync_all())) });
    }
    fn melden(&mut self, k: &Kern, ergebnis: Ergebnis<()>) {
        let fehler = ergebnis.err();
        if let Some(e) = fehler.as_ref().filter(|e| self.fehler.as_ref() != Some(e)) {
            k.log(&tf!("FEHLER Grafikkarte: {e}", "ERROR Graphics card: {e}"));
        }
        self.fehler = fehler;
    }
    fn luefter_freigeben(&mut self, karte: &Karte) -> Ergebnis<()> {
        if self.hat(LUEFTER) {
            karte.luefter_freigeben()?;
            self.merken(LUEFTER, false);
        }
        Ok(())
    }
    fn leistung_freigeben(&mut self, karte: &Karte) -> Ergebnis<()> {
        if self.hat(LEISTUNGSGRENZE) {
            karte.leistung_setzen(100)?;
            self.merken(LEISTUNGSGRENZE, false);
        }
        Ok(())
    }
    /// Alles versuchen, auch wenn etwas scheitert; gemeldet wird der erste Fehler
    fn takt_freigeben(&mut self, karte: &Karte) -> Ergebnis<()> {
        let mut ergebnis = Ok(());
        for s in STELLEN.into_iter().filter(|s| self.hat(teil(*s))).collect::<Vec<_>>() {
            match karte.takt_setzen(s, 0) {
                Ok(()) => self.merken(teil(s), false),
                Err(e) => ergebnis = ergebnis.and(Err(e)),
            }
        }
        if self.hat(HOECHSTTAKT) {
            match karte.hoechstens_setzen(0) {
                Ok(()) => self.merken(HOECHSTTAKT, false),
                Err(e) => ergebnis = ergebnis.and(Err(e)),
            }
        }
        ergebnis
    }
    fn alles_freigeben(&mut self, karte: &Karte) -> Ergebnis<()> {
        // Zuerst der Takt: Die Lüfter bleiben oben, bis die Karte wieder normal läuft
        let takt = self.takt_freigeben(karte);
        let leistung = self.leistung_freigeben(karte);
        self.luefter_freigeben(karte).and(takt).and(leistung)
    }
}

/// Angewendete Übertaktung und was die Karte danach gemeldet hat
type Angewendet = Option<(Taktung, [Option<i32>; 4])>;

/// Eine Runde der Übertaktung.
///
/// Friert der PC ein oder startet der Treiber neu, war die Einstellung wohl zu hoch. Dann wendet Frostwave sie nicht von
/// allein wieder an, auch nicht beim nächsten Start; erst ein neuer Klick auf Anwenden hebt die Sperre auf.
fn takt_regeln(k: &Kern, karte: &Karte, steuern: bool, blockiert: bool, hat: &mut Uebernommen, ist: &mut Angewendet) {
    let gewaehlt = *k.taktwunsch.lock().unwrap();
    let wunsch = gewaehlt.filter(|_| steuern && !blockiert).map(|t| t.passend(&karte.grenzen)).filter(|t| *t != Taktung::default());
    let stand = |s: Taktstand| k.status.lock().unwrap().takt = s;
    let aufgeben = |s: Taktstand| {
        // Nur, wenn nicht gerade etwas Neues gewählt wurde
        let mut w = k.taktwunsch.lock().unwrap();
        if *w == gewaehlt {
            *w = None;
            k.status.lock().unwrap().takt = s;
        }
    };
    let freigeben = |hat: &mut Uebernommen| {
        let e = hat.takt_freigeben(karte);
        hat.melden(k, e);
    };
    let Some(neu) = wunsch else {
        if hat.takt() {
            freigeben(hat);
            if !hat.takt() {
                k.log(tx("Grafikkarte: Takt wieder wie ab Werk", "Graphics card: clocks back to factory settings"));
            }
        }
        *ist = None;
        if gewaehlt.is_some() {
            stand(if blockiert { Taktstand::Wartet } else { Taktstand::Aus });
        }
        return;
    };
    if let Some((alt, gemeldet)) = ist.as_ref().filter(|i| i.0 == neu) {
        let weg = STELLEN.iter().any(|s| alt.wert(*s) != 0 && gemeldet[*s as usize].is_some() && karte.takt_lesen(*s).is_some_and(|j| Some(j) != gemeldet[*s as usize]));
        if weg {
            k.takt_sperren(true);
            freigeben(hat);
            *ist = None;
            aufgeben(Taktstand::Verloren);
            k.melden(tx("Die Übertaktung der Grafikkarte ist aus: Der Treiber hat neu gestartet, oder ein anderes Programm hat die Werte geändert.", "Graphics card overclocking is off: the driver restarted, or another program changed the values."));
        }
        return;
    }
    let alt = ist.take().map_or(Taktung::default(), |i| i.0);
    match karte.takten(&alt, &neu, |s| hat.merken(s.map_or(HOECHSTTAKT, teil), true)) {
        Ok(()) => {
            for s in STELLEN.into_iter().filter(|s| neu.wert(*s) == 0) {
                hat.merken(teil(s), false);
            }
            if neu.hoechstens == 0 {
                hat.merken(HOECHSTTAKT, false);
            }
            // Meldet der Treiber einen Wert gar nicht, lässt er sich auch nicht überwachen
            *ist = Some((neu, STELLEN.map(|s| karte.takt_lesen(s).filter(|w| *w != 0))));
            let mut werte: Vec<String> = STELLEN.into_iter().filter(|s| neu.wert(*s) != 0).map(|s| format!("{} {:+} {}", s.name(), neu.wert(s), karte.grenzen.takt[s as usize].map_or("", |b| b.einheit))).collect();
            if neu.hoechstens > 0 {
                werte.push(tf!("höchstens {} MHz", "at most {} MHz", neu.hoechstens));
            }
            k.log(&tf!("Grafikkarte übertaktet: {}", "Graphics card overclocked: {}", werte.join(", ")));
            stand(Taktstand::An(neu));
        }
        Err(e) => {
            k.log(&tf!("FEHLER Grafikkarte: {e}", "ERROR Graphics card: {e}"));
            freigeben(hat);
            aufgeben(Taktstand::Fehler(e));
        }
    }
}

fn grafik_schleife(k: Arc<Kern>) {
    const WER: &str = "Grafikkarte";
    const RUNDE_MS: u32 = 2000;
    let (mut v, mut karte, mut neustart) = (Versuch::default(), None::<Karte>, 0);
    let mut hat = Uebernommen::neu(k.ordner.join("grafik-uebernommen.txt"));
    let mut glatt: Option<f64> = None;
    let mut gesetzt: Option<(i32, Instant)> = None;
    let mut angewendet: Angewendet = None;
    let mut blind = 0;
    if hat.takt() {
        k.takt_sperren(true);
        k.melden(tx("Frostwave wurde mit übertakteter Grafikkarte nicht sauber beendet. Die Übertaktung bleibt deshalb aus.", "Frostwave did not close properly while the graphics card was overclocked. Overclocking therefore stays off."));
    }
    let g = k.stand().k.grafik.clone();
    if g.takt_verstanden && g.takt_beim_start && g.takt != Taktung::default() {
        if k.takt_gesperrt() {
            k.status.lock().unwrap().takt = Taktstand::Gesperrt;
        } else {
            k.taktwunsch.lock().unwrap().get_or_insert(g.takt);
        }
    } else if hat.takt() {
        k.status.lock().unwrap().takt = Taktstand::Gesperrt;
    }
    loop {
        let s = k.stand();
        if neustart != k.neustarts.load(Relaxed) {
            // Nach dem Energiesparmodus regelt die Karte wieder selbst, bis der nächste Befehl kommt
            (neustart, karte, gesetzt, glatt, angewendet) = (k.neustarts.load(Relaxed), None, None, None, None);
        }
        let steuern = s.aktiv(geraete::GRAFIK);
        let lesen = steuern || s.geraete.iter().any(|g| g.id == geraete::GRAFIK && g.weg == Weg::Messen);
        // Alles, was über das Mitlesen der Temperatur hinausgeht, braucht die ganze Karte
        let gewollt = steuern && (s.k.grafik.luefter != Luefterart::Automatik || s.k.grafik.leistung != 100);
        let ganz = gewollt || !hat.teile.is_empty() || k.taktwunsch.lock().unwrap().is_some() || k.fenster.load(Relaxed);
        if karte.as_ref().is_none_or(|c| c.sparsam && ganz) && (lesen || !hat.teile.is_empty()) {
            karte = if ganz { Karte::neu() } else { Karte::sparsam() };
            if karte.as_ref().is_some_and(|c| !c.sparsam && geraete::karte_geoeffnet(c)) {
                k.neu_suchen();
            }
        }
        let werte = karte.as_ref().filter(|_| lesen).map(|c| (c.werte(), c.grenzen));
        let g = &s.k.grafik;
        let blockiert = k.herstellerprogramme.load(Relaxed) & GRAFIKPROGRAMM != 0;
        if let Some(c) = &karte {
            takt_regeln(&k, c, steuern, blockiert, &mut hat, &mut angewendet);
            if !gewollt || blockiert {
                gesetzt = None;
                if hat.hat(LUEFTER) || hat.hat(LEISTUNGSGRENZE) {
                    let e = hat.leistung_freigeben(c);
                    let e = hat.luefter_freigeben(c).and(e);
                    hat.melden(&k, e);
                }
            }
        }
        match (&karte, werte) {
            (Some(c), Some((w, grenzen))) if gewollt => {
                // Träge nach unten, damit die Lüfter nicht pendeln
                glatt = w.temperatur.map(|t| glatt.map_or(t as f64, |alt| alt + (t as f64 - alt) * if t as f64 > alt { 0.3 } else { 0.04 }));
                let ok = k.versuchen(WER, GRAFIKPROGRAMM, &mut v, || {
                    match grafik::ziel(g, w.temperatur, glatt.unwrap_or(0.0), grenzen.prozent).filter(|_| grenzen.luefter > 0) {
                        Some(p) => {
                            let schritt = if g.luefter == Luefterart::Kurve { 2 } else { 1 };
                            // Ab und zu auffrischen, falls der Treiber zwischendurch neu gestartet ist
                            if gesetzt.is_none_or(|(alt, seit)| (p - alt).abs() >= schritt || p != alt && p == grenzen.prozent.1 || seit.elapsed() > Duration::from_secs(60)) {
                                hat.merken(LUEFTER, true);
                                c.luefter_setzen(p)?;
                                if gesetzt.is_none() {
                                    k.log(&tf!("Grafikkarte: Lüfter übernommen, {p} %", "Graphics card: fans taken over, {p} %"));
                                }
                                gesetzt = Some((p, Instant::now()));
                            }
                        }
                        None => {
                            gesetzt = None;
                            hat.luefter_freigeben(c)?;
                        }
                    }
                    if let Some((min, max)) = grenzen.leistung_prozent().filter(|_| g.leistung != 100 || hat.hat(LEISTUNGSGRENZE)) {
                        let p = g.leistung.clamp(min, max);
                        hat.merken(LEISTUNGSGRENZE, true);
                        if c.leistung_setzen(p)? {
                            k.log(&tf!("Grafikkarte: Leistungsgrenze {p} %", "Graphics card: power limit {p} %"));
                        }
                        hat.merken(LEISTUNGSGRENZE, p != 100);
                    }
                    Ok(())
                });
                // Ohne Regelung soll kein alter Wert stehen bleiben
                if !ok {
                    gesetzt = None;
                    let _ = hat.luefter_freigeben(c);
                }
            }
            _ => {
                glatt = None;
                k.hinweis_weg(WER);
            }
        }
        k.status.lock().unwrap().grafik = werte.map(|(werte, grenzen)| Grafikstand { werte, grenzen, soll: gesetzt.map(|g| g.0) });
        // Nach einem Treiberwechsel oder -absturz ist die alte Verbindung tot
        blind = if werte.is_some_and(|w| w.0.temperatur.is_none()) { blind + 1 } else { 0 };
        if hat.teile.is_empty() && (!lesen || blind > 0) || blind >= 5 {
            (karte, blind) = (None, 0);
        }
        if Ereignis::eines(&[&k.ende, &k.grafik_wecken], RUNDE_MS) == Some(0) {
            break;
        }
    }
    // War die Verbindung gerade weg, noch ein letzter Versuch
    if let Some(Err(e)) = karte.or_else(|| if hat.teile.is_empty() { None } else { Karte::neu() }).map(|c| hat.alles_freigeben(&c)) {
        k.log(&tf!("FEHLER Grafikkarte: {e}", "ERROR Graphics card: {e}"));
    }
}

// ---- Maus und Tastatur ----

fn eingabe_schleife(k: Arc<Kern>) {
    const ABSTAND: Duration = Duration::from_secs(60);
    const ABSTAND_OFFEN: Duration = Duration::from_secs(4);
    let mut offen: BTreeMap<String, Eingabe> = BTreeMap::new();
    let (mut gelesen, mut neustart): (BTreeMap<String, Instant>, _) = (BTreeMap::new(), 0);
    while !k.ende.warten(0) {
        let s = k.stand();
        if neustart != k.neustarts.load(Relaxed) {
            neustart = k.neustarts.load(Relaxed);
            offen.clear();
            gelesen.clear();
        }
        let da: Vec<(String, String)> = s.geraete.iter().filter(|g| g.weg == Weg::Eingabe && g.gewaehlt(&s.k.geraete)).map(|g| (g.id.clone(), g.name.clone())).collect();
        let gibt = |id: &String| da.iter().any(|d| d.0 == *id);
        offen.retain(|id, _| gibt(id));
        gelesen.retain(|id, _| gibt(id));
        k.status.lock().unwrap().eingaben.retain(|e| gibt(&e.id));

        if let Some((id, nr, wunsch)) = k.eingabe.lock().unwrap().take() {
            let name = da.iter().find(|d| d.0 == id).map_or("", |d| d.1.as_str());
            let ergebnis = match (eingabe::stoert(&id, k.herstellerprogramme.load(Relaxed), EINGABEPROGRAMME), offen.get_mut(&id)) {
                (Some(p), _) => Err(tf!("{p} läuft gerade. Bitte erst beenden.", "{p} is running. Please close it first.")),
                (_, None) => Err(tx("Das Gerät ist gerade nicht erreichbar", "The device is not available right now").into()),
                (_, Some(e)) => e.setzen(nr, &wunsch),
            };
            let werte = wunsch.text();
            let stand = match ergebnis {
                Ok(()) => {
                    k.log(&tf!("{name}: {werte} eingestellt", "{name}: set to {werte}"));
                    Koppelstand::Fertig(tx("Übernommen.", "Applied."))
                }
                Err(e) => {
                    k.log(&tf!("FEHLER {name}: {werte} nicht eingestellt: {e}", "ERROR {name}: {werte} not set: {e}"));
                    Koppelstand::Fehler(e)
                }
            };
            k.status.lock().unwrap().eingabe = (id.clone(), nr, stand);
            gelesen.remove(&id);
        }

        let zu_sehen = k.eingabe_offen.lock().unwrap().is_some_and(|t| t > Instant::now());
        let abstand = if zu_sehen { ABSTAND_OFFEN } else { ABSTAND };
        for (id, name) in &da {
            if gelesen.get(id).is_some_and(|t| t.elapsed() < abstand) {
                continue;
            }
            let ergebnis = if let Some(p) = eingabe::stoert(id, k.herstellerprogramme.load(Relaxed), EINGABEPROGRAMME) {
                offen.remove(id);
                Err(tf!("wartet, solange {p} läuft", "waiting while {p} is running"))
            } else {
                let e = match offen.remove(id) {
                    Some(e) => Ok(e),
                    None => Eingabe::neu(id, name),
                };
                e.and_then(|mut e| {
                    let r = e.lesen();
                    // Nach dem Aus- und Einstecken taugt die alte Verbindung nichts mehr
                    if r.as_ref().err().is_none_or(|e| *e == eingabe::schlaeft()) {
                        offen.insert(id.clone(), e);
                    }
                    r
                })
            };
            gelesen.insert(id.clone(), Instant::now());
            k.eingabe_melden(id, name, ergebnis);
        }
        if Ereignis::eines(&[&k.ende, &k.eingabe_wecken], 1000) == Some(0) {
            break;
        }
    }
}

impl Kern {
    /// Eine schlafende Maus behält ihre letzten Werte; dazu kommt der Grund, warum es keine neuen gibt.
    fn eingabe_melden(&self, id: &str, name: &str, ergebnis: Ergebnis<Vec<Teilgeraet>>) {
        let mut s = self.status.lock().unwrap();
        let mut alte: Vec<Eingabestand> = s.eingaben.iter().filter(|e| e.id == id).cloned().collect();
        let neu = match ergebnis {
            Ok(teile) => teile.into_iter().map(|t| Eingabestand { id: id.into(), name: t.name.clone().unwrap_or(name.into()), teil: Some(t), hinweis: None }).collect(),
            Err(e) => {
                if alte.is_empty() {
                    alte.push(Eingabestand { id: id.into(), name: name.into(), teil: None, hinweis: None });
                }
                alte.iter_mut().for_each(|a| a.hinweis = Some(e.clone()));
                alte
            }
        };
        // Reihenfolge der Kennungen, damit auf der Seite nichts springt
        s.eingaben.retain(|e| e.id != id);
        s.eingaben.extend(neu);
        s.eingaben.sort_by(|a, b| (&a.id, a.teil.as_ref().map(|t| t.nr)).cmp(&(&b.id, b.teil.as_ref().map(|t| t.nr))));
    }

    /// Das Gerät ist abgewählt oder nicht da.
    fn pausieren(&self, wer: &str, s: &Stand) {
        self.hinweis_weg(wer);
        let _ = self.stillhalten(s, 0);
    }

    /// Das Gerät spielt selbst; warten, bis sich etwas ändert.
    fn stillhalten(&self, s: &Stand, konflikt: u32) -> Ergebnis<()> {
        self.stillhalten_mit(s, konflikt, || Ok(()))
    }
    fn stillhalten_mit(&self, s: &Stand, konflikt: u32, mut nebenbei: impl FnMut() -> Ergebnis<()>) -> Ergebnis<()> {
        let neustart = self.neustarts.load(Relaxed);
        while !self.ende.warten(500) && self.nr.load(Relaxed) == s.nr && self.neustarts.load(Relaxed) == neustart && self.herstellerprogramme.load(Relaxed) & konflikt == 0 {
            nebenbei()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_gewaehlte_geraete() {
        let stand = |liste: Vec<Geraet>, wahl: &[(&str, bool)]| {
            let k = Konfig { geraete: wahl.iter().map(|(n, an)| (n.to_string(), *an)).collect(), ..Default::default() };
            Stand { w: k.clone(), k, nr: 0, geraete: Arc::new(liste) }
        };
        let s = stand(geraete::muster(), &[]);
        assert!([geraete::PUMPE, geraete::AURA, geraete::LIANLI, geraete::RAM, geraete::AZOTH].iter().all(|id| s.aktiv(id)));
        assert!(s.aktive(Weg::Steuerung).is_empty() && s.aktiv("openrgb:x") && !s.aktiv("hid:3434:0361"));
        assert!(s.aktiv(geraete::GRAFIK) && s.aktive(Weg::Eingabe) == ["eingabe:1532:00b7"]);
        let s = stand(geraete::muster(), &[(geraete::AURA, false), ("hid:1e71:2007", true)]);
        assert!(!s.aktiv(geraete::AURA) && s.aktive(Weg::Steuerung) == ["hid:1e71:2007"]);
        // Nicht angeschlossen: nur mit ausdrücklicher Wahl, und nie die Pumpe eines anderen Mainboards
        let s = stand(vec![], &[(geraete::AZOTH, true), (geraete::PUMPE, true)]);
        assert!(s.aktiv(geraete::AZOTH) && !s.aktiv(geraete::AURA) && !s.aktiv(geraete::PUMPE));
    }

    #[test]
    fn leistung_ist_das_maximum() {
        let k = Konfig { profil: Profil::Leistung, ..Default::default() };
        for spiel in [None, Some("spiel.exe")] {
            let s = soll(&k, spiel);
            assert_eq!((s.upm, s.pumpe, s.normal), (MAX_UPM, 100, false));
        }
    }
    #[test]
    fn sollwerte() {
        let mut k = Konfig::default();
        let s = soll(&k, Some("Spiel.exe"));
        assert_eq!((s.upm, s.pumpe, s.normal), (1200, 60, false));
        assert!(soll(&k, None).normal && soll(&k, None).pumpe == 25);
        k.spielwerte.insert("spiel.exe".into(), Spielwerte { upm: 900, pumpe: 50 });
        assert_eq!(soll(&k, Some("Spiel.exe")).upm, 900);
        k.profil = Profil::Manuell;
        assert!(soll(&k, Some("Spiel.exe")).normal);
    }

    #[test]
    fn kurven() {
        let k = Konfig::default();
        // Bis 80 °C darf die Kurve die Spielwerte nicht überschreiten
        assert!(kurvenwert(&k.kurve_luefter, 80.0) <= 1200.0 && kurvenwert(&k.kurve_pumpe, 80.0) <= 60.0);
        assert!(kurvenwert(&k.kurve_pumpe, 95.0) == 75.0 && kurvenwert(&k.kurve_pumpe, 50.0) == 5.0);
        let mut w = 800;
        assert_eq!((stufe(&mut w, 830.0, 50), stufe(&mut w, 861.0, 50), stufe(&mut w, 820.0, 50)), (800, 850, 850));
    }

    #[test]
    fn zeitplan_und_alte_datei() {
        let k = Konfig::lesen(r##"{"Automatik":false,"PumpeProzent":30,"Gemeinsam":{"Effekt":"Meteor","Farben":["#112233"]}}"##).unwrap();
        assert!(k.profil == Profil::Manuell && k.pumpe_prozent == 30 && k.gemeinsam.farben.len() == 4);
        let k = Konfig { zeitplan_aktiv: true, ..Default::default() };
        assert!(k.im_zeitplan(23 * 60 + 5) && k.im_zeitplan(60) && !k.im_zeitplan(12 * 60));
        assert_eq!(k.wirksam(true).ram.effekt, "Aus");
        let text = serde_json::to_string(&k).unwrap();
        assert_eq!(Konfig::lesen(&text).unwrap(), k);
    }
}

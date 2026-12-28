//! Frostwave: Lüfter, Pumpe und Beleuchtung ohne die Programme der Hersteller.
#![windows_subsystem = "windows"]
#![allow(dropping_copy_types)] // drop() steht hier für: Das Ergebnis ist bewusst egal

mod anzeige;
mod bericht;
mod bild;
mod drossel;
mod effekte;
mod eingabe;
mod einrichten;
mod geraete;
mod grafik;
mod kern;
mod konfig;
mod lamparray;
mod luefter;
mod netz;
mod openrgb;
mod ram;
mod seiten;
mod skins;
mod spiele;
mod sprache;
mod steuerungen;
mod system;
mod uebertakten;
mod ui;
mod usblicht;

use tempo::{film, tinyuz, zeichen};

use kern::Kern;
use konfig::Spielwerte;
use seiten::{Ansicht, Auftrag, PROFILE};
use sprache::{tf, tx, Sprache};
use std::{cell::RefCell, path::PathBuf, sync::{atomic::Ordering::Relaxed, Arc}, thread::JoinHandle};
use system::{weit, Ereignis};
use ui::{taste, Ui, Zeichner};
use windows::{
    core::{w, BOOL, GUID, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW, Power::*, RemoteDesktop::*},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*},
    },
};

const SYMBOL: u32 = WM_APP + 1;
const ZEIGEN: u32 = WM_APP + 2;
const BEENDEN: u32 = WM_APP + 3;
const MELDUNG: u32 = WM_APP + 4;
const AUFTRAG: u32 = WM_APP + 5;

const T_SYMBOL: usize = 1;
const T_STATUS: usize = 2;
const T_VORSCHAU: usize = 3;
const T_ANWENDEN: usize = 4;
const T_FILM: usize = 5;
const T_RUHE: usize = 6;

struct App {
    kern: Arc<Kern>,
    faeden: Vec<JoinHandle<()>>,
    haupt: HWND,
    symbole: [HICON; 2],
    symbol_da: bool,
    symbol_zustand: (bool, String),
    taskleiste_neu: u32,
    kuerzel: bool,
    fenster: Option<Fenster>,
}

struct Fenster {
    hwnd: HWND,
    ui: Ui,
    ansicht: Ansicht,
    dpi: f32,
    zieht: bool,
    heiss: u64,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Zugriff auf das Programm. None, wenn Windows die Nachricht mitten in einer anderen zustellt.
fn mit<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let nach = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if let Some(datei) = nach("--effekte") {
        return effekte_ausgeben(&datei);
    }
    if let Some(datei) = nach("--bild") {
        let zahl = |n: &str, sonst: usize| nach(n).and_then(|t| t.parse().ok()).unwrap_or(sonst);
        return bild_ausgeben(&datei, zahl("--seite", 0), zahl("--skin", 0), zahl("--hoehe", 760), args.iter().any(|a| a == "--einzeln"));
    }

    if let Some(datei) = nach("--netz") {
        // Gerätetest: Welche Netzlaufwerke sind hier vor und nach dem Verbinden zu sehen?
        let zahl = || (b'A'..=b'Z').filter(|b| std::fs::read_dir(format!("{}:\\", *b as char)).is_ok()).map(|b| b as char).collect::<String>();
        let (vorher, zeit) = (zahl(), std::time::Instant::now());
        let fehler = netz::verbinden();
        let ms = zeit.elapsed().as_millis();
        return drop(std::fs::write(datei, format!("vorher {vorher}, nachher {}, {ms} ms, Fehler {fehler:?}", zahl())));
    }
    if let Some(datei) = nach("--geraete") {
        let zeit = std::time::Instant::now();
        let text: Vec<String> = geraete::alle().iter().map(|g| format!("{:?} | {} | {} | {:?} | {}", g.art, g.id, g.name, g.weg, g.vorgabe())).collect();
        return drop(std::fs::write(datei, format!("{:.0} ms\r\n{}", zeit.elapsed().as_secs_f64() * 1e3, text.join("\r\n"))));
    }
    if let Some(datei) = nach("--bericht") {
        // Derselbe Bericht wie in der Oberfläche, ohne sie zu öffnen
        let (h, g, notiz) = (bericht::sammeln(), geraete::alle(), nach("--notiz").unwrap_or_default());
        let text = bericht::text(&h, &notiz, &g, &Default::default(), &Default::default());
        return drop(std::fs::write(datei, format!("{text}\r\n\r\n{}", bericht::adresse(&notiz, &bericht::offene(&h, &g)))));
    }
    if let Some(datei) = nach("--fuehler") {
        return fuehler_ausgeben(&datei);
    }

    let an = |name: &str| args.iter().any(|a| a == name);
    let als_setup = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|n| n.to_string_lossy().to_lowercase().contains("setup"))).unwrap_or(false);
    if als_setup || an("--setup") || an("--deinstallieren") {
        return einrichten::ausfuehren(an("--deinstallieren"), an("--still"));
    }

    // Prüfmodus für die Oberfläche; er läuft neben der richtigen Installation her
    let ohne_geraete = args.iter().any(|a| a == "--ohne-geraete");
    let name = |n: &str| format!("Frostwave.{n}{}", if ohne_geraete { ".Test" } else { "" });
    let beenden = Ereignis::benannt(&name("Beenden"));
    let zeigen = Ereignis::benannt(&name("Zeigen"));
    if args.iter().any(|a| a == "--beenden") {
        return beenden.setzen();
    }
    let Some(_einmal) = system::einmal(&name("Laeuft")) else { return zeigen.setzen() };
    beenden.loeschen();
    zeigen.loeschen();

    let daten = nach("--daten").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("ProgramData").unwrap_or(r"C:\ProgramData".into())).join("Frostwave"));
    let _ = std::fs::create_dir_all(&daten);
    let kern = Kern::neu(daten);
    let faeden = if ohne_geraete { vec![] } else { kern.start() };
    if let Some(datei) = nach("--messwerte") {
        messwerte_schreiben(kern.clone(), datei, nach("--zuschlag").and_then(|z| z.parse().ok()).unwrap_or(0));
    }
    if let Err(e) = laufen(kern.clone(), faeden, beenden, zeigen, !args.iter().any(|a| a == "--tray")) {
        kern.log(&tf!("FEHLER Oberfläche: {e}", "ERROR Interface: {e}"));
    }
    if let Some(app) = APP.with(|a| a.borrow_mut().take()) {
        unsafe { drop(Shell_NotifyIconW(NIM_DELETE, &app.eintrag())) };
        app.kern.stopp(app.faeden);
    }
    // Alles ist gespeichert und freigegeben. Nach einem Dateidialog bleiben Windows-Komponenten geladen, deren Aufräumen
    // beim normalen Beenden hängen kann; dann bliebe der Prozess stehen und die Programmdatei gesperrt.
    unsafe { drop(windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 0)) };
}

fn laufen(kern: Arc<Kern>, faeden: Vec<JoinHandle<()>>, beenden: Ereignis, zeigen: Ereignis, oeffnen: bool) -> windows::core::Result<()> {
    unsafe {
        let modul: HINSTANCE = GetModuleHandleW(None)?.into();
        let symbole = [symbol(zeichen::EIS), symbol(zeichen::GLUT)];
        let bild = |n| LoadImageW(Some(modul), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(n), GetSystemMetrics(n), LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
        for (name, proc) in [(w!("FrostwaveHaupt"), haupt_proc as unsafe extern "system" fn(_, _, _, _) -> _), (w!("Frostwave"), fenster_proc)] {
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: modul, lpszClassName: name, hIcon: bild(SM_CXICON), hIconSm: bild(SM_CXSMICON), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        }
        // Ein unsichtbares, aber echtes Fenster: reine Nachrichtenfenster bekommen keine Rundrufe von Windows
        let haupt = CreateWindowExW(WINDOW_EX_STYLE(0), w!("FrostwaveHaupt"), w!("Frostwave"), WS_POPUP, 0, 0, 0, 0, None, None, Some(modul), None)?;
        let taskleiste_neu = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = ChangeWindowMessageFilterEx(haupt, taskleiste_neu, MSGFLT_ALLOW, None);
        let app = App { kern: kern.clone(), faeden, haupt, symbole, symbol_da: false, symbol_zustand: Default::default(), taskleiste_neu, kuerzel: false, fenster: None };
        APP.with(|a| *a.borrow_mut() = Some(app));
        mit(|a| {
            a.symbol_zeigen();
            a.kuerzel_setzen();
        });

        let _ = WTSRegisterSessionNotification(haupt, NOTIFY_FOR_THIS_SESSION);
        let anzeige = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
        let _ = RegisterPowerSettingNotification(HANDLE(haupt.0), &anzeige, DEVICE_NOTIFY_WINDOW_HANDLE);
        let _ = RegisterSuspendResumeNotification(HANDLE(haupt.0), DEVICE_NOTIFY_WINDOW_HANDLE);
        SetTimer(Some(haupt), T_SYMBOL, 2000, None);
        // Bis dahin sind alle Geräte gefunden und eingerichtet
        SetTimer(Some(haupt), T_RUHE, 20_000, None);

        let ziel = haupt.0 as isize;
        let _ = kern.melder.set(Box::new(move || drop(PostMessageW(Some(HWND(ziel as _)), MELDUNG, WPARAM(0), LPARAM(0)))));
        std::thread::Builder::new().stack_size(64 * 1024).spawn(move || loop {
            let n = Ereignis::eines(&[&beenden, &zeigen], u32::MAX);
            let _ = PostMessageW(Some(HWND(ziel as _)), if n == Some(0) { BEENDEN } else { ZEIGEN }, WPARAM(0), LPARAM(0));
            if n != Some(1) {
                break;
            }
        }).ok();

        if oeffnen {
            fenster_oeffnen();
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        Ok(())
    }
}

/// Programmzeichen für den Infobereich, passend zur Skalierung der Taskleiste.
fn symbol(farben: [u32; 3]) -> HICON {
    unsafe {
        let n = GetSystemMetrics(SM_CXSMICON).max(16);
        let p = zeichen::punkte(n as usize, farben, false);
        let maske = vec![0u8; (n as usize).div_ceil(16) * 2 * n as usize];
        CreateIcon(None, n, n, 1, 32, maske.as_ptr(), p.as_ptr()).unwrap_or_default()
    }
}

fn kopieren<const N: usize>(ziel: &mut [u16; N], text: &str) {
    for (z, c) in ziel[..N - 1].iter_mut().zip(text.encode_utf16()) {
        *z = c;
    }
}

impl App {
    fn eintrag(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.haupt, uID: 1, ..Default::default() }
    }

    fn umfang(&self) -> geraete::Umfang {
        let s = self.kern.stand();
        geraete::Umfang::von(&s.geraete, &s.k.geraete)
    }

    fn symbol_zeigen(&mut self) {
        let s = self.kern.status();
        let profil = PROFILE.iter().find(|p| p.0 == self.kern.stand().k.profil).map_or("", |p| sprache::name(p.1));
        let was = if self.umfang().kuehlung() { format!(" – {}", s.spiel.as_deref().unwrap_or(profil)) } else { String::new() };
        let text = format!("Frostwave{was}{}", if s.hinweise.is_empty() { "" } else { tx(" (Hinweise im Fenster)", " (see notes in the window)") });
        let neu = (s.spiel.is_some(), text);
        if self.symbol_da && neu == self.symbol_zustand {
            return;
        }
        let mut n = self.eintrag();
        n.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
        n.uCallbackMessage = SYMBOL;
        n.hIcon = self.symbole[neu.0 as usize];
        kopieren(&mut n.szTip, &neu.1);
        // Direkt nach der Anmeldung gibt es die Taskleiste noch nicht; dann klappt es beim nächsten Durchlauf
        self.symbol_da = unsafe { Shell_NotifyIconW(if self.symbol_da { NIM_MODIFY } else { NIM_ADD }, &n).as_bool() };
        self.symbol_zustand = neu;
    }

    fn benachrichtigen(&self, text: &str, warnung: bool) {
        let mut n = self.eintrag();
        n.uFlags = NIF_INFO;
        n.dwInfoFlags = if warnung { NIIF_WARNING } else { NIIF_NONE | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME };
        kopieren(&mut n.szInfoTitle, "Frostwave");
        kopieren(&mut n.szInfo, text);
        unsafe { drop(Shell_NotifyIconW(NIM_MODIFY, &n)) };
    }

    fn kuerzel_setzen(&mut self) {
        let an = self.kern.stand().k.tastenkuerzel;
        if an == self.kuerzel {
            return;
        }
        self.kuerzel = an;
        for i in 0..5 {
            unsafe {
                if an {
                    if RegisterHotKey(Some(self.haupt), i, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F5.0 as u32 + i as u32).is_err() {
                        self.kern.log(&tf!("Hinweis Strg+Alt+F{} ist schon von einem anderen Programm belegt", "Note Ctrl+Alt+F{} is already used by another program", i + 5));
                    }
                } else {
                    let _ = UnregisterHotKey(Some(self.haupt), i);
                }
            }
        }
    }

    /// Ändert Einstellungen von außerhalb des Fensters (Symbolmenü, Tastenkürzel).
    fn aendern(&mut self, f: impl Fn(&mut konfig::Konfig)) {
        let mut k = self.fenster.as_ref().map_or_else(|| self.kern.stand().k.clone(), |x| x.ansicht.k.clone());
        f(&mut k);
        self.anwenden(k.clone());
        if let Some(x) = &mut self.fenster {
            (x.ansicht.k, x.ansicht.geaendert) = (k, false);
            x.titelleiste();
            x.neu_zeichnen();
        }
    }

    fn anwenden(&mut self, k: konfig::Konfig) {
        self.kern.uebernehmen(k);
        if let Err(e) = self.kern.speichern() {
            self.kern.log(&tf!("FEHLER {e}", "ERROR {e}"));
            self.benachrichtigen(&e, true);
        }
        self.kuerzel_setzen();
        self.symbol_zeigen();
    }

    /// Offene Änderungen aus dem Fenster übernehmen.
    fn fensterwerte_anwenden(&mut self) {
        if let Some(k) = self.fenster.as_mut().and_then(|f| std::mem::take(&mut f.ansicht.geaendert).then(|| f.ansicht.k.clone())) {
            self.anwenden(k);
        }
    }
}

unsafe extern "system" fn haupt_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        SYMBOL => match lp.0 as u32 {
            WM_LBUTTONUP => fenster_oeffnen(),
            WM_RBUTTONUP => menue(h),
            _ => {}
        },
        ZEIGEN => fenster_oeffnen(),
        BEENDEN => PostQuitMessage(0),
        MELDUNG => drop(mit(|a| a.kern.meldungen_holen().iter().for_each(|t| a.benachrichtigen(t, true)))),
        WM_TIMER if wp.0 == T_RUHE => {
            let _ = KillTimer(Some(h), T_RUHE);
            if mit(|a| a.fenster.is_none()) == Some(true) {
                system::speicher_zurueckgeben();
            }
        }
        WM_TIMER => drop(mit(|a| a.symbol_zeigen())),
        WM_HOTKEY => {
            mit(|a| {
                let (n, u) = (wp.0, a.umfang());
                if !(if n < 4 { u.kuehlung() } else { u.licht }) {
                    return;
                }
                a.aendern(|k| if n < 4 { k.profil = PROFILE[n].0 } else { k.licht_an = !k.licht_an });
                let k = &a.kern.stand().k;
                let text = if n < 4 { tf!("Profil {}", "Profile {}", sprache::name(PROFILE[n].1)) } else { tf!("Beleuchtung {}", "Lighting {}", if k.licht_an { tx("an", "on") } else { tx("aus", "off") }) };
                a.benachrichtigen(&text, false);
            });
        }
        WM_WTSSESSION_CHANGE => {
            const GESPERRT: usize = 7;
            const ENTSPERRT: usize = 8;
            if matches!(wp.0, GESPERRT | ENTSPERRT) {
                mit(|a| {
                    a.kern.gesperrt.store(wp.0 == GESPERRT, Relaxed);
                    a.kern.lage_geaendert();
                });
            }
        }
        WM_POWERBROADCAST => {
            const EINSTELLUNG: usize = 0x8013;
            const AUFGEWACHT: usize = 0x12;
            if wp.0 == EINSTELLUNG && lp.0 != 0 {
                let aus = (*(lp.0 as *const POWERBROADCAST_SETTING)).Data[0] == 0;
                mit(|a| {
                    a.kern.bildschirm_aus.store(aus, Relaxed);
                    a.kern.lage_geaendert();
                });
            } else if wp.0 == AUFGEWACHT {
                mit(|a| a.kern.nach_standby());
            }
            return LRESULT(1);
        }
        WM_ENDSESSION if wp.0 != 0 => {
            // Windows beendet das Programm gleich nach dieser Nachricht
            if let Some(a) = APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.take())) {
                a.kern.stopp(a.faeden);
            }
        }
        WM_DESTROY => drop(mit(|a| Shell_NotifyIconW(NIM_DELETE, &a.eintrag()))),
        _ => {
            if mit(|a| a.taskleiste_neu == m).unwrap_or(false) {
                mit(|a| {
                    a.symbol_da = false;
                    a.symbol_zeigen();
                });
            }
            return DefWindowProcW(h, m, wp, lp);
        }
    }
    LRESULT(0)
}

unsafe fn menue(h: HWND) {
    let Some((k, u)) = mit(|a| (a.kern.stand().k.clone(), a.umfang())) else { return };
    let Ok(m) = CreatePopupMenu() else { return };
    let punkt = |id: usize, text: &str, an: bool| drop(AppendMenuW(m, if an { MF_CHECKED } else { MF_STRING }, id, &HSTRING::from(text)));
    punkt(1, tx("Öffnen", "Open"), false);
    if u.kuehlung() {
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        for (i, p) in PROFILE.iter().enumerate() {
            punkt(10 + i, sprache::name(p.1), p.0 == k.profil);
        }
    }
    if u.licht {
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        punkt(2, tx("Beleuchtung", "Lighting"), k.licht_an);
    }
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
    punkt(3, tx("Beenden", "Quit"), false);
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = SetForegroundWindow(h); // sonst schließt sich das Menü nicht beim Klick daneben
    let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None).0 as usize;
    let _ = DestroyMenu(m);
    match n {
        1 => fenster_oeffnen(),
        2 => drop(mit(|a| a.aendern(|k| k.licht_an = !k.licht_an))),
        3 => {
            fenster_schliessen();
            PostQuitMessage(0);
        }
        10..=13 => drop(mit(|a| a.aendern(|k| k.profil = PROFILE[n - 10].0))),
        _ => {}
    }
}

// ---- Fenster ----

fn fenster_oeffnen() {
    unsafe {
        if let Some(Some(h)) = mit(|a| a.fenster.as_ref().map(|f| f.hwnd)) {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
            return;
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut i);
        let (mut dpi, mut dpi_y) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let f = |v: i32| v * dpi as i32 / 96;
        let platz = i.rcWork;
        let (b, h) = (f(1180).min(platz.right - platz.left), f(820).min(platz.bottom - platz.top));
        let (x, y) = ((platz.left + platz.right - b) / 2, (platz.top + platz.bottom - h) / 2);
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Frostwave"), w!("Frostwave"), WS_OVERLAPPEDWINDOW, x, y, b, h, None, None, GetModuleHandleW(None).ok().map(Into::into), None) else { return };
        let mut c = RECT::default();
        let _ = GetClientRect(hwnd, &mut c);
        let bereit = mit(|a| match Zeichner::neu(Some(hwnd), c.right as u32, c.bottom as u32, dpi as f32) {
            Ok(z) => {
                let ansicht = Ansicht::neu(a.kern.clone());
                let ui = Ui::neu(z, skins::skin(ansicht.k.skin));
                let mut f = Fenster { hwnd, ui, ansicht, dpi: dpi as f32, zieht: false, heiss: 0 };
                f.titelleiste();
                f.zeichnen();
                a.fenster = Some(f);
                a.kern.fenster_offen(true);
                true
            }
            Err(e) => {
                a.kern.log(&tf!("FEHLER Fenster: {e}", "ERROR Window: {e}"));
                false
            }
        });
        if bereit != Some(true) {
            let _ = DestroyWindow(hwnd);
            return;
        }
        SetTimer(Some(hwnd), T_STATUS, 1000, None);
        SetTimer(Some(hwnd), T_VORSCHAU, 50, None);
        SetTimer(Some(hwnd), T_FILM, 60, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Das Fenster wird beim Schließen ganz abgebaut, damit im Hintergrund kein Speicher belegt bleibt.
fn fenster_schliessen() {
    let h = mit(|a| {
        a.fensterwerte_anwenden();
        a.kern.fenster_offen(false);
        unsafe { SetTimer(Some(a.haupt), T_RUHE, 3000, None) };
        a.fenster.take().map(|f| f.hwnd)
    });
    if let Some(Some(h)) = h {
        unsafe { drop(DestroyWindow(h)) };
    }
}

impl Fenster {
    fn neu_zeichnen(&self) {
        unsafe { drop(InvalidateRect(Some(self.hwnd), None, false)) };
    }

    fn titelleiste(&self) {
        let s = skins::skin(self.ansicht.k.skin);
        let bgr = |c: u32| c >> 16 & 0xFF | c & 0xFF00 | (c & 0xFF) << 16;
        let dunkel = BOOL::from(!s.hell);
        let rahmen = COLORREF(bgr(s.rahmen));
        unsafe {
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dunkel as *const BOOL).cast(), 4);
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_CAPTION_COLOR, (&rahmen as *const COLORREF).cast(), 4);
        }
    }

    fn pixel(&self) -> (u32, u32) {
        let mut c = RECT::default();
        unsafe { drop(GetClientRect(self.hwnd, &mut c)) };
        (c.right.max(1) as u32, c.bottom.max(1) as u32)
    }

    fn zeichnen(&mut self) {
        let skin = self.ansicht.k.skin;
        let pixel = self.pixel();
        let schon = std::mem::take(&mut self.ansicht.geaendert);
        // Ändert sich beim Zeichnen etwas, zeigt erst das nächste Bild den neuen Stand
        for _ in 0..3 {
            unsafe { self.ui.z.ziel.BeginDraw() };
            self.ansicht.zeichnen(&mut self.ui, pixel, self.dpi / 96.0, self.zieht);
            if unsafe { self.ui.z.ziel.EndDraw(None, None) }.is_err() {
                self.erneuern();
                break;
            }
            if !self.ui.nochmal {
                break;
            }
        }
        if skin != self.ansicht.k.skin {
            self.titelleiste();
        }
        unsafe {
            // Nur eine neue Änderung startet die Wartezeit, nicht jedes Neuzeichnen: sonst hielte eine bewegte Maus das Speichern auf
            let neu = self.ansicht.geaendert;
            self.ansicht.geaendert |= schon;
            if neu {
                // Kurz warten: beim Ziehen eines Reglers soll nicht jede Zwischenstufe an die Geräte gehen
                SetTimer(Some(self.hwnd), T_ANWENDEN, 250, None);
            }
            if self.ansicht.auftrag.is_some() {
                let _ = PostMessageW(Some(self.hwnd), AUFTRAG, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// Nach dem Verlust der Zeichenfläche alles neu anlegen.
    fn erneuern(&mut self) {
        let (b, h) = self.pixel();
        self.ansicht.vergessen();
        if let Ok(z) = Zeichner::neu(Some(self.hwnd), b, h, self.dpi) {
            self.ui.z = z;
            self.neu_zeichnen();
        }
    }

    /// Animation für das Display der Tastatur; nur solange jemand hinschaut
    fn filmvorschau(&mut self) {
        if !self.zieht && unsafe { GetForegroundWindow() } == self.hwnd && !unsafe { IsIconic(self.hwnd).as_bool() } && self.ansicht.filmvorschau() {
            self.neu_zeichnen();
        }
    }

    fn vorschau(&mut self) {
        if self.ansicht.vorschau.is_none() || unsafe { IsIconic(self.hwnd).as_bool() } {
            return;
        }
        unsafe {
            self.ui.z.ziel.BeginDraw();
            self.ansicht.vorschau_zeichnen(&mut self.ui);
            if self.ui.z.ziel.EndDraw(None, None).is_err() {
                self.erneuern();
            }
        }
    }
}

unsafe extern "system" fn fenster_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let punkt = || ((lp.0 & 0xFFFF) as i16 as f32, (lp.0 >> 16 & 0xFFFF) as i16 as f32);
    let f = |tun: &mut dyn FnMut(&mut Fenster)| drop(mit(|a| a.fenster.as_mut().map(|f| tun(f))));
    match m {
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
            f(&mut |f| f.zeichnen());
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => f(&mut |f| {
            let (b, h) = f.pixel();
            f.ui.z.groesse(b, h, f.dpi);
            f.neu_zeichnen();
        }),
        WM_ENTERSIZEMOVE => f(&mut |f| f.zieht = true),
        WM_EXITSIZEMOVE => f(&mut |f| {
            f.zieht = false;
            f.neu_zeichnen();
        }),
        WM_GETMINMAXINFO => {
            let dpi = GetDpiForWindow(h).max(96) as i32;
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 1080 * dpi / 96, y: 600 * dpi / 96 };
        }
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            f(&mut |f| f.dpi = (wp.0 & 0xFFFF) as f32);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_MOUSEMOVE => f(&mut |f| {
            let s = f.dpi / 96.0;
            f.ui.e.maus = (punkt().0 / s, punkt().1 / s);
            let heiss = f.ui.unter(f.ui.e.maus);
            if heiss != f.heiss || f.ui.zieht() {
                f.heiss = heiss;
                f.neu_zeichnen();
            }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
        }),
        WM_MOUSELEAVE => f(&mut |f| {
            f.ui.e.maus = (-1.0, -1.0);
            f.heiss = 0;
            f.neu_zeichnen();
        }),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP => {
            let unten = m != WM_LBUTTONUP;
            if unten {
                SetCapture(h);
            } else {
                let _ = ReleaseCapture();
            }
            // Sofort zeichnen, damit kein schneller Klick mit dem nächsten zusammenfällt
            f(&mut |f| {
                let s = f.dpi / 96.0;
                f.ui.e.maus = (punkt().0 / s, punkt().1 / s);
                (f.ui.e.druck, f.ui.e.los) = (unten, !unten);
                f.zeichnen();
            });
        }
        WM_MOUSEWHEEL => f(&mut |f| {
            f.ui.scroll -= (wp.0 >> 16 & 0xFFFF) as i16 as f32 * 0.6;
            f.neu_zeichnen();
        }),
        WM_KEYDOWN => f(&mut |f| {
            f.ui.e.taste = wp.0 as u16;
            f.ui.e.umschalt = GetKeyState(VK_SHIFT.0 as i32) < 0;
            match wp.0 as u16 {
                33 => f.ui.scroll -= 400.0,
                34 => f.ui.scroll += 400.0,
                // Buchstaben und Ziffern kommen gleich als WM_CHAR
                t if !matches!(t, taste::TAB | taste::ENTER | taste::ESC | taste::LEER | taste::LINKS..=taste::RUNTER | taste::ZURUECK | taste::ENTF) => return,
                t if t == taste::ESC && !f.ui.tippt() => return drop(PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0))),
                _ => {}
            }
            f.zeichnen();
        }),
        WM_CHAR => f(&mut |f| {
            // Außerhalb eines Eingabefelds bedient die Leertaste Knöpfe
            if let Some(z) = char::from_u32(wp.0 as u32).filter(|z| !z.is_control() && (*z != ' ' || f.ui.tippt())) {
                f.ui.e.zeichen = Some(z);
                f.zeichnen();
            }
        }),
        WM_TIMER => match wp.0 {
            T_VORSCHAU => f(&mut |f| f.vorschau()),
            T_FILM => f(&mut |f| f.filmvorschau()),
            T_ANWENDEN => {
                let _ = KillTimer(Some(h), T_ANWENDEN);
                mit(|a| a.fensterwerte_anwenden());
            }
            _ => f(&mut |f| {
                if !IsIconic(h).as_bool() {
                    f.ansicht.status = f.ansicht.kern.status();
                    f.ansicht.verlauf = f.ansicht.kern.verlauf();
                    if f.ansicht.seite == seiten::EINGABE {
                        f.ansicht.kern.eingabe_ansehen();
                    }
                    f.neu_zeichnen();
                }
            }),
        },
        AUFTRAG => auftrag(h),
        WM_CLOSE => fenster_schliessen(),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

/// Öffnet den gewünschten Dialog. Währenddessen darf das Programm nicht ausgeliehen sein, denn er verarbeitet Nachrichten.
unsafe fn auftrag(h: HWND) {
    let Some(Some(auftrag)) = mit(|a| a.fenster.as_mut().and_then(|f| f.ansicht.auftrag.take())) else { return };
    if auftrag == Auftrag::Uebertragen {
        let frage = tx("Die Animation wird in den Bildspeicher der Tastatur übertragen und ersetzt das eigene Bild, das dort liegt.\n\nDas dauert etwa 20 Sekunden. Lass die Tastatur so lange eingeschaltet. Das synchrone Licht der Tastatur pausiert dabei. Bricht die Übertragung ab, kann das Display schwarz bleiben, bis du die Tastatur aus- und wieder einschaltest.\n\nJetzt übertragen?", "The animation is sent to the picture memory of the keyboard and replaces the custom picture stored there.\n\nThis takes about 20 seconds. Keep the keyboard switched on. Its synced lighting pauses meanwhile. If the transfer is interrupted, the display may stay black until you switch the keyboard off and on again.\n\nTransfer now?");
        if MessageBoxW(Some(h), &HSTRING::from(frage), w!("Frostwave"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
            mit(|a| {
                if let Some(f) = a.fenster.as_mut() {
                    f.ansicht.film_uebertragen();
                    f.neu_zeichnen();
                }
                a.fensterwerte_anwenden();
            });
        }
        return;
    }
    if auftrag == Auftrag::Koppeln {
        let verbinden = mit(|a| a.fenster.as_ref().and_then(|f| f.ansicht.koppelwahl.as_ref().map(|w| w.1))).flatten().unwrap_or(false);
        let frage = if verbinden {
            tx("Diese Lüfter waren mit einem anderen Controller gekoppelt, der gerade nicht zu empfangen ist.\n\nÜbernimm sie nur, wenn es deine sind. Sonst verliert jemand in der Nähe die Steuerung seiner Lüfter.\n\nJetzt mit diesem PC koppeln?", "These fans were paired with another controller that is out of reach right now.\n\nOnly take them over if they are yours. Otherwise someone nearby loses control of their fans.\n\nPair with this PC now?")
        } else {
            tx("Frostwave steuert diese Lüfter danach nicht mehr, auch nicht beim Spielen. Wie schnell sie sich dann drehen, bestimmen sie selbst. Achte auf die Temperaturen.\n\nDu kannst sie jederzeit hier wieder koppeln.\n\nJetzt entkoppeln?", "Frostwave will no longer control these fans, not even while you play. They then decide on their own how fast they spin. Keep an eye on the temperatures.\n\nYou can pair them again here at any time.\n\nUnpair now?")
        };
        let ja = MessageBoxW(Some(h), &HSTRING::from(frage), w!("Frostwave"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES;
        mit(|a| {
            if let Some(f) = a.fenster.as_mut() {
                if ja { f.ansicht.koppeln() } else { f.ansicht.koppelwahl = None }
                f.neu_zeichnen();
            }
        });
        return;
    }
    let editor = |datei: &std::path::Path| {
        let parameter = weit(&format!("\"{}\"", datei.display()));
        ShellExecuteW(Some(h), w!("open"), w!("notepad.exe"), PCWSTR(parameter.as_ptr()), None, SW_SHOWNORMAL);
    };
    let warnen = |text: &str| drop(MessageBoxW(Some(h), &HSTRING::from(text), w!("Frostwave"), MB_ICONWARNING));
    if auftrag == Auftrag::Protokoll {
        if let Some(datei) = mit(|a| a.kern.logdatei()) {
            editor(&datei);
        }
        return;
    }
    if auftrag == Auftrag::Bericht {
        let Some(Some((datei, text))) = mit(|a| a.fenster.as_ref().map(|f| (a.kern.datei(bericht::DATEI), f.ansicht.berichtstext().0))) else { return };
        if let Err(e) = std::fs::write(&datei, text) {
            return warnen(&tf!("Der Bericht ließ sich nicht schreiben: {e}", "The report could not be written: {e}"));
        }
        editor(&datei);
        mit(|a| a.fenster.as_mut().map(|f| {
            f.ansicht.bericht = seiten::Berichtstand::Gezeigt;
            f.neu_zeichnen();
        }));
        return;
    }
    if auftrag == Auftrag::BerichtSenden {
        let Some(Some((datei, adresse))) = mit(|a| a.fenster.as_ref().map(|f| (a.kern.datei(bericht::DATEI), f.ansicht.berichtstext().1))) else { return };
        let Some(text) = bericht::lesen(&datei) else {
            return warnen(tx("Der Bericht ist leer oder fehlt. Bitte noch einmal ansehen.", "The report is empty or missing. Please view it again."));
        };
        if let Err(e) = bericht::in_zwischenablage(h, &text) {
            return warnen(&tf!("Der Bericht ließ sich nicht kopieren: {e}", "The report could not be copied: {e}"));
        }
        if bericht::im_browser(&adresse).is_err() {
            warnen(tx("Der Browser ließ sich nicht öffnen. Der Bericht ist kopiert. Öffne selbst github.com/t0m5d1n3r/frostwave/issues/new/choose und wähle „Device report“.", "The browser could not be opened. The report has been copied. Please open github.com/t0m5d1n3r/frostwave/issues/new/choose yourself and pick “Device report”."));
        }
        mit(|a| a.fenster.as_mut().map(|f| {
            f.ansicht.bericht = seiten::Berichtstand::Kopiert;
            f.neu_zeichnen();
        }));
        return;
    }
    let getrennt = netz::verbinden();
    if !getrennt.is_empty() {
        mit(|a| a.kern.log(&tf!("Hinweis Netzlaufwerke nicht verbunden: {}", "Note Network drives not connected: {}", getrennt.join(", "))));
    }
    let Some(pfad) = datei_waehlen(h, auftrag) else { return };
    if auftrag == Auftrag::Film {
        let meldung = mit(|a| {
            let f = a.fenster.as_mut()?;
            let e = f.ansicht.film_laden(&PathBuf::from(&pfad)).err();
            f.neu_zeichnen();
            e
        });
        if let Some(Some(e)) = meldung {
            MessageBoxW(Some(h), &HSTRING::from(e), w!("Frostwave"), MB_ICONWARNING);
        }
        return;
    }
    if auftrag == Auftrag::Bild {
        let meldung = mit(|a| {
            let ziel = a.kern.bilddatei();
            let f = a.fenster.as_mut()?;
            if let Err(e) = f.ansicht.bild_uebernehmen(&PathBuf::from(&pfad), &ziel) {
                return Some(e);
            }
            f.titelleiste();
            f.neu_zeichnen();
            a.fensterwerte_anwenden();
            None
        });
        if let Some(Some(e)) = meldung {
            MessageBoxW(Some(h), &HSTRING::from(e), w!("Frostwave"), MB_ICONWARNING);
        }
        return;
    }
    let exe = pfad.rsplit('\\').next().unwrap_or("").to_string();
    mit(|a| {
        let Some(f) = a.fenster.as_mut() else { return };
        let k = &mut f.ansicht.k;
        let dazu = |liste: &mut Vec<String>, neu: String| if !liste.iter().any(|x| x.eq_ignore_ascii_case(&neu)) { liste.push(neu) };
        match auftrag {
            Auftrag::Ordner => dazu(&mut k.spieleordner, pfad),
            Auftrag::Spiel => dazu(&mut k.zusaetzliche_spiele, exe),
            Auftrag::KeinSpiel => dazu(&mut k.kein_spiel, exe),
            _ => drop(k.spielwerte.insert(exe.to_lowercase(), Spielwerte { upm: k.spiel_luefter_upm, pumpe: k.spiel_pumpe_prozent })),
        }
        f.ansicht.geaendert = true;
        a.fensterwerte_anwenden();
        a.fenster.as_ref().unwrap().neu_zeichnen();
    });
}

unsafe fn datei_waehlen(h: HWND, art: Auftrag) -> Option<String> {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let art_name = HSTRING::from(if matches!(art, Auftrag::Bild | Auftrag::Film) { tx("Bilder", "Pictures") } else { tx("Programme", "Programs") });
    let waehlen = || -> windows::core::Result<String> {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        if art == Auftrag::Ordner {
            d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
        } else if art == Auftrag::Film {
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(art_name.as_ptr()), pszSpec: w!("*.gif;*.png;*.jpg;*.jpeg;*.bmp;*.webp") }])?;
        } else if art == Auftrag::Bild {
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(art_name.as_ptr()), pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.gif;*.tif;*.tiff;*.heic;*.avif") }])?;
        } else {
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(art_name.as_ptr()), pszSpec: w!("*.exe") }])?;
        }
        d.Show(Some(h))?;
        let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(text)
    };
    let e = waehlen().ok().filter(|t| !t.is_empty());
    CoUninitialize();
    e
}

// ---- Prüfhilfen ----

/// Zeichnet eine Seite mit Beispielwerten in eine BMP-Datei, ohne die Hardware anzufassen.
fn bild_ausgeben(datei: &str, seite: usize, skin: usize, hoehe: usize, einzeln: bool) {
    let sprache = if std::env::args().any(|a| a == "--englisch") { Sprache::Englisch } else { Sprache::Deutsch };
    sprache::setzen(sprache);
    if let Some(n) = std::env::args().skip_while(|x| x != "--installer").nth(1).and_then(|n| n.parse().ok()) {
        let (gb, gh) = einrichten::GROESSE;
        let e = in_bild(gb, gh, |z| unsafe {
            let (mut a, mut ui) = (einrichten::Ansicht::muster(n), Ui::neu(z, skins::skin(skins::SETUP)));
            ui.z.ziel.BeginDraw();
            a.zeichnen(&mut ui, (gb as u32, gh as u32), 1.0);
            ui.z.ziel.EndDraw(None, None)
        });
        return bmp_schreiben(datei, gb, gh, e);
    }
    let (b, h) = (1164usize, hoehe);
    let zahl = |name: &str| std::env::args().skip_while(|x| x != name).nth(1).and_then(|n| n.parse::<f32>().ok());
    // Nur der Hintergrund, auf Wunsch größer
    if let Some(m) = zahl("--nackt") {
        let (b, h) = ((b as f32 * m) as usize, (h as f32 * m) as usize);
        let p = skins::hintergrund(skins::skin(skin), b, h, m);
        return bmp_schreiben(datei, b, h, Ok(p.iter().flat_map(|p| p.to_le_bytes()).collect()));
    }
    // Eigener Ordner je Aufruf, damit mehrere gleichzeitig laufen können
    let ordner = std::env::temp_dir().join(format!("frostwave-bild-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&ordner);
    let kern = Kern::neu(ordner.clone());
    sprache::setzen(sprache);
    let zeit = std::time::Instant::now();
    let ergebnis = in_bild(b, h, |z| {
        unsafe {
            let ziel = kern.bilddatei();
            let mut a = Ansicht::neu(kern);
            if let Some(b) = std::env::args().skip_while(|x| x != "--eigenes").nth(1) {
                if let Err(e) = a.bild_uebernehmen(&PathBuf::from(b), &ziel) {
                    let _ = std::fs::write(format!("{datei}.fehler.txt"), e);
                }
            }
            (a.seite, a.k.skin, a.k.synchron, a.k.sprache) = (seite, skin, !einzeln, sprache);
            a.status.gruppen = vec![("01:0a".into(), 3, vec![812, 805, 799]), ("02:0b".into(), 3, vec![801, 808, 811])];
            (a.status.cpu, a.status.pumpe_upm, a.status.pumpe_soll, a.status.luefter_soll) = (Some(47), Some(1523), 25, 800);
            a.status.geraete = geraete::muster();
            a.k.grafik.luefter = [konfig::Luefterart::Automatik, konfig::Luefterart::Fest, konfig::Luefterart::Kurve][zahl("--grafik").unwrap_or(2.0) as usize % 3];
            let bereich = |min, max, schritt, normal, einheit| Some(uebertakten::Spielraum { min, max, schritt, normal, einheit });
            a.status.grafik = Some(kern::Grafikstand {
                werte: grafik::Werte { temperatur: Some(52), auslastung: Some(23), takt: Some(1695), speichertakt: Some(9751), watt: Some(118), leistung: None, speicher: Some((5210, 24576)), luefter: Some(38), upm: Some(1120) },
                grenzen: grafik::Grenzen { luefter: 2, prozent: (30, 100), leistung: Some((350_000, 100_000, 400_000)), takt: [bereich(-1000, 1000, 5, 0, "MHz"), bereich(-1000, 3000, 25, 0, "MHz"), None, bereich(-18, 8, 1, 83, "°C")], hoechstens: Some((700, 2100)), ..Default::default() },
                soll: Some(38),
            });
            if std::env::args().any(|x| x == "--takt") {
                let t = konfig::Taktung { kern: 120, speicher: 600, hoechstens: 1890, ..Default::default() };
                (a.k.grafik.takt, a.k.grafik.takt_verstanden, a.status.takt) = (t, true, kern::Taktstand::An(t));
            }
            a.status.eingaben = eingabe::muster();
            (a.status.anzeige, a.status.akku, a.k.anzeige.werte) = (vec![(0, Some(47)), (3, Some(52))], Some(82), vec![0, 3]);
            if std::env::args().any(|x| x == "--fremd") {
                // So sieht es auf einem PC ohne die Geräte des Entwicklers aus
                a.status.geraete.retain(|g| g.id.contains(':'));
                a.status.geraete.push(geraete::Geraet { id: geraete::GRAFIK.into(), art: geraete::Art::Grafik, name: "AMD Radeon RX 7800 XT".into(), weg: geraete::Weg::Messen });
                a.status.grafik = Some(kern::Grafikstand { werte: grafik::Werte { temperatur: Some(55), leistung: Some(34), upm: Some(0), takt: Some(2124), ..Default::default() }, ..Default::default() });
                a.status.geraete.insert(0, geraete::Geraet { id: "hid:1b1c:0c10".into(), art: geraete::Art::Luefter, name: "Corsair Commander Pro".into(), weg: geraete::Weg::Steuerung });
                a.k.geraete.insert("hid:1b1c:0c10".into(), true);
                a.status.gruppen = vec![("hid:1b1c:0c10:0".into(), 1, vec![912]), ("hid:1b1c:0c10:1".into(), 1, vec![905])];
                (a.status.cpu, a.status.pumpe_upm) = (None, None);
            }
            if std::env::args().any(|x| x == "--leer") {
                // Ein PC, auf dem Frostwave nur erkennt, aber nichts steuern kann
                a.status.geraete = vec![geraete::Geraet { id: geraete::BOARD.into(), art: geraete::Art::Mainboard, name: "MSI MAG B650 TOMAHAWK".into(), weg: geraete::Weg::Erkannt }, geraete::Geraet { id: "hid:3434:0361".into(), art: geraete::Art::Tastatur, name: "Keychron Q6".into(), weg: geraete::Weg::Erkannt }];
                (a.status.gruppen, a.status.cpu, a.status.pumpe_upm, a.status.grafik, a.status.eingaben) = (vec![], None, None, None, vec![]);
            }
            // Beispiele statt der echten Hardware dieses PCs
            let _ = a.hardware.set(bericht::muster());
            if std::env::args().any(|x| x == "--neu") {
                a.status.freie = [("9c:41", 3, luefter::Herkunft::Frei), ("07:d2", 1, luefter::Herkunft::Fremd), ("5e:b8", 4, luefter::Herkunft::Belegt)].map(|(n, anzahl, herkunft)| luefter::Freie { name: n.into(), anzahl, herkunft }).to_vec();
            }
            if std::env::args().any(|x| x == "--film") {
                a.k.anzeige.inhalt = konfig::Inhalt::Eigene;
            }
            if let Some(g) = std::env::args().skip_while(|x| x != "--gif").nth(1) {
                a.film_laden(&PathBuf::from(g)).unwrap_or_else(|e| drop(std::fs::write(format!("{datei}.fehler.txt"), e)));
            }
            a.standzeit = zahl("--zeit");
            a.k.spielwerte.insert(tx("beispiel.exe", "example.exe").into(), Spielwerte { upm: 1000, pumpe: 50 });
            let kalt = a.status.cpu.is_none();
            a.verlauf = (0..720).map(|i| {
                let last = if (250..520).contains(&i) { 1.0 } else { 0.0 };
                (if kalt { 0 } else { 46 + (last * 24.0 + (i as f64 / 9.0).sin() * 3.0) as i32 }, 800 + (last * 400.0) as i32, 1500 + (last * 1300.0) as i32, if a.status.grafik.is_some() { 41 + (last * 27.0 + (i as f64 / 14.0).sin() * 2.0) as i32 } else { 0 })
            }).collect();
            let mut ui = Ui::neu(z, skins::skin(skin));
            for n in 0..2 {
                if n == 1 && seite == 4 {
                    std::thread::sleep(std::time::Duration::from_millis(1200));
                }
                let t = std::time::Instant::now();
                ui.z.ziel.BeginDraw();
                a.zeichnen(&mut ui, (b as u32, h as u32), 1.0, false);
                ui.z.ziel.EndDraw(None, None)?;
                let _ = std::fs::write(format!("{datei}.{n}.txt"), format!("{:.1} ms, gesamt {:.1} ms", t.elapsed().as_secs_f64() * 1e3, zeit.elapsed().as_secs_f64() * 1e3));
            }
            Ok(())
        }
    });
    let _ = std::fs::remove_dir_all(ordner);
    bmp_schreiben(datei, b, h, ergebnis);
}

fn in_bild(b: usize, h: usize, zeichnen: impl FnOnce(Zeichner) -> windows::core::Result<()>) -> windows::core::Result<Vec<u8>> {
    unsafe {
        let z = Zeichner::neu(None, b as u32, h as u32, 96.0)?;
        let dc = CreateCompatibleDC(None);
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: b as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut punkte = std::ptr::null_mut();
        let bild = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut punkte, None, 0)?;
        SelectObject(dc, bild.into());
        z.an_dc(dc, b as i32, h as i32)?;
        zeichnen(z)?;
        let _ = GdiFlush();
        Ok(std::slice::from_raw_parts(punkte.cast::<u8>(), b * h * 4).to_vec())
    }
}

fn bmp_schreiben(datei: &str, b: usize, h: usize, ergebnis: windows::core::Result<Vec<u8>>) {
    let daten = match ergebnis {
        Ok(d) => d,
        Err(e) => return drop(std::fs::write(format!("{datei}.fehler.txt"), e.to_string())),
    };
    let mut kopf = b"BM".to_vec();
    kopf.extend([(54 + daten.len()) as u32, 0, 54, 40, b as u32, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, daten.len() as u32, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()));
    kopf.extend(daten);
    let _ = std::fs::write(datei, kopf);
}

/// Schreibt für den Gerätetest jede Sekunde den Zustand in eine Datei.
fn messwerte_schreiben(kern: Arc<Kern>, datei: String, zuschlag: i32) {
    use std::io::Write;
    let zeit = std::time::Instant::now();
    std::thread::spawn(move || {
        let Ok(mut f) = std::fs::File::create(datei) else { return };
        loop {
            if zeit.elapsed().as_secs() >= 24 {
                luefter::ZUSCHLAG.store(zuschlag, Relaxed);
            }
            let s = kern.status();
            let upm: Vec<_> = s.gruppen.iter().map(|g| &g.2).collect();
            let _ = writeln!(f, "{:5.1} s  CPU {:?}  Lüfter soll {} ist {upm:?}  Pumpe {} % {:?}  Drossel {:.2}  {} {:?}\r", zeit.elapsed().as_secs_f64(), s.cpu, s.luefter_soll, s.pumpe_soll, s.pumpe_upm, s.drossel, s.spiel.unwrap_or_default(), s.hinweise);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

/// Schreibt 12 Sekunden lang beide Temperaturwerte in eine Datei, ab Sekunde 3 unter Volllast.
fn fuehler_ausgeben(datei: &str) {
    let zeit = std::time::Instant::now();
    let mut text = String::new();
    match luefter::Pumpe::neu() {
        Ok(p) => std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
                s.spawn(|| {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    let mut x = 1.0f64;
                    while zeit.elapsed().as_secs() < 11 {
                        x = std::hint::black_box((x * 1.000001).sqrt() + 1.0);
                    }
                });
            }
            for _ in 0..24 {
                text += &format!("{:.1} s  Prozessor {:?}  Steuerung {:?}  Pumpe {:?}\r\n", zeit.elapsed().as_secs_f64(), p.cpu(), p.cpu_steuerung(), p.upm());
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        }),
        Err(e) => text = e,
    }
    let _ = std::fs::write(datei, text);
}

/// Schreibt alle Animationen in eine Datei, zum Vergleich mit der ersten Version.
fn effekte_ausgeben(datei: &str) {
    let mut f = vec![];
    for e in &effekte::ALLE {
        for tempo in [1, 3] {
            for rueckwaerts in [false, true] {
                let l = konfig::Licht { effekt: e.name.into(), tempo, rueckwaerts, helligkeit: 80, ..Default::default() };
                for a in [effekte::erzeugen(&l, 3), effekte::streifen(&l, 6, true), effekte::streifen(&l, 16, true), effekte::streifen(&l, 60, false)] {
                    let p = tinyuz::packen(&a.rgb);
                    f.extend((a.rgb.len() as u32).to_le_bytes());
                    f.extend(a.ms.to_le_bytes());
                    f.extend(&a.rgb);
                    f.extend((p.len() as u32).to_le_bytes());
                    f.extend(p);
                }
            }
        }
    }
    let _ = std::fs::write(datei, f);
}

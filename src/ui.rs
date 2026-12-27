//! Zeichenschicht und Bedienelemente. Gezeichnet wird mit Direct2D auf dem Prozessor: das braucht weder
//! Grafiktreiber noch Grafikspeicher und ist deshalb sofort da. Neu gezeichnet wird nur, wenn sich etwas ändert.

use crate::{effekte::Farbe, skins::*};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, hash::{DefaultHasher, Hash, Hasher}};
use windows::{
    core::{s, w, Interface, Result, GUID, HRESULT, HSTRING},
    Win32::{
        Foundation::{HMODULE, HWND, RECT},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC,
        },
        System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    },
};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub b: f32,
    pub h: f32,
}
pub fn r(x: f32, y: f32, b: f32, h: f32) -> R {
    R { x, y, b, h }
}
impl R {
    pub fn hat(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.b && p.1 >= self.y && p.1 < self.y + self.h
    }
    pub fn innen(&self, d: f32) -> R {
        r(self.x + d, self.y + d, self.b - 2.0 * d, self.h - 2.0 * d)
    }
    fn f(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.b, bottom: self.y + self.h }
    }
}

fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn farbe(t: Ton) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: t.0, g: t.1, b: t.2, a: t.3 }
}
pub fn ton(f: Farbe) -> Ton {
    Ton(f.r as f32 / 255.0, f.g as f32 / 255.0, f.b as f32 / 255.0, 1.0)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lage {
    Links,
    Mitte,
    Rechts,
}

const TEXTSCHRIFT: &str = "Segoe UI Variable Text";
const SYMBOLE: &str = "Segoe Fluent Icons";

/// So weit reicht der Schatten einer Karte
const SCHATTEN: f32 = 16.0;

pub struct Zeichner {
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    pub ziel: ID2D1RenderTarget,
    fenster: Option<ID2D1HwndRenderTarget>,
    pinsel: ID2D1SolidColorBrush,
    schriften: HashMap<(&'static str, u32, i32, Lage), IDWriteTextFormat>,
    /// Weichgezeichneter Hintergrund, fest am Fenster ausgerichtet
    milch: Option<ID2D1BitmapBrush>,
    /// Vorgerechneter Kartenschatten und Größe einer Ecke darin
    schatten: Option<(ID2D1Bitmap, f32)>,
    verlaeufe: RefCell<Vec<(Vec<Ton>, ID2D1GradientStopCollection)>>,
}

unsafe fn fabrik<T: Interface>(dll: windows::core::PCWSTR, name: windows::core::PCSTR, aufruf: impl Fn(*const c_void, &GUID, *mut *mut c_void) -> HRESULT) -> Result<T> {
    // Erst beim Öffnen des Fensters laden, damit das Programm im Hintergrund klein bleibt
    let modul: HMODULE = LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
    let f = GetProcAddress(modul, name).ok_or_else(windows::core::Error::from_thread)?;
    let mut p = std::ptr::null_mut();
    aufruf(f as *const c_void, &T::IID, &mut p).ok()?;
    Ok(T::from_raw(p))
}

impl Zeichner {
    pub fn neu(hwnd: Option<HWND>, breite: u32, hoehe: u32, dpi: f32) -> Result<Zeichner> {
        unsafe {
            let d2d: ID2D1Factory = fabrik(w!("d2d1.dll"), s!("D2D1CreateFactory"), |f, iid, p| {
                let f: extern "system" fn(u32, *const GUID, *const c_void, *mut *mut c_void) -> HRESULT = std::mem::transmute(f);
                f(0, iid, std::ptr::null(), p)
            })?;
            let dw: IDWriteFactory = fabrik(w!("dwrite.dll"), s!("DWriteCreateFactory"), |f, iid, p| {
                let f: extern "system" fn(u32, *const GUID, *mut *mut c_void) -> HRESULT = std::mem::transmute(f);
                f(0, iid, p)
            })?;
            let eigenschaften = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: dpi,
                dpiY: dpi,
                ..Default::default()
            };
            let fenster = match hwnd {
                Some(hwnd) => Some(d2d.CreateHwndRenderTarget(&eigenschaften, &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U { width: breite.max(1), height: hoehe.max(1) },
                    presentOptions: D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS | D2D1_PRESENT_OPTIONS_IMMEDIATELY,
                })?),
                None => None,
            };
            let ziel: ID2D1RenderTarget = match &fenster {
                Some(f) => f.cast()?,
                None => d2d.CreateDCRenderTarget(&eigenschaften)?.cast()?,
            };
            ziel.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let pinsel = ziel.CreateSolidColorBrush(&farbe(Ton(0.0, 0.0, 0.0, 1.0)), None)?;
            Ok(Zeichner { d2d, dw, ziel, fenster, pinsel, schriften: HashMap::new(), milch: None, schatten: None, verlaeufe: Default::default() })
        }
    }

    pub fn an_dc(&self, dc: HDC, breite: i32, hoehe: i32) -> Result<()> {
        unsafe { self.ziel.cast::<ID2D1DCRenderTarget>()?.BindDC(dc, &RECT { left: 0, top: 0, right: breite, bottom: hoehe }) }
    }

    pub fn groesse(&self, breite: u32, hoehe: u32, dpi: f32) {
        if let Some(f) = &self.fenster {
            unsafe {
                f.SetDpi(dpi, dpi);
                let _ = f.Resize(&D2D_SIZE_U { width: breite.max(1), height: hoehe.max(1) });
            }
        }
    }

    fn p(&self, t: Ton) -> &ID2D1SolidColorBrush {
        unsafe { self.pinsel.SetColor(&farbe(t)) };
        &self.pinsel
    }

    pub fn flaeche(&self, a: R, radius: f32, t: Ton) {
        unsafe {
            if radius <= 0.0 {
                self.ziel.FillRectangle(&a.f(), self.p(t));
            } else {
                self.ziel.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.f(), radiusX: radius, radiusY: radius }, self.p(t));
            }
        }
    }
    pub fn rahmen(&self, a: R, radius: f32, t: Ton, dicke: f32) {
        unsafe { self.ziel.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.innen(0.5).f(), radiusX: radius, radiusY: radius }, self.p(t), dicke, None) };
    }
    pub fn kreis(&self, x: f32, y: f32, radius: f32, t: Ton) {
        unsafe { self.ziel.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: radius, radiusY: radius }, self.p(t)) };
    }
    pub fn oval(&self, a: R, t: Ton) {
        unsafe { self.ziel.FillEllipse(&D2D1_ELLIPSE { point: v(a.x + a.b / 2.0, a.y + a.h / 2.0), radiusX: a.b / 2.0, radiusY: a.h / 2.0 }, self.p(t)) };
    }
    pub fn linie(&self, a: (f32, f32), b: (f32, f32), t: Ton, dicke: f32) {
        unsafe { self.ziel.DrawLine(v(a.0, a.1), v(b.0, b.1), self.p(t), dicke, None) };
    }

    pub fn vieleck(&self, punkte: &[(f32, f32)], geschlossen: bool, fuellung: Option<Ton>, strich: Option<(Ton, f32)>) {
        let zeichnen = || -> Result<()> {
            unsafe {
                let g = self.d2d.CreatePathGeometry()?;
                let s = g.Open()?;
                s.BeginFigure(v(punkte[0].0, punkte[0].1), if fuellung.is_some() { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                let weitere: Vec<Vector2> = punkte[1..].iter().map(|p| v(p.0, p.1)).collect();
                s.AddLines(&weitere);
                s.EndFigure(if geschlossen { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                s.Close()?;
                if let Some(t) = fuellung {
                    self.ziel.FillGeometry(&g, self.p(t), None);
                }
                if let Some((t, d)) = strich {
                    self.ziel.DrawGeometry(&g, self.p(t), d, None);
                }
                Ok(())
            }
        };
        if punkte.len() > 1 {
            let _ = zeichnen();
        }
    }

    fn verlaufspinsel(&self, a: R, toene: &[Ton], senkrecht: bool) -> Result<ID2D1LinearGradientBrush> {
        unsafe {
            let mut fertig = self.verlaeufe.borrow_mut();
            let s = match fertig.iter().find(|v| v.0 == toene) {
                Some(v) => v.1.clone(),
                None => {
                    let stufen: Vec<_> = toene.iter().enumerate().map(|(i, t)| D2D1_GRADIENT_STOP { position: i as f32 / (toene.len() - 1) as f32, color: farbe(*t) }).collect();
                    let s = self.ziel.CreateGradientStopCollection(&stufen, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                    // Der Farbwähler erzeugt laufend neue Töne; deshalb nicht unbegrenzt sammeln
                    if fertig.len() >= 40 {
                        fertig.clear();
                    }
                    fertig.push((toene.to_vec(), s.clone()));
                    s
                }
            };
            let ende = if senkrecht { v(a.x, a.y + a.h) } else { v(a.x + a.b, a.y) };
            self.ziel.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v(a.x, a.y), endPoint: ende }, None, &s)
        }
    }

    /// Verlauf von links nach rechts oder von oben nach unten.
    pub fn verlauf(&self, a: R, radius: f32, toene: &[Ton], senkrecht: bool) {
        if let Ok(p) = self.verlaufspinsel(a, toene, senkrecht) {
            unsafe { self.ziel.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.f(), radiusX: radius, radiusY: radius }, &p) };
        }
    }

    /// Feine Kante, die nach unten ausläuft, als käme das Licht von oben.
    pub fn lichtkante(&self, a: R, radius: f32, oben: Ton, unten: Ton) {
        if let Ok(p) = self.verlaufspinsel(a, &[oben, unten], true) {
            unsafe { self.ziel.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.innen(0.5).f(), radiusX: radius, radiusY: radius }, &p, 1.0, None) };
        }
    }

    /// Füllt die Fläche unter einer Kurve mit einem auslaufenden Farbton.
    pub fn unter_kurve(&self, punkte: &[(f32, f32)], unten: f32, t: Ton) {
        let zeichnen = || -> Result<()> {
            unsafe {
                let g = self.d2d.CreatePathGeometry()?;
                let s = g.Open()?;
                let letzter = punkte[punkte.len() - 1];
                s.BeginFigure(v(punkte[0].0, unten), D2D1_FIGURE_BEGIN_FILLED);
                let weitere: Vec<Vector2> = punkte.iter().map(|p| v(p.0, p.1)).chain([v(letzter.0, unten)]).collect();
                s.AddLines(&weitere);
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
                s.Close()?;
                let oben = punkte.iter().fold(unten, |m, p| m.min(p.1));
                let p = self.verlaufspinsel(r(0.0, oben, 1.0, (unten - oben).max(1.0)), &[t, t.mit(0.0)], true)?;
                self.ziel.FillGeometry(&g, &p, None);
                Ok(())
            }
        };
        if punkte.len() > 1 {
            let _ = zeichnen();
        }
    }

    /// Legt die fertig getönte Kartenfläche in voller Auflösung fest; sie wird danach nur noch kopiert.
    pub fn milch_setzen(&mut self, bild: Option<&[u32]>, pixel: (u32, u32), massstab: f32) {
        self.milch = bild.and_then(|p| unsafe {
            let bild = self.bild_erzeugen(p, pixel.0 as usize, pixel.1 as usize)?;
            let e = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            let pinsel = self.ziel.CreateBitmapBrush(&bild, Some(&e), None).ok()?;
            pinsel.SetTransform(&Matrix3x2 { M11: 1.0 / massstab, M12: 0.0, M21: 0.0, M22: 1.0 / massstab, M31: 0.0, M32: 0.0 });
            Some(pinsel)
        });
    }
    /// Füllt mit getöntem Milchglas, ohne dieses mit der Ersatzfarbe.
    pub fn milchflaeche(&self, a: R, radius: f32, ersatz: Ton) {
        match &self.milch {
            Some(p) => unsafe { self.ziel.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.f(), radiusX: radius, radiusY: radius }, p) },
            None => self.flaeche(a, radius, ersatz),
        }
    }

    /// Rechnet den weichen Schatten einer Karte vor: Ecken und Kanten in einem kleinen Bild.
    pub fn schatten_setzen(&mut self, radius: f32, hell: bool) {
        let ecke = (SCHATTEN + radius + 5.0).ceil();
        let n = ecke as usize * 2 + 1;
        let (farbe, stark) = if hell { ([0.42, 0.30, 0.16], 0.055) } else { ([0.0; 3], 0.21) };
        let halb = ecke + 0.5 - SCHATTEN;
        // Abstand zu einem abgerundeten Rechteck, negativ im Inneren
        let abstand = |x: f32, y: f32| {
            let (qx, qy) = (x.abs() - halb + radius, y.abs() - halb + radius);
            (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius
        };
        let punkte: Vec<u32> = (0..n * n).map(|i| {
            let (x, y) = ((i % n) as f32 - ecke, (i / n) as f32 - ecke);
            let aussen = (abstand(x, y) + 0.5).clamp(0.0, 1.0);
            let a = stark * (1.0 - abstand(x, y - 3.0).max(0.0) / (SCHATTEN - 3.0)).max(0.0).powi(2) * aussen;
            let k = |v: f32| (v * a * 255.0 + 0.5) as u32;
            k(1.0) << 24 | k(farbe[2]) << 16 | k(farbe[1]) << 8 | k(farbe[0])
        }).collect();
        let e = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        self.schatten = unsafe { self.ziel.CreateBitmap(D2D_SIZE_U { width: n as u32, height: n as u32 }, Some(punkte.as_ptr().cast()), n as u32 * 4, &e) }.ok().map(|b| (b, ecke));
    }

    fn schatten(&self, a: R) {
        let Some((bild, e)) = &self.schatten else { return };
        let e = *e;
        let (x, y) = ([a.x - SCHATTEN, a.x - SCHATTEN + e, a.x + a.b + SCHATTEN - e, a.x + a.b + SCHATTEN], [a.y - SCHATTEN, a.y - SCHATTEN + e, a.y + a.h + SCHATTEN - e, a.y + a.h + SCHATTEN]);
        let q = [0.0, e, e + 1.0, 2.0 * e + 1.0];
        for (i, j) in [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)] {
            let f = |x: &[f32; 4], y: &[f32; 4]| D2D_RECT_F { left: x[i], top: y[j], right: x[i + 1], bottom: y[j + 1] };
            unsafe { self.ziel.DrawBitmap(bild, Some(&f(&x, &y)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&f(&q, &q))) };
        }
    }
    /// Zum Aufruf aus einem anderen Faden: lässt das Fenster neu zeichnen.
    pub fn neu_melder(&self) -> impl Fn() + Send + 'static {
        let h = self.fenster.as_ref().map_or(0, |f| unsafe { f.GetHwnd() }.0 as isize);
        move || {
            if h != 0 {
                let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(HWND(h as _)), None, false) };
            }
        }
    }
    pub fn bild_erzeugen(&self, punkte: &[u32], breite: usize, hoehe: usize) -> Option<ID2D1Bitmap> {
        let e = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0 };
        unsafe { self.ziel.CreateBitmap(D2D_SIZE_U { width: breite as u32, height: hoehe as u32 }, Some(punkte.as_ptr().cast()), breite as u32 * 4, &e).ok() }
    }
    /// Quadratisches Bild mit Deckung (BGRA, nicht vormultipliziert).
    pub fn bild_durchsichtig(&self, punkte: &[u8], n: usize) -> Option<ID2D1Bitmap> {
        let p: Vec<u8> = punkte.chunks_exact(4).flat_map(|p| {
            let a = |v: u8| (v as u32 * p[3] as u32 / 255) as u8;
            [a(p[0]), a(p[1]), a(p[2]), p[3]]
        }).collect();
        let e = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        unsafe { self.ziel.CreateBitmap(D2D_SIZE_U { width: n as u32, height: n as u32 }, Some(p.as_ptr().cast()), n as u32 * 4, &e).ok() }
    }
    pub fn bild(&self, b: &ID2D1Bitmap, a: R) {
        unsafe { self.ziel.DrawBitmap(b, Some(&a.f()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
    }

    fn schrift(&mut self, familie: &'static str, groesse: f32, gewicht: i32, lage: Lage) -> Option<IDWriteTextFormat> {
        let schluessel = (familie, (groesse * 10.0) as u32, gewicht, lage);
        if let Some(f) = self.schriften.get(&schluessel) {
            return Some(f.clone());
        }
        let bauen = || -> Result<IDWriteTextFormat> {
            unsafe {
                let f = self.dw.CreateTextFormat(&HSTRING::from(familie), None, DWRITE_FONT_WEIGHT(gewicht), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, groesse, w!("de-de"))?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetTextAlignment(match lage {
                    Lage::Links => DWRITE_TEXT_ALIGNMENT_LEADING,
                    Lage::Mitte => DWRITE_TEXT_ALIGNMENT_CENTER,
                    Lage::Rechts => DWRITE_TEXT_ALIGNMENT_TRAILING,
                })?;
                let punkte = self.dw.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &punkte)?;
                Ok(f)
            }
        };
        let f = bauen().ok()?;
        self.schriften.insert(schluessel, f.clone());
        Some(f)
    }

    fn schreiben(&mut self, familie: &'static str, text: &str, a: R, groesse: f32, gewicht: i32, lage: Lage, t: Ton) {
        if let Some(f) = self.schrift(familie, groesse, gewicht, lage) {
            let text: Vec<u16> = text.encode_utf16().collect();
            unsafe { self.ziel.DrawText(&text, &f, &a.f(), self.p(t), D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL) };
        }
    }

    /// Breite eines einzeiligen Textes.
    pub fn breite(&mut self, text: &str, groesse: f32, fett: bool) -> f32 {
        let Some(f) = self.schrift(TEXTSCHRIFT, groesse, if fett { 600 } else { 400 }, Lage::Links) else { return 0.0 };
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            if let Ok(l) = self.dw.CreateTextLayout(&text, &f, 4000.0, 100.0) {
                let _ = l.GetMetrics(&mut m);
            }
        }
        m.widthIncludingTrailingWhitespace
    }

    pub fn ausschnitt(&self, a: Option<R>) {
        unsafe {
            match a {
                Some(a) => self.ziel.PushAxisAlignedClip(&a.f(), D2D1_ANTIALIAS_MODE_ALIASED),
                None => self.ziel.PopAxisAlignedClip(),
            }
        }
    }
}

pub mod taste {
    pub const TAB: u16 = 9;
    pub const ENTER: u16 = 13;
    pub const ESC: u16 = 27;
    pub const LEER: u16 = 32;
    pub const LINKS: u16 = 37;
    pub const HOCH: u16 = 38;
    pub const RECHTS: u16 = 39;
    pub const RUNTER: u16 = 40;
    pub const ZURUECK: u16 = 8;
    pub const ENTF: u16 = 46;
}

/// Was seit dem letzten Bild passiert ist.
#[derive(Default, Clone)]
pub struct Eingabe {
    pub maus: (f32, f32),
    pub druck: bool,
    pub los: bool,
    pub taste: u16,
    pub umschalt: bool,
    pub zeichen: Option<char>,
}

pub fn id(name: &str, n: usize) -> u64 {
    let mut h = DefaultHasher::new();
    (name, n).hash(&mut h);
    h.finish() | 1
}

pub struct Ui {
    pub z: Zeichner,
    pub skin: &'static Skin,
    pub e: Eingabe,
    zonen: Vec<(R, u64)>,
    reihenfolge: Vec<(u64, R)>,
    aktiv: u64,
    fokus: u64,
    /// Fokus nur zeigen, wenn mit der Tastatur bedient wird
    fokus_sichtbar: bool,
    feld: u64,
    feldtext: String,
    feld_frisch: bool,
    /// Nur innerhalb dieser Fläche reagieren Elemente auf die Maus
    pub grenze: R,
    pub scroll: f32,
    /// Es muss noch einmal gezeichnet werden, weil sich beim Zeichnen etwas geändert hat
    pub nochmal: bool,
    vorschau_fokus: bool,
}

/// Rechteck mit abgeschrägten Ecken oben rechts und unten links
fn tafel(a: R, s: f32) -> [(f32, f32); 6] {
    let (x, y, u, v) = (a.x + 0.5, a.y + 0.5, a.x + a.b - 0.5, a.y + a.h - 0.5);
    [(x, y), (u - s, y), (u, y + s), (u, v), (x + s, v), (x, v - s)]
}

impl Ui {
    pub fn neu(z: Zeichner, skin: &'static Skin) -> Ui {
        Ui {
            z, skin, e: Default::default(), zonen: vec![], reihenfolge: vec![], aktiv: 0, fokus: 0, fokus_sichtbar: false, feld: 0,
            feldtext: String::new(), feld_frisch: false, grenze: r(0.0, 0.0, 1e5, 1e5), scroll: 0.0, nochmal: false, vorschau_fokus: false,
        }
    }

    pub fn beginnen(&mut self) {
        self.zonen.clear();
        self.reihenfolge.clear();
        self.nochmal = false;
        if self.e.druck {
            self.fokus_sichtbar = false;
        }
    }

    pub fn beenden(&mut self) {
        if self.e.los {
            self.aktiv = 0;
        }
        if self.vorschau_fokus {
            self.vorschau_fokus = false;
        }
        if self.e.taste == taste::TAB && !self.reihenfolge.is_empty() {
            let n = self.reihenfolge.len();
            let jetzt = self.reihenfolge.iter().position(|x| x.0 == self.fokus);
            let neu = match (jetzt, self.e.umschalt) {
                (None, _) => 0,
                (Some(i), false) => (i + 1) % n,
                (Some(i), true) => (i + n - 1) % n,
            };
            let (id, a) = self.reihenfolge[neu];
            (self.fokus, self.fokus_sichtbar, self.feld) = (id, true, 0);
            // In den sichtbaren Bereich rollen
            let g = self.grenze;
            if a.x > g.x && a.y + a.h > g.y + g.h {
                self.scroll += a.y + a.h - g.y - g.h + 20.0;
            } else if a.x > g.x && a.y < g.y {
                self.scroll = (self.scroll - (g.y - a.y) - 20.0).max(0.0);
            }
            self.nochmal = true;
        }
        self.e = Eingabe { maus: self.e.maus, umschalt: self.e.umschalt, ..Default::default() };
    }

    /// Element unter dem Mauszeiger, nach dem zuletzt gezeichneten Bild.
    pub fn unter(&self, p: (f32, f32)) -> u64 {
        self.zonen.iter().rev().find(|(a, _)| a.hat(p)).map_or(0, |z| z.1)
    }
    pub fn zieht(&self) -> bool {
        self.aktiv != 0
    }
    pub fn tippt(&self) -> bool {
        self.feld != 0
    }
    pub fn feld_verlassen(&mut self) {
        self.feld = 0;
    }

    fn zone(&mut self, id: u64, a: R, fokussierbar: bool) -> (bool, bool) {
        let drin = a.hat(self.e.maus) && self.grenze.hat(self.e.maus);
        let g = self.grenze;
        let (x, y) = (a.x.max(g.x), a.y.max(g.y));
        self.zonen.push((r(x, y, (a.x + a.b).min(g.x + g.b) - x, (a.y + a.h).min(g.y + g.h) - y), id));
        if fokussierbar {
            self.reihenfolge.push((id, a));
        }
        if self.e.druck && drin {
            self.aktiv = id;
            self.fokus = id;
        }
        let klick = self.e.los && self.aktiv == id && drin || self.fokus == id && self.feld == 0 && matches!(self.e.taste, taste::ENTER | taste::LEER);
        self.nochmal |= klick;
        (drin && (self.aktiv == 0 || self.aktiv == id), klick)
    }

    fn fokusring(&self, id: u64, a: R, radius: f32) {
        if self.fokus == id && self.fokus_sichtbar {
            self.z.rahmen(a.innen(-3.0), radius + 3.0, self.skin.text, 2.0);
        }
    }

    // ---- Text ----

    pub fn text(&mut self, t: &str, a: R, groesse: f32, lage: Lage) {
        self.z.schreiben(TEXTSCHRIFT, t, a, groesse, 400, lage, self.skin.text);
    }
    pub fn fett(&mut self, t: &str, a: R, groesse: f32, lage: Lage) {
        self.z.schreiben(TEXTSCHRIFT, t, a, groesse, 600, lage, self.skin.text);
    }
    pub fn leise(&mut self, t: &str, a: R, groesse: f32, lage: Lage) {
        self.z.schreiben(TEXTSCHRIFT, t, a, groesse, 400, lage, self.skin.leise);
    }
    /// Mehrzeiliger Text, an den Wortgrenzen umbrochen.
    pub fn absatz(&mut self, t: &str, a: R, groesse: f32) {
        let (mut zeile, mut y) = (String::new(), a.y);
        for wort in t.split_whitespace() {
            let neu = if zeile.is_empty() { wort.to_string() } else { format!("{zeile} {wort}") };
            if !zeile.is_empty() && self.z.breite(&neu, groesse, false) > a.b {
                self.text(&zeile, r(a.x, y, a.b, groesse * 1.5), groesse, Lage::Links);
                (zeile, y) = (wort.to_string(), y + groesse * 1.5);
            } else {
                zeile = neu;
            }
        }
        self.text(&zeile, r(a.x, y, a.b, groesse * 1.5), groesse, Lage::Links);
    }
    pub fn farbig(&mut self, t: &str, a: R, groesse: f32, lage: Lage, f: Ton) {
        self.z.schreiben(TEXTSCHRIFT, t, a, groesse, 600, lage, f);
    }
    pub fn titel(&mut self, t: &str, a: R, groesse: f32, f: Ton) {
        self.z.schreiben(self.skin.titelschrift, t, a, groesse, self.skin.gewicht.0, Lage::Links, f);
    }
    /// Große Messwerte
    pub fn ziffern(&mut self, t: &str, a: R, groesse: f32) {
        // Sitka hat Ziffern mit Ober- und Unterlängen; Messwerte sollen auf einer Linie stehen
        let (schrift, gewicht) = if self.skin.titelschrift.starts_with("Sitka") { ("Segoe UI Variable Display", 300) } else { (self.skin.titelschrift, self.skin.gewicht.1) };
        self.z.schreiben(schrift, t, a, groesse, gewicht, Lage::Links, self.skin.text);
    }
    pub fn symbol(&mut self, t: char, a: R, groesse: f32, f: Ton) {
        self.z.schreiben(SYMBOLE, t.encode_utf8(&mut [0; 4]), a, groesse, 400, Lage::Mitte, f);
    }

    // ---- Flächen ----

    /// Karte aus getöntem Milchglas: weicher Schatten, ruhige Fläche, feine Lichtkante.
    pub fn karte(&mut self, a: R) {
        let (s, z) = (self.skin, &self.z);
        if s.eckig() {
            return self.karte_eckig(a);
        }
        z.schatten(a);
        z.milchflaeche(a, s.radius, s.karte);
        let schein = if s.hell { 0.35 } else { 0.045 };
        z.verlauf(a, s.radius, &[Ton(1.0, 1.0, 1.0, schein), Ton(1.0, 1.0, 1.0, 0.0)], true);
        z.lichtkante(a, s.radius, s.rand, s.rand.mit(s.rand.3 * 0.22));
    }
    /// Dunkles Glas mit feinem Rahmen, und betonten Ecken.
    fn karte_eckig(&self, a: R) {
        let (s, z) = (self.skin, &self.z);
        let e = 14.0f32.min(a.h / 3.0);
        let p = tafel(a, e);
        z.vieleck(&p, true, Some(s.karte), Some((s.rand.mit(s.rand.3 * 0.75), 1.0)));
        let (x, y, u, v) = (p[0].0, p[0].1, p[3].0, p[3].1);
        let l = 22.0f32.min(a.h / 3.0);
        z.vieleck(&[(x, y + l), (x, y), (x + l, y)], false, None, Some((s.akzent, 2.0)));
        z.vieleck(&[(u, v - l), (u, v), (u - l, v)], false, None, Some((s.akzent, 2.0)));
        z.linie((u - e - 46.0, y + 4.0), (u - e - 4.0, y + 4.0), s.akzent.mit(0.45), 2.0);
        for i in 0..3 {
            z.linie((x + e + 6.0 + i as f32 * 7.0, v - 4.0), (x + e + 10.0 + i as f32 * 7.0, v - 4.0), s.akzent.mit(0.55), 2.0);
        }
    }

    /// Karte mit Überschrift. Ergebnis: Fläche für den Inhalt.
    pub fn kasten(&mut self, titel: &str, a: R) -> R {
        self.karte(a);
        if self.skin.eckig() {
            self.z.vieleck(&[(a.x + 20.0, a.y + 18.0), (a.x + 26.0, a.y + 24.0), (a.x + 20.0, a.y + 30.0)], true, Some(self.skin.akzent), None);
            self.titel(titel, r(a.x + 34.0, a.y + 12.0, a.b - 54.0, 24.0), 16.0, self.skin.text);
            return r(a.x + 20.0, a.y + 44.0, a.b - 40.0, a.h - 60.0);
        }
        self.fett(titel, r(a.x + 20.0, a.y + 12.0, a.b - 40.0, 24.0), 15.0, Lage::Links);
        r(a.x + 20.0, a.y + 44.0, a.b - 40.0, a.h - 60.0)
    }

    /// Gewähltes: sanfter Verlauf der Bedienfarbe mit heller Oberkante.
    pub fn aktivflaeche(&self, a: R, radius: f32, heiss: bool) {
        let t = self.skin.aktiv.mal(if heiss { 1.10 } else { 1.0 });
        if self.skin.eckig() {
            let e = (a.h * 0.28).min(9.0);
            let p = tafel(a, e);
            self.z.vieleck(&p, true, Some(t.mit(0.82)), Some((self.skin.akzent.mit(0.75), 1.0)));
            return;
        }
        self.z.verlauf(a, radius, &[t.mal(1.12), t.mal(0.86)], true);
        self.z.lichtkante(a, radius, Ton(1.0, 1.0, 1.0, 0.30), Ton(1.0, 1.0, 1.0, 0.04));
    }

    fn knopfflaeche(&self, a: R, gewaehlt: bool, heiss: bool) {
        let (s, z) = (self.skin, &self.z);
        let radius = (s.radius * 0.6).min(a.h / 2.0);
        if gewaehlt {
            return self.aktivflaeche(a, radius, heiss);
        }
        if s.eckig() {
            let p = tafel(a, (a.h * 0.28).min(9.0));
            return z.vieleck(&p, true, Some(s.akzent.mit(if heiss { 0.22 } else { 0.08 })), Some((s.akzent.mit(if heiss { 0.85 } else { 0.38 }), 1.0)));
        }
        z.flaeche(a, radius, s.text.mit(if heiss { 0.13 } else { 0.06 }));
        z.lichtkante(a, radius, s.text.mit(if heiss { 0.28 } else { 0.16 }), s.text.mit(0.06));
    }

    pub fn knopf(&mut self, id: u64, a: R, text: &str, gewaehlt: bool) -> bool {
        let (heiss, klick) = self.zone(id, a, true);
        self.knopfflaeche(a, gewaehlt, heiss);
        self.fokusring(id, a, self.skin.radius * 0.6);
        let f = if gewaehlt { self.skin.auf_aktiv } else { self.skin.text };
        self.z.schreiben(TEXTSCHRIFT, text, a.innen(4.0), 13.5, if gewaehlt { 600 } else { 400 }, Lage::Mitte, f);
        klick
    }
    pub fn symbolknopf(&mut self, id: u64, a: R, symbol: char) -> bool {
        let (heiss, klick) = self.zone(id, a, true);
        if heiss {
            self.z.flaeche(a, 6.0, self.skin.text.mit(0.14));
        }
        self.fokusring(id, a, 6.0);
        self.symbol(symbol, a, 13.0, self.skin.leise);
        klick
    }

    /// Klickbare Fläche, die der Aufrufer selbst zeichnet. Ergebnis: (Maus darüber, angeklickt)
    pub fn eigene(&mut self, id: u64, a: R) -> (bool, bool) {
        let e = self.zone(id, a, true);
        self.fokusring(id, a, 8.0);
        e
    }

    /// Mehrere Möglichkeiten nebeneinander in einer gemeinsamen Leiste. Ergebnis: neu gewählte.
    pub fn auswahl(&mut self, name: &str, a: R, moeglich: &[&str], gewaehlt: usize) -> Option<usize> {
        let s = self.skin;
        let a = r(a.x, a.y, a.b - 6.0, a.h);
        let radius = (s.radius * 0.7).min(a.h / 2.0);
        if s.eckig() {
            self.z.vieleck(&tafel(a, 9.0), true, Some(s.karte), Some((s.rand, 1.0)));
        } else {
            self.z.milchflaeche(a, radius, s.karte.mit(s.karte.3 * 0.75));
            self.z.flaeche(a, radius, s.text.mit(0.05));
            self.z.lichtkante(a, radius, s.text.mit(0.18), s.text.mit(0.07));
        }
        let b = (a.b - 6.0) / moeglich.len() as f32;
        let mut neu = None;
        for (i, t) in moeglich.iter().enumerate() {
            let k = r(a.x + 3.0 + i as f32 * b, a.y + 3.0, b, a.h - 6.0);
            let (id, an) = (id(name, i), i == gewaehlt);
            let (heiss, klick) = self.zone(id, k, true);
            if an {
                self.aktivflaeche(k, (radius - 3.0).max(2.0), heiss);
            } else if heiss {
                self.z.flaeche(k, (radius - 3.0).max(2.0), s.text.mit(0.10));
            }
            self.fokusring(id, k, radius);
            self.z.schreiben(TEXTSCHRIFT, t, k, 13.5, if an { 600 } else { 400 }, Lage::Mitte, if an { s.auf_aktiv } else { s.text });
            if klick && !an {
                neu = Some(i);
            }
        }
        neu
    }
    pub fn schalter(&mut self, id: u64, a: R, text: &str, wert: &mut bool) -> bool {
        let (heiss, klick) = self.zone(id, a, true);
        if klick {
            *wert = !*wert;
        }
        let s = self.skin;
        let (x, y) = (a.x, a.y + a.h / 2.0 - 11.0);
        let bahn = r(x, y, 42.0, 22.0);
        self.z.flaeche(bahn, 11.0, if *wert { s.aktiv } else { s.text.mit(if heiss { 0.24 } else { 0.16 }) });
        self.z.rahmen(bahn, 11.0, if *wert { s.akzent.mit(0.7) } else { s.leise.mit(0.6) }, 1.0);
        self.z.kreis(if *wert { x + 31.0 } else { x + 11.0 }, y + 11.0, 7.5, if *wert { s.auf_aktiv } else { s.leise });
        self.fokusring(id, bahn, 11.0);
        self.text(text, r(a.x + 54.0, a.y, a.b - 54.0, a.h), 14.0, Lage::Links);
        klick
    }

    pub fn regler(&mut self, id: u64, a: R, wert: &mut i32, min: i32, max: i32, schritt: i32) -> bool {
        let (heiss, _) = self.zone(id, a, true);
        let alt = *wert;
        if self.aktiv == id {
            let x = ((self.e.maus.0 - a.x - 9.0) / (a.b - 18.0)).clamp(0.0, 1.0);
            *wert = min + (x * (max - min) as f32 / schritt as f32).round() as i32 * schritt;
        }
        if self.fokus == id {
            *wert += match self.e.taste {
                taste::RECHTS | taste::HOCH => schritt,
                taste::LINKS | taste::RUNTER => -schritt,
                _ => 0,
            };
        }
        *wert = (*wert).clamp(min, max);
        let s = self.skin;
        let (y, x) = (a.y + a.h / 2.0, a.x + 9.0 + (a.b - 18.0) * (*wert - min) as f32 / (max - min) as f32);
        self.z.flaeche(r(a.x, y - 3.0, a.b, 6.0), 3.0, s.text.mit(0.18));
        self.z.verlauf(r(a.x, y - 3.0, (x - a.x).max(6.0), 6.0), 3.0, &[s.aktiv, s.akzent], false);
        self.z.kreis(x, y, if heiss || self.aktiv == id { 10.0 } else { 8.5 }, s.akzent);
        self.z.kreis(x, y, 4.0, s.auf_aktiv);
        self.fokusring(id, a, 8.0);
        alt != *wert
    }

    /// Eingabefeld. Übernommen wird mit Enter, Tab oder einem Klick daneben. Ergebnis: neuer Text.
    pub fn textfeld(&mut self, id: u64, a: R, wert: &str, erlaubt: fn(char) -> bool, laenge: usize) -> Option<String> {
        let (heiss, klick) = self.zone(id, a, true);
        let mut fertig = None;
        if klick && self.feld != id || self.fokus == id && self.feld != id && self.e.zeichen.is_some_and(erlaubt) {
            (self.feld, self.feldtext, self.feld_frisch) = (id, wert.into(), true);
        }
        if self.feld == id {
            if let Some(z) = self.e.zeichen.filter(|&z| erlaubt(z)) {
                // Das erste Zeichen ersetzt den bisherigen Inhalt
                if std::mem::take(&mut self.feld_frisch) {
                    self.feldtext.clear();
                }
                if self.feldtext.chars().count() < laenge {
                    self.feldtext.push(z);
                }
            }
            let daneben = self.e.druck && !a.hat(self.e.maus);
            match self.e.taste {
                taste::ZURUECK | taste::ENTF => {
                    if std::mem::take(&mut self.feld_frisch) { self.feldtext.clear() } else { drop(self.feldtext.pop()) }
                }
                taste::ESC => self.feld = 0,
                t if (t == taste::ENTER && !klick) || t == taste::TAB || daneben => {
                    self.feld = 0;
                    self.nochmal = true;
                    if self.feldtext != wert {
                        fertig = Some(self.feldtext.clone());
                    }
                }
                _ => {}
            }
        }
        let s = self.skin;
        let tippt = self.feld == id;
        let grund = if s.hell { Ton(1.0, 1.0, 1.0, 0.9) } else { Ton(0.0, 0.0, 0.0, 0.42) };
        self.z.flaeche(a, 7.0, grund);
        self.z.rahmen(a, 7.0, if tippt { s.akzent } else { s.text.mit(if heiss { 0.5 } else { 0.28 }) }, if tippt { 2.0 } else { 1.0 });
        self.fokusring(id, a, 7.0);
        let zeigen = if tippt { self.feldtext.clone() } else { wert.to_string() };
        let b = self.z.breite(&zeigen, 15.0, true);
        if tippt && self.feld_frisch {
            self.z.flaeche(r(a.x + (a.b - b) / 2.0 - 2.0, a.y + 6.0, b + 4.0, a.h - 12.0), 2.0, s.aktiv);
        }
        let f = if tippt && self.feld_frisch { s.auf_aktiv } else { s.text };
        self.z.schreiben(TEXTSCHRIFT, &zeigen, a.innen(2.0), 15.0, 600, Lage::Mitte, f);
        if tippt && !self.feld_frisch {
            let x = a.x + (a.b + b) / 2.0 + 1.5;
            self.z.linie((x, a.y + 8.0), (x, a.y + a.h - 8.0), s.text, 1.5);
        }
        fertig
    }

    /// Zahl zum Eintippen; mit Plus und Minus daneben und den Pfeiltasten in Schritten.
    pub fn zahl(&mut self, name: &str, n: usize, x: f32, y: f32, wert: &mut i32, min: i32, max: i32, schritt: i32) -> bool {
        let alt = *wert;
        let feld = id(name, n * 3);
        if self.knopf(id(name, n * 3 + 1), r(x, y, 32.0, 34.0), "−", false) {
            *wert -= schritt;
        }
        if let Some(t) = self.textfeld(feld, r(x + 37.0, y, 76.0, 34.0), &alt.to_string(), |c| c.is_ascii_digit() || c == '-', 5) {
            *wert = t.parse().unwrap_or(alt);
        }
        if self.knopf(id(name, n * 3 + 2), r(x + 118.0, y, 32.0, 34.0), "+", false) {
            *wert += schritt;
        }
        if self.fokus == feld && self.feld == 0 {
            *wert += match self.e.taste {
                taste::HOCH => schritt,
                taste::RUNTER => -schritt,
                _ => 0,
            };
        }
        *wert = (*wert).clamp(min, max);
        self.nochmal |= alt != *wert;
        alt != *wert
    }

    /// Fläche, in der gezogen wird (Farbwähler, Kurven). Ergebnis: Mausposition, solange gedrückt ist.
    pub fn ziehen(&mut self, id: u64, a: R) -> Option<(f32, f32)> {
        self.zone(id, a, false);
        (self.aktiv == id).then_some(self.e.maus)
    }
}

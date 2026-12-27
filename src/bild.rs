//! Eigenes Bild als Skin: einlesen, passend zuschneiden oder auffüllen und die Farben der Oberfläche daraus ableiten.

use crate::sprache::tf;
use crate::{effekte::Farbe, film::{self, Film}};
use std::path::Path;
use windows::{
    core::{w, Interface, Result, HSTRING, PCWSTR},
    Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE},
        Graphics::Imaging::*,
        System::Com::{StructuredStorage::PROPVARIANT, *},
    },
};

/// Größer wird kein Fenster; mehr Punkte kosten nur Zeit beim Öffnen.
const GROESSTE_KANTE: u32 = 3840;

/// Was beim Einlesen über das Bild herausgefunden wurde.
pub struct Befund {
    pub breite: u32,
    pub hoehe: u32,
    pub aktiv: Farbe,
    pub akzent: Farbe,
    pub hell: bool,
}

/// Punkte in BGRX, dazu Breite und Höhe.
struct Punkte(Vec<u32>, usize, usize);

fn mit_wic<T>(f: impl FnOnce(&IWICImagingFactory) -> Result<T>) -> Result<T> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let e = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).and_then(|w: IWICImagingFactory| f(&w));
        CoUninitialize();
        e
    }
}

unsafe fn oeffnen(wic: &IWICImagingFactory, datei: &Path) -> Result<IWICBitmapFrameDecode> {
    wic.CreateDecoderFromFilename(&HSTRING::from(datei), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)
}

/// Alle Bilder einer Datei für das Display der Tastatur, bei GIFs richtig übereinandergelegt.
pub fn filmbilder(datei: &Path, fuellen: bool) -> std::result::Result<Film, String> {
    mit_wic(|wic| unsafe {
        let d = wic.CreateDecoderFromFilename(&HSTRING::from(datei), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let zahl = |m: Option<&IWICMetadataQueryReader>, ort: PCWSTR| {
            let mut v = PROPVARIANT::default();
            m.and_then(|m| m.GetMetadataByName(ort, &mut v).ok()).and_then(|_| u16::try_from(&v).ok()).unwrap_or(0) as usize
        };
        let anzahl = d.GetFrameCount()?.min(3000);
        let erstes = d.GetFrame(0)?;
        let (mut b, mut h) = (0, 0);
        erstes.GetSize(&mut b, &mut h)?;
        if anzahl == 1 {
            // Große Fotos schon beim Lesen verkleinern
            let f = (1600.0 / b.max(h) as f64).min(1.0);
            let klein = skaliert(wic, &erstes.cast()?, (b as f64 * f) as u32, (h as f64 * f) as u32)?;
            let Punkte(p, b, h) = lesen(&WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &klein)?, None)?;
            return Ok(Film::neu(&[(film::einpassen(&p, b, h, fuellen), 1000)]));
        }
        let ganz = d.GetMetadataQueryReader().ok();
        let gross = |v: usize, sonst: u32| if (1..=8192).contains(&v) { v } else { sonst as usize };
        let (b, h) = (gross(zahl(ganz.as_ref(), w!("/logscrdesc/Width")), b), gross(zahl(ganz.as_ref(), w!("/logscrdesc/Height")), h));
        let dauer: Vec<u16> = (0..anzahl).map(|i| {
            // Sehr kurze Angaben behandeln alle Browser als 100 ms
            let t = d.GetFrame(i).ok().and_then(|f| f.GetMetadataQueryReader().ok()).map_or(0, |m| zahl(Some(&m), w!("/grctlext/Delay")));
            if t < 2 { 100 } else { (t * 10).min(60_000) as u16 }
        }).collect();
        let wahl = film::auswaehlen(&dauer);
        let (mut flaeche, mut fertig) = (vec![0xFF00_0000u32; b * h], vec![]);
        for i in 0..anzahl {
            let f = d.GetFrame(i)?;
            let m = f.GetMetadataQueryReader().ok();
            let an = |ort| zahl(m.as_ref(), ort);
            let (links, oben, danach) = (an(w!("/imgdesc/Left")), an(w!("/imgdesc/Top")), an(w!("/grctlext/Disposal")));
            let farbig = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &f)?;
            let (mut fb, mut fh) = (0, 0);
            farbig.GetSize(&mut fb, &mut fh)?;
            let mut p = vec![0u8; fb as usize * fh as usize * 4];
            farbig.CopyPixels(std::ptr::null(), fb * 4, &mut p)?;
            let vorher = (danach == 3).then(|| flaeche.clone());
            let (fb, fh) = (fb as usize, fh as usize);
            for y in 0..fh.min(h.saturating_sub(oben)) {
                for x in 0..fb.min(b.saturating_sub(links)) {
                    let q = &p[(y * fb + x) * 4..][..4];
                    let z = &mut flaeche[(y + oben) * b + x + links];
                    let rest = 255 - q[3] as u32;
                    let k = |n: usize| (q[n] as u32 + (*z >> (8 * n) & 255) * rest / 255).min(255) << (8 * n);
                    *z = 0xFF00_0000 | k(0) | k(1) | k(2);
                }
            }
            if let Some((_, dauer)) = wahl.iter().find(|w| w.0 == i as usize) {
                fertig.push((film::einpassen(&flaeche, b, h, fuellen), *dauer));
            }
            match (danach, vorher) {
                (_, Some(v)) => flaeche = v,
                (2, _) => (oben..(oben + fh).min(h)).for_each(|y| flaeche[y * b + links.min(b)..y * b + (links + fb).min(b)].fill(0xFF00_0000)),
                _ => {}
            }
        }
        Ok(Film::neu(&fertig))
    })
    .map_err(|e| tf!("Die Datei lässt sich nicht lesen: {}", "The file cannot be read: {}", e.message()))
}

unsafe fn skaliert(wic: &IWICImagingFactory, quelle: &IWICBitmapSource, b: u32, h: u32) -> Result<IWICBitmapSource> {
    let s = wic.CreateBitmapScaler()?;
    s.Initialize(quelle, b.max(1), h.max(1), WICBitmapInterpolationModeFant)?;
    s.cast()
}

unsafe fn lesen(quelle: &IWICBitmapSource, ausschnitt: Option<WICRect>) -> Result<Punkte> {
    let bgr = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGR, quelle)?;
    let (mut b, mut h) = (0, 0);
    bgr.GetSize(&mut b, &mut h)?;
    if let Some(a) = &ausschnitt {
        (b, h) = (a.Width as u32, a.Height as u32);
    }
    let mut p = vec![0u8; b as usize * h as usize * 4];
    bgr.CopyPixels(ausschnitt.as_ref().map_or(std::ptr::null(), |a| a), b * 4, &mut p)?;
    Ok(Punkte(p.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], 255])).collect(), b as usize, h as usize))
}

/// Fotos vom Handy sind oft gedreht abgelegt und tragen nur einen Vermerk, wie herum sie gehören.
unsafe fn drehung(bild: &IWICBitmapFrameDecode) -> WICBitmapTransformOptions {
    let Ok(m) = bild.GetMetadataQueryReader() else { return WICBitmapTransformRotate0 };
    for ort in [w!("/app1/ifd/{ushort=274}"), w!("/ifd/{ushort=274}")] {
        let mut v = PROPVARIANT::default();
        if m.GetMetadataByName(ort, &mut v).is_ok() {
            return match u16::try_from(&v).unwrap_or(1) {
                2 => WICBitmapTransformFlipHorizontal,
                3 => WICBitmapTransformRotate180,
                4 => WICBitmapTransformFlipVertical,
                5 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
                6 => WICBitmapTransformRotate90,
                7 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
                8 => WICBitmapTransformRotate270,
                _ => WICBitmapTransformRotate0,
            };
        }
    }
    WICBitmapTransformRotate0
}

/// Übernimmt ein Bild aufrecht gedreht und höchstens 3840 Punkte groß als eigene Kopie. Danach darf das Original
/// verschoben oder gelöscht werden.
pub fn importieren(quelle: &Path, ziel: &Path) -> std::result::Result<Befund, String> {
    mit_wic(|wic| unsafe {
        let roh = oeffnen(wic, quelle)?;
        let gedreht = drehung(&roh);
        let (mut b, mut h) = (0, 0);
        roh.GetSize(&mut b, &mut h)?;
        // Erst verkleinern, dann drehen: so muss nie das ganze große Bild in den Speicher
        let f = (GROESSTE_KANTE as f64 / b.max(h) as f64).min(1.0);
        let klein = skaliert(wic, &roh.cast()?, (b as f64 * f).round() as u32, (h as f64 * f).round() as u32)?;
        // Durchsichtige Bilder auf Schwarz legen
        let fertig = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &klein)?;
        let speicher = wic.CreateBitmapFromSource(&fertig, WICBitmapCacheOnLoad)?;
        let r = wic.CreateBitmapFlipRotator()?;
        r.Initialize(&speicher, gedreht)?;
        let Punkte(p, b, h) = {
            let (mut b, mut h) = (0, 0);
            r.GetSize(&mut b, &mut h)?;
            let mut p = vec![0u8; b as usize * h as usize * 4];
            r.CopyPixels(std::ptr::null(), b * 4, &mut p)?;
            Punkte(p.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], 255])).collect(), b as usize, h as usize)
        };
        jpeg_schreiben(wic, ziel, &p, b as u32, h as u32)?;
        let (aktiv, akzent, hell) = farben(&p);
        Ok(Befund { breite: b as u32, hoehe: h as u32, aktiv, akzent, hell })
    })
    .map_err(|e| tf!("Das Bild lässt sich nicht lesen: {}", "The picture cannot be read: {}", e.message()))
}

unsafe fn jpeg_schreiben(wic: &IWICImagingFactory, ziel: &Path, p: &[u32], b: u32, h: u32) -> Result<()> {
    let neu = ziel.with_extension("neu");
    let strom = wic.CreateStream()?;
    strom.InitializeFromFilename(&HSTRING::from(neu.as_path()), GENERIC_WRITE.0)?;
    let k = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
    k.Initialize(&strom, WICBitmapEncoderNoCache)?;
    let mut bild = None;
    k.CreateNewFrame(&mut bild, std::ptr::null_mut())?;
    let bild = bild.ok_or_else(windows::core::Error::from_thread)?;
    bild.Initialize(None)?;
    bild.SetSize(b, h)?;
    let mut format = GUID_WICPixelFormat24bppBGR;
    bild.SetPixelFormat(&mut format)?;
    for zeilen in p.chunks(b as usize * 64) {
        let bgr: Vec<u8> = zeilen.iter().flat_map(|c| [*c as u8, (*c >> 8) as u8, (*c >> 16) as u8]).collect();
        bild.WritePixels(zeilen.len() as u32 / b, b * 3, &bgr)?;
    }
    bild.Commit()?;
    k.Commit()?;
    drop((bild, k, strom));
    std::fs::rename(neu, ziel)?;
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Einpassung {
    /// Fensterfüllend; der Überstand wird abgeschnitten
    Fuellen,
    /// Ganzes Bild, Ränder weichgezeichnet fortgesetzt
    Ganz,
}

/// `wunsch`: 0 = selbst entscheiden, 1 = füllen, 2 = ganz zeigen.
pub fn einpassung(wunsch: usize, bild: (u32, u32), fenster: (u32, u32)) -> Einpassung {
    let (a, b) = (bild.0 as f64 / bild.1.max(1) as f64, fenster.0 as f64 / fenster.1.max(1) as f64);
    // Füllen lohnt, solange dabei mindestens zwei Drittel des Bildes sichtbar bleiben
    match wunsch {
        1 => Einpassung::Fuellen,
        2 => Einpassung::Ganz,
        _ if a.min(b) / a.max(b) >= 0.66 => Einpassung::Fuellen,
        _ => Einpassung::Ganz,
    }
}

/// Bereitet das Bild für genau diese Fenstergröße auf. `nav` = Breite der Navigationsspalte in Punkten.
pub fn hintergrund(datei: &Path, wunsch: usize, fenster: (u32, u32), nav: u32) -> Option<Vec<u32>> {
    let (w, h) = (fenster.0 as f64, fenster.1 as f64);
    mit_wic(|wic| unsafe {
        let quelle: IWICBitmapSource = oeffnen(wic, datei)?.cast()?;
        let (mut b, mut hh) = (0, 0);
        quelle.GetSize(&mut b, &mut hh)?;
        let (qb, qh) = (b as f64, hh as f64);
        let fuellen = |w: f64, h: f64| -> Result<Punkte> {
            let f = (w / qb).max(h / qh);
            let (zb, zh) = ((qb * f).ceil().max(w), (qh * f).ceil().max(h));
            // Hochkant sitzt das Wichtige meist eher oben als genau in der Mitte
            let a = WICRect { X: ((zb - w) / 2.0) as i32, Y: ((zh - h) * 0.35) as i32, Width: w as i32, Height: h as i32 };
            lesen(&skaliert(wic, &quelle, zb as u32, zh as u32)?, Some(a))
        };
        if einpassung(wunsch, (b, hh), fenster) == Einpassung::Fuellen {
            return Ok(fuellen(w, h)?.0);
        }
        // Rand: stark verkleinert, geglättet und wieder vergrößert ergibt eine weiche Fortsetzung der Farben
        let klein = (24.0, (24.0 * h / w).round().max(4.0));
        let weich = glaetten(&fuellen(klein.0, klein.1)?);
        let (fw, fh) = (fenster.0 as usize, fenster.1 as usize);
        let mut aus = Vec::with_capacity(fw * fh);
        for y in 0..fh {
            for x in 0..fw {
                aus.push(abtasten(&weich, x as f64 / w, y as f64 / h, 0.62));
            }
        }
        // Das Bild selbst mittig in die Fläche rechts der Navigation, wenn es dort ganz hineinpasst
        let platz = w - nav as f64;
        let f = (w / qb).min(h / qh);
        let (zb, zh) = ((qb * f).round().min(w), (qh * f).round().min(h));
        let links = if zb <= platz { nav as f64 + (platz - zb) / 2.0 } else { (w - zb) / 2.0 };
        let (links, oben) = (links as usize, ((h - zh) / 2.0) as usize);
        let Punkte(p, zb, zh) = lesen(&skaliert(wic, &quelle, zb as u32, zh as u32)?, None)?;
        for y in 0..zh.min(fh - oben) {
            let n = zb.min(fw - links);
            aus[(y + oben) * fw + links..][..n].copy_from_slice(&p[y * zb..][..n]);
        }
        Ok(aus)
    })
    .ok()
}

fn kanaele(c: u32) -> [f64; 3] {
    [(c >> 16 & 255) as f64, (c >> 8 & 255) as f64, (c & 255) as f64]
}
fn punkt(k: [f64; 3]) -> u32 {
    0xFF00_0000 | (k[0] as u32) << 16 | (k[1] as u32) << 8 | k[2] as u32
}

fn glaetten(p: &Punkte) -> Punkte {
    let (b, h) = (p.1 as i32, p.2 as i32);
    let an = |x: i32, y: i32| kanaele(p.0[(y.clamp(0, h - 1) * b + x.clamp(0, b - 1)) as usize]);
    let mut aus = Vec::with_capacity(p.0.len());
    for y in 0..h {
        for x in 0..b {
            let mut s = [0.0; 3];
            for (dx, dy) in (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))) {
                let k = an(x + dx, y + dy);
                (0..3).for_each(|i| s[i] += k[i] / 25.0);
            }
            aus.push(punkt(s));
        }
    }
    Punkte(aus, p.1, p.2)
}

fn abtasten(p: &Punkte, x: f64, y: f64, hell: f64) -> u32 {
    let (x, y) = ((x * p.1 as f64 - 0.5).clamp(0.0, p.1 as f64 - 1.001), (y * p.2 as f64 - 0.5).clamp(0.0, p.2 as f64 - 1.001));
    let (ix, iy, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
    let (a, b, c, d) = (kanaele(p.0[iy * p.1 + ix]), kanaele(p.0[iy * p.1 + ix + 1]), kanaele(p.0[(iy + 1) * p.1 + ix]), kanaele(p.0[(iy + 1) * p.1 + ix + 1]));
    let mut k = [0.0; 3];
    for i in 0..3 {
        k[i] = ((a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy) * hell;
    }
    punkt(k)
}

fn leuchtkraft(c: Farbe) -> f64 {
    let l = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * l(c.r) + 0.7152 * l(c.g) + 0.0722 * l(c.b)
}

/// Kontrast zweier Farben nach WCAG, 1 bis 21.
fn kontrast(a: Farbe, b: Farbe) -> f64 {
    let (a, b) = (leuchtkraft(a), leuchtkraft(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Ermittelt die auffälligste und eine dazu passende zweite Farbe. Ergebnis: Bedienfarbe, Akzent, helles Bild?
fn farben(p: &[u32]) -> (Farbe, Farbe, bool) {
    const FAECHER: usize = 36;
    let (mut gewicht, mut saettigung) = ([0.0f64; FAECHER], [0.0f64; FAECHER]);
    let (mut helligkeit, mut n) = (0.0, 0.0);
    for &c in p.iter().step_by((p.len() / 40_000).max(1)) {
        let k = kanaele(c);
        let f = Farbe { r: k[0] as u8, g: k[1] as u8, b: k[2] as u8 };
        let (h, s, v) = f.hsv();
        // Kräftige Farben zählen viel, graue und fast schwarze kaum
        let g = s * s * v;
        gewicht[(h / 10.0) as usize % FAECHER] += g;
        saettigung[(h / 10.0) as usize % FAECHER] += g * s;
        helligkeit += (k[0] * 0.299 + k[1] * 0.587 + k[2] * 0.114) / 255.0;
        n += 1.0;
    }
    let hell = helligkeit / f64::max(n, 1.0) > 0.66;
    let rund = |i: usize| gewicht[(i + FAECHER - 1) % FAECHER] * 0.5 + gewicht[i] + gewicht[(i + 1) % FAECHER] * 0.5;
    let bester = |erlaubt: &dyn Fn(usize) -> bool| (0..FAECHER).filter(|&i| erlaubt(i)).max_by(|&a, &b| rund(a).total_cmp(&rund(b))).unwrap_or(0);
    let erste = bester(&|_| true);
    if gewicht.iter().sum::<f64>() < 0.004 * n {
        // Schwarzweißbild: zurückhaltendes Stahlblau
        return (Farbe::aus_hsv(212.0, 0.35, 0.50), if hell { Farbe::aus_hsv(212.0, 0.6, 0.6) } else { Farbe::aus_hsv(208.0, 0.18, 0.92) }, hell);
    }
    let abstand = |i: usize| i.abs_diff(erste).min(FAECHER - i.abs_diff(erste));
    let zweite = bester(&|i| abstand(i) >= 4);
    let zweite = if rund(zweite) > rund(erste) * 0.08 { zweite } else { erste };
    let satt = |i: usize| (saettigung[i] / gewicht[i].max(1e-9)).clamp(0.45, 0.9);
    let ton = |i: usize| i as f64 * 10.0 + 5.0;

    // Weiße Schrift muss auf der Bedienfarbe lesbar sein, der Akzent auf den Karten
    let weiss = Farbe { r: 255, g: 255, b: 255 };
    let mut v = 0.80;
    let mut aktiv = Farbe::aus_hsv(ton(erste), satt(erste), v);
    while kontrast(aktiv, weiss) < 4.6 && v > 0.1 {
        v -= 0.02;
        aktiv = Farbe::aus_hsv(ton(erste), satt(erste), v);
    }
    let akzent = if hell {
        let mut v = 0.75;
        while kontrast(Farbe::aus_hsv(ton(zweite), 0.85, v), weiss) < 4.0 && v > 0.1 {
            v -= 0.02;
        }
        Farbe::aus_hsv(ton(zweite), 0.85, v)
    } else {
        let mut s = satt(zweite).min(0.75);
        while kontrast(Farbe::aus_hsv(ton(zweite), s, 1.0), Farbe { r: 28, g: 28, b: 34 }) < 6.0 && s > 0.05 {
            s -= 0.02;
        }
        Farbe::aus_hsv(ton(zweite), s, 1.0)
    };
    (aktiv, akzent, hell)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn testbild(b: usize, h: usize) -> Vec<u32> {
        // Dunkelblau, oben ein roter Balken
        (0..b * h).map(|i| if i / b < h / 6 { 0xFFD01818 } else { 0xFF101C70 }).collect()
    }

    #[test]
    fn passt_sich_an() {
        let ordner = std::env::temp_dir().join("frostwave-bildtest");
        std::fs::create_dir_all(&ordner).unwrap();
        let fenster = (1180u32, 800u32);
        for (b, h, erwartet, gross) in [(1920, 1080, Einpassung::Fuellen, (1920, 1080)), (900, 1600, Einpassung::Ganz, (900, 1600)), (5000, 1000, Einpassung::Ganz, (3840, 768)), (64, 48, Einpassung::Fuellen, (64, 48))] {
            let (von, nach) = (ordner.join(format!("{b}.jpg")), ordner.join(format!("{b}-neu.jpg")));
            mit_wic(|w| unsafe { jpeg_schreiben(w, &von, &testbild(b, h), b as u32, h as u32) }).unwrap();
            let f = importieren(&von, &nach).unwrap();
            assert_eq!((f.breite, f.hoehe, f.hell), (gross.0, gross.1, false));
            assert_eq!(einpassung(0, gross, fenster), erwartet);
            assert!(f.aktiv.b > f.aktiv.r && f.akzent.r > f.akzent.b, "{:?} {:?}", f.aktiv, f.akzent);
            for wunsch in 0..3 {
                assert_eq!(hintergrund(&nach, wunsch, fenster, 208).unwrap().len(), 1180 * 800);
            }
        }
        std::fs::write(ordner.join("kaputt.jpg"), b"kein Bild").unwrap();
        assert!(importieren(&ordner.join("kaputt.jpg"), &ordner.join("x.jpg")).is_err());
    }

    #[test]
    fn schrift_bleibt_lesbar() {
        for h in 0..36 {
            for v in [0.2, 0.6, 1.0] {
                let f = Farbe::aus_hsv(h as f64 * 10.0, 0.9, v);
                let (aktiv, akzent, hell) = farben(&vec![punkt([f.r as f64, f.g as f64, f.b as f64]); 500]);
                assert!(kontrast(aktiv, Farbe { r: 255, g: 255, b: 255 }) >= 4.5);
                assert!(kontrast(akzent, if hell { Farbe { r: 255, g: 255, b: 255 } } else { Farbe { r: 28, g: 28, b: 34 } }) >= 3.9);
            }
        }
    }
}

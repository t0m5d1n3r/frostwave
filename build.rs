//! Schreibt Symbol, Manifest und Versionsangaben als .res-Datei, die der Linker direkt versteht.
//! So braucht der Bau keinen Ressourcen-Compiler.

#[path = "tempo/src/zeichen.rs"]
mod zeichen;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity name="Frostwave" type="win32" version="1.0.0.0"/>
  <dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="requireAdministrator" uiAccess="false"/></requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
  </windowsSettings></application>
</assembly>
"#;

fn eintrag(res: &mut Vec<u8>, art: u16, nummer: u16, sprache: u16, daten: &[u8]) {
    res.extend((daten.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes());
    for v in [0xFFFF, art, 0xFFFF, nummer, 0, 0, 0x1030, sprache, 0, 0, 0, 0u16] {
        res.extend(v.to_le_bytes());
    }
    res.extend(daten);
    res.resize(res.len().next_multiple_of(4), 0);
}

/// Ein Block der Versionsangaben; `text` = Wert ist eine Zeichenkette.
fn block(name: &str, wert: &[u8], text: bool, kinder: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0u8; 6];
    b.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    b.resize(b.len().next_multiple_of(4), 0);
    b.extend(wert);
    for k in kinder {
        b.resize(b.len().next_multiple_of(4), 0);
        b.extend(k);
    }
    let (laenge, werte) = (b.len() as u16, if text { wert.len() / 2 } else { wert.len() } as u16);
    b[..2].copy_from_slice(&laenge.to_le_bytes());
    b[2..4].copy_from_slice(&werte.to_le_bytes());
    b[4..6].copy_from_slice(&(text as u16).to_le_bytes());
    b
}

fn version() -> Vec<u8> {
    let nummer = env!("CARGO_PKG_VERSION");
    let v: Vec<u32> = nummer.split('.').map(|t| t.parse().unwrap()).collect();
    let (hoch, tief) = (v[0] << 16 | v[1], v[2] << 16);
    let fest: Vec<u8> = [0xFEEF04BD, 0x10000, hoch, tief, hoch, tief, 0x3F, 0, 0x40004, 1, 0, 0, 0u32].iter().flat_map(|v| v.to_le_bytes()).collect();
    let texte: Vec<_> = [
        ("CompanyName", "Frostwave"),
        ("FileDescription", "Frostwave"),
        ("ProductName", "Frostwave"),
        ("InternalName", "Frostwave"),
        ("OriginalFilename", "Frostwave.exe"),
        ("LegalCopyright", "GPL-2.0-or-later"),
        ("FileVersion", nummer),
        ("ProductVersion", nummer),
    ].iter().map(|(n, t)| block(n, &t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>(), true, &[])).collect();
    let sprache = [0x07, 0x04, 0xB0, 0x04];
    block("VS_VERSION_INFO", &fest, false, &[
        block("StringFileInfo", &[], true, &[block("040704B0", &[], true, &texte)]),
        block("VarFileInfo", &[], true, &[block("Translation", &sprache, false, &[])]),
    ])
}

/// Das große Symbol als PNG; Windows versteht es so seit Vista, und es braucht nur einen Bruchteil des Platzes.
fn png(n: usize, bgra: &[u8]) -> Vec<u8> {
    let pruefsumme = |d: &[u8]| !d.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    let mut zeilen = vec![];
    for z in bgra.chunks(n * 4) {
        let rgba: Vec<u8> = z.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        // Filter „Sub“: nur der Unterschied zum Punkt links davon
        zeilen.push(1);
        zeilen.extend((0..rgba.len()).map(|i| rgba[i].wrapping_sub(if i < 4 { 0 } else { rgba[i - 4] })));
    }
    let mut aus = b"\x89PNG\r\n\x1a\n".to_vec();
    let groesse = (n as u32).to_be_bytes();
    for (art, daten) in [(b"IHDR", [&groesse[..], &groesse, &[8, 6, 0, 0, 0]].concat()), (b"IDAT", miniz_oxide::deflate::compress_to_vec_zlib(&zeilen, 10)), (b"IEND", vec![])] {
        let teil = [&art[..], &daten].concat();
        aus.extend((daten.len() as u32).to_be_bytes());
        aus.extend(&teil);
        aus.extend(pruefsumme(&teil).to_be_bytes());
    }
    aus
}

fn main() {
    let mut res = vec![];
    // Vorspann, an dem Linker das 32-Bit-Format erkennen
    res.extend([0, 0, 0, 0, 0x20, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);
    res.resize(32, 0);
    let groessen = [16usize, 20, 24, 32, 40, 48, 64, 256];
    let mut gruppe: Vec<u8> = [0u16, 1, groessen.len() as u16].iter().flat_map(|v| v.to_le_bytes()).collect();
    for (i, &n) in groessen.iter().enumerate() {
        // Ein Bild im Symbolformat: Kopf, Zeilen von unten nach oben, leere Maske
        let mut b: Vec<u8> = [40, n as u32, 2 * n as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0u32].iter().flat_map(|v| v.to_le_bytes()).collect();
        let punkte = zeichen::punkte(n, zeichen::EIS, true);
        if n >= 256 {
            b = png(n, &punkte);
        } else {
            punkte.chunks(n * 4).rev().for_each(|zeile| b.extend(zeile));
            b.resize(b.len() + n.div_ceil(32) * 4 * n, 0);
        }
        gruppe.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        gruppe.extend((b.len() as u32).to_le_bytes());
        gruppe.extend((i as u16 + 1).to_le_bytes());
        eintrag(&mut res, 3, i as u16 + 1, 0, &b);
    }
    eintrag(&mut res, 14, 1, 0, &gruppe);
    eintrag(&mut res, 16, 1, 0x407, &version());
    // Der Zugriff auf Lüfterchip und BIOS-Schnittstelle ist Administratoren vorbehalten
    eintrag(&mut res, 24, 1, 0, MANIFEST.as_bytes());
    let datei = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("frostwave.res");
    std::fs::write(&datei, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", datei.display());
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=tempo/src/zeichen.rs");
}

//! Netzlaufwerke des angemeldeten Benutzers auch hier verfügbar machen. Windows führt sie je Anmeldung, und ein
//! Programm mit Administratorrechten gehört zu einer anderen Anmeldung: seine Dateiauswahl zeigt sie sonst nicht.

use crate::sprache::tf;
use crate::system::{registry_schluessel, registry_text, weit, HKCU};
use std::{collections::BTreeMap, sync::mpsc, thread, time::Duration};
use windows::{
    core::{PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        NetworkManagement::WNet::{WNetAddConnection2W, CONNECT_TEMPORARY, NETRESOURCEW, RESOURCETYPE_DISK},
        Security::{ImpersonateLoggedOnUser, RevertToSelf, TOKEN_DUPLICATE, TOKEN_IMPERSONATE, TOKEN_QUERY},
        Storage::FileSystem::QueryDosDeviceW,
        System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION},
        UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId},
    },
};

/// `\Device\LanmanRedirector\;Z:0000000000056c60\server\freigabe` wird zu `\\server\freigabe`.
fn freigabe(geraet: &str) -> Option<String> {
    let (_, rest) = geraet.split_once(r"\;")?;
    rest.split_once('\\').filter(|(_, p)| p.contains('\\')).map(|(_, p)| format!(r"\\{p}"))
}

fn geraet(laufwerk: &str) -> Option<String> {
    let mut ziel = [0u16; 1024];
    let n = unsafe { QueryDosDeviceW(PCWSTR(weit(laufwerk).as_ptr()), Some(&mut ziel)) };
    (n > 0).then(|| String::from_utf16_lossy(ziel.split(|&c| c == 0).next().unwrap_or(&[])))
}

/// Laufwerke, wie der Windows-Explorer sie sieht.
unsafe fn laufwerke_des_explorers() -> BTreeMap<String, String> {
    let mut gefunden = BTreeMap::new();
    let mut pid = 0;
    GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
    let Ok(prozess) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return gefunden };
    let mut ausweis = HANDLE::default();
    if OpenProcessToken(prozess, TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_IMPERSONATE, &mut ausweis).is_ok() {
        if ImpersonateLoggedOnUser(ausweis).is_ok() {
            for b in 'A'..='Z' {
                let laufwerk = format!("{b}:");
                if let Some(pfad) = geraet(&laufwerk).and_then(|g| freigabe(&g)) {
                    gefunden.insert(laufwerk, pfad);
                }
            }
            // Unter fremdem Namen weiterzuarbeiten wäre falsch; das darf nicht scheitern
            RevertToSelf().expect("RevertToSelf");
        }
        let _ = CloseHandle(ausweis);
    }
    let _ = CloseHandle(prozess);
    gefunden
}

/// Verbindet alle fehlenden Netzlaufwerke für diese Sitzung, ohne sie dauerhaft einzutragen. Wartet höchstens vier
/// Sekunden, damit ein ausgeschalteter Server den Dialog nicht aufhält. Ergebnis: nicht verbundene Laufwerke.
pub fn verbinden() -> Vec<String> {
    let mut alle: BTreeMap<String, String> = registry_schluessel(HKCU, "Network").into_iter().filter_map(|b| {
        let pfad = registry_text(HKCU, &format!(r"Network\{b}"), "RemotePath")?;
        Some((format!("{}:", b.to_uppercase()), pfad))
    }).collect();
    alle.extend(unsafe { laufwerke_des_explorers() });

    let (sender, empfaenger) = mpsc::channel();
    let mut offen: Vec<String> = vec![];
    for (laufwerk, pfad) in alle {
        if geraet(&laufwerk).is_some() {
            continue;
        }
        offen.push(laufwerk.clone());
        let sender = sender.clone();
        thread::spawn(move || {
            let (mut lokal, mut fern) = (weit(&laufwerk), weit(&pfad));
            let n = NETRESOURCEW { dwType: RESOURCETYPE_DISK, lpLocalName: PWSTR(lokal.as_mut_ptr()), lpRemoteName: PWSTR(fern.as_mut_ptr()), ..Default::default() };
            let fehler = unsafe { WNetAddConnection2W(&n, None, None, CONNECT_TEMPORARY) };
            let _ = sender.send((laufwerk, fehler.0));
        });
    }
    drop(sender);
    let bis = std::time::Instant::now() + Duration::from_secs(4);
    let mut fehler = vec![];
    while let Ok((laufwerk, code)) = empfaenger.recv_timeout(bis.saturating_duration_since(std::time::Instant::now())) {
        offen.retain(|x| *x != laufwerk);
        if code != 0 {
            fehler.push(tf!("{laufwerk} (Fehler {code})", "{laufwerk} (error {code})"));
        }
    }
    fehler.extend(offen.into_iter().map(|l| tf!("{l} (antwortet nicht)", "{l} (not responding)")));
    fehler
}

#[cfg(test)]
mod tests {
    #[test]
    fn pfade() {
        use super::freigabe;
        assert_eq!(freigabe(r"\Device\LanmanRedirector\;Z:0000000000056c60\nas\homes\ich").as_deref(), Some(r"\\nas\homes\ich"));
        assert_eq!(freigabe(r"\Device\HarddiskVolume3"), None);
        assert_eq!(freigabe(r"\??\C:\Ordner"), None);
    }
}

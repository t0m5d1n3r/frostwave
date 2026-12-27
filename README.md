<div align="center">

<img src="bilder/logo.png" width="128" alt="Frostwave">

# Frostwave

**Lüfter, Pumpe und Licht. Ein Programm statt drei.**

Frostwave ersetzt L-Connect 3, AI Suite 3 und Armoury Crate durch eine einzige Datei mit 1,5 MB.<br>
Es merkt, wenn du spielst, und dreht die Kühlung auf. Danach wird es wieder leise.

[**⬇ Installer herunterladen**](https://github.com/t0m5d1n3r/frostwave/releases/latest) · [Funktionen](#was-es-kann) · [Hardware](#welche-hardware) · [Selbst bauen](#selbst-bauen)

<img src="bilder/uebersicht.jpg" width="860" alt="Übersicht mit Temperatur, Drehzahlen und Profilen">

</div>

> **In English:** Frostwave is a tiny native Windows tool (Rust, Direct2D, no runtime) that controls Lian Li wireless fans, the water pump and all RGB lighting of one specific setup: ROG Crosshair VIII Dark Hero, G.Skill RGB memory and the ROG Azoth keyboard. It detects running games and adjusts the cooling. The user interface is in German.

## Was es kann

🎮 **Spiele erkennen.** Startet ein Spiel, laufen die Lüfter mit 1200 U/min und die Pumpe mit 60 %. Endet es, kommt der vorherige Zustand zurück. Die Werte sind frei wählbar, auch für jedes Spiel einzeln.

🌡️ **Kühlen nach Plan.** Es gibt die Profile Automatik, Leise, Leistung und Manuell, dazu Temperaturkurven für Lüfter und Pumpe.

🛡️ **Drosselschutz.** Erreicht der Prozessor 90 °C, geht alles auf Maximum. Zurück geht es erst nach einigen Minuten und in Stufen, damit die Lüfter nicht ständig auf und ab heulen.

🌈 **Licht im Gleichtakt.** Lüfter, Mainboard, RGB-Anschlüsse, RAM und Tastatur zeigen denselben Effekt synchron. Zur Wahl stehen 22 Effekte, von der Farbwelle bis zum Herzschlag.

🎨 **Zehn Skins und dein eigenes Bild.** Lade ein Foto, und Frostwave passt Zuschnitt, Farben und Lesbarkeit selbst an.

⌨️ **Tastenkürzel.** `Strg`+`Alt`+`F5` bis `F8` wechseln das Profil, `F9` schaltet das Licht.

<div align="center"><img src="bilder/skins.jpg" width="860" alt="Die zehn mitgelieferten Skins"></div>

## Warum so klein?

Leistung hatte Vorrang vor allem anderen. Das Programm ist in Rust geschrieben und zeichnet seine Oberfläche selbst. Es braucht keinen Browser, keine Laufzeitumgebung und keinen eigenen Treiber.

| Gemessen auf dem Entwicklungsrechner | |
|---|---|
| Installer und Programm zusammen | 1,5 MB |
| Fenster öffnen | rund 0,1 s |
| Arbeitsspeicher bei offenem Fenster | rund 30 MB |
| Prozessor bei laufender Farbwelle auf allen Geräten | unter 2 % der Gesamtleistung (8 Threads) |

## Welche Hardware

Frostwave ist für einen bestimmten PC entstanden. Auf anderen Geräten ist es **nicht getestet**.

| Gerät | Funktion |
|---|---|
| ASUS ROG Crosshair VIII Dark Hero | Pumpe, Temperatur, Aura-Licht, zwei RGB- und zwei ARGB-Anschlüsse |
| Lian-Li-Funklüfter der CL-Reihe | Drehzahl und Licht über den Funkcontroller |
| G.Skill-RGB-Arbeitsspeicher | Licht |
| ASUS ROG Azoth | Licht (Tastenanordnung ISO) |

Auf einem anderen Mainboard bleibt die Pumpensteuerung abgeschaltet, denn die Belegung des Lüfterchips unterscheidet sich von Modell zu Modell.

## Installieren

<img align="right" src="bilder/installer.jpg" width="330" alt="Installer">

1. [`Frostwave-Setup.exe`](https://github.com/t0m5d1n3r/frostwave/releases/latest) herunterladen und starten.
2. Auswählen, ob Frostwave bei der Anmeldung starten soll, und auf **Installieren** klicken.
3. L-Connect, AI Suite und Armoury Crate beenden oder deinstallieren. Sonst steuern zwei Programme dieselben Geräte.

Die Datei ist nicht signiert, deshalb kann Windows beim ersten Start warnen. Administratorrechte sind nötig, weil Lüfterchip und BIOS-Schnittstelle nur damit erreichbar sind.

**Entfernen:** Einstellungen → Apps → Frostwave → Deinstallieren. Lüfter, Pumpe und Licht laufen dann wieder mit den Einstellungen von Mainboard und Geräten. Deine Frostwave-Einstellungen bleiben auf Wunsch erhalten.

<br clear="right">

## Sicherheit geht vor

- Bleibt die Pumpe stehen, greift der Pumpenschutz.
- Beim Beenden stellt Frostwave die normalen Werte der Geräte wieder her.
- Trotzdem gilt: Das Programm greift direkt auf Hardware zu. **Du benutzt es auf eigene Gefahr.** Behalte nach dem ersten Start die Temperaturen im Blick.

## Selbst bauen

```
git clone https://github.com/t0m5d1n3r/frostwave
cd frostwave
cargo build --release
```

Gebaut wird mit Rust für `x86_64-pc-windows-gnu`; dafür muss `dlltool.exe` im Suchpfad liegen. Der Installer ist dasselbe Programm: Kopiere `Frostwave.exe` und nenne die Kopie `Frostwave-Setup.exe`.

`cargo test` prüft Regelung, Farben und Datenformate ohne echte Geräte.

## Quellen und Lizenz

- Die LED-Nummern der ROG Azoth stammen aus [OpenRGB](https://openrgb.org) (GPL-2.0-or-later).
- Das Datenformat der Lüfteranimationen ist [tinyuz](https://github.com/sisong/tinyuz). Der Encoder hier ist eine eigene Umsetzung.
- Das Funkprotokoll der Lüfter wurde durch Untersuchen der Herstellersoftware ermittelt, damit die Lüfter auch ohne sie funktionieren. Code oder Dateien der Hersteller sind hier nicht enthalten.

Frostwave steht unter der [GPL-2.0-or-later](LICENSE). Es ist ein privates Projekt und hat keine Verbindung zu ASUS, Lian Li oder G.Skill. Alle Marken gehören ihren Inhabern.

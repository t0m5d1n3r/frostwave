<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest"><img src="bilder/banner-de.png" width="100%" alt="Frostwave: Lüfter, Pumpe und Licht. Ein Winzling statt drei Programmen."></a>
</p>

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest"><img src="https://img.shields.io/github/v/release/t0m5d1n3r/frostwave?style=flat-square&label=version&color=14a9ef&labelColor=0b1026" alt="Neueste Version"></a>
  <img src="https://img.shields.io/badge/Windows-11-3f8cf3?style=flat-square&labelColor=0b1026" alt="Windows 11">
  <img src="https://img.shields.io/badge/Rust-nativ-5a6ff4?style=flat-square&logo=rust&logoColor=white&labelColor=0b1026" alt="Gebaut mit Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/lizenz-GPL--2.0+-6a55f5?style=flat-square&labelColor=0b1026" alt="Lizenz: GPL-2.0-or-later"></a>
</p>

<p align="center">
  <a href="README.md">English</a> &nbsp;·&nbsp; <b>Deutsch</b>
</p>

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe"><img src="bilder/download-de.png" width="300" alt="Für Windows laden"></a>
</p>

<p align="center">
  <a href="#-das-kann-es">Funktionen</a> ·
  <a href="#-zehn-skins-oder-dein-eigener">Skins</a> ·
  <a href="#-hardware">Hardware</a> ·
  <a href="#-installieren">Installieren</a> ·
  <a href="#-selbst-bauen">Selbst bauen</a>
</p>

---

**Frostwave ersetzt L-Connect 3, AI Suite 3 und Armoury Crate auf einem ganz bestimmten PC.** Es merkt, wenn du ein Spiel startest, dreht die Kühlung auf und wird danach wieder leise.

> [!IMPORTANT]
> Frostwave greift direkt auf Hardware zu und ist für die [unten genannten Geräte](#-hardware) gebaut. Mit anderen ist es nicht getestet.

## ⚡ Das kann es

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🎮 Merkt, wenn du spielst</h3>
      Spiel an: Die Lüfter laufen mit 1200 U/min, die Pumpe mit 60 %. Spiel aus: Alles ist wieder wie vorher. Die Werte sind frei wählbar, auch für jedes Spiel einzeln.
    </td>
    <td width="50%" valign="top">
      <h3>🌡️ Kühlt nach deinem Plan</h3>
      Vier Profile von leise bis volle Leistung, dazu Temperaturkurven für Lüfter und Pumpe zum Ziehen.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>🛡️ Drosselschutz</h3>
      Bei 90 °C geht alles auf Maximum. Zurück geht es erst nach einigen Minuten und in Stufen, damit die Lüfter nicht ständig aufheulen.
    </td>
    <td valign="top">
      <h3>🪶 Wirklich klein</h3>
      Eine Datei mit 1,5 MB, die ihre Oberfläche selbst zeichnet. Kein Browser, keine Laufzeitumgebung, kein eigener Treiber.
    </td>
  </tr>
</table>

### 🌈 Eine Welle durchs ganze Gehäuse

Lüfter, Mainboard, RGB-Anschlüsse, RAM und Tastatur zeigen denselben Effekt im Gleichtakt. Zur Wahl stehen 22 Effekte.

<p align="center"><img src="bilder/licht.svg" width="100%" alt="Animation: Eine Farbwelle läuft durch Lüfter, RAM und Tastatur"></p>

## 🎨 Zehn Skins, oder dein eigener

Samt, Stahl, Synthwave, Nordlicht und mehr. Oder du lädst ein eigenes Bild: Frostwave passt Ausschnitt und Farben an und hält die Schrift lesbar.

<p align="center"><img src="bilder/skins-de.webp" width="100%" alt="Animation: Frostwave wechselt durch seine zehn Skins"></p>

## 📊 Gemessen, nicht versprochen

| | Auf dem Entwicklungsrechner |
|---|---|
| Installer und Programm zusammen | **1,5 MB** |
| Fenster öffnen | **rund 0,1 s** |
| Arbeitsspeicher bei offenem Fenster | **rund 30 MB** |
| Prozessor bei Farbwelle auf allen Geräten | **unter 2 %** der Gesamtleistung (8 Threads) |

## 🔧 Hardware

| Gerät | Das steuert Frostwave |
|---|---|
| **ASUS ROG Crosshair VIII Dark Hero** | Pumpe, Temperatur, Aura-Licht, zwei RGB- und zwei ARGB-Anschlüsse |
| **Lian-Li-Funklüfter der CL-Reihe** | Drehzahl und Licht über den Funkcontroller |
| **G.Skill-RGB-Arbeitsspeicher** | Licht |
| **ASUS ROG Azoth** | Licht (Tastenanordnung ISO) |

Auf anderen Mainboards bleibt die Pumpensteuerung aus, denn der Lüfterchip ist bei jedem Modell anders belegt.

## 📦 Installieren

<img align="right" src="bilder/installer-de.jpg" width="340" alt="Installer von Frostwave">

1. [**Frostwave-Setup.exe**](https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe) herunterladen und starten.
2. Autostart und Verknüpfungen auswählen, dann auf **Installieren** klicken.
3. L-Connect, AI Suite und Armoury Crate beenden oder deinstallieren. Sonst steuern zwei Programme dieselben Geräte.

Frostwave spricht Deutsch und Englisch. Es richtet sich nach Windows; umschalten kannst du im Installer oder auf der Seite System.

Entfernen geht über Einstellungen → Apps → Frostwave. Deine Einstellungen kannst du behalten.

<br clear="right">

> [!NOTE]
> Die Datei ist nicht signiert, deshalb kann Windows beim ersten Mal warnen. Administratorrechte sind nötig, um Lüfterchip und BIOS-Schnittstelle zu erreichen.

<details>
<summary><b>Tastenkürzel</b></summary>
<br>

| Tasten | Wirkung |
|---|---|
| `Strg` + `Alt` + `F5` … `F8` | Profil: Automatik, Leise, Leistung, Manuell |
| `Strg` + `Alt` + `F9` | Licht an oder aus |

</details>

<details>
<summary><b>Wie sicher ist das?</b></summary>
<br>

Bleibt die Pumpe stehen, greift der Pumpenschutz. Beim Beenden stellt Frostwave die normalen Werte der Geräte wieder her. Trotzdem gilt: **Benutzung auf eigene Gefahr.** Behalte nach dem ersten Start die Temperaturen im Blick.

</details>

## 🦀 Selbst bauen

```sh
git clone https://github.com/t0m5d1n3r/frostwave
cd frostwave
cargo build --release
```

Gebaut wird für `x86_64-pc-windows-gnu`; dafür muss `dlltool.exe` im Suchpfad liegen. Der Installer ist dasselbe Programm: Kopiere `Frostwave.exe` und nenne die Kopie `Frostwave-Setup.exe`. `cargo test` läuft ohne echte Geräte.

## 💙 Quellen

- [OpenRGB](https://openrgb.org): LED-Nummern der ROG Azoth (GPL-2.0-or-later).
- [tinyuz](https://github.com/sisong/tinyuz): Format der Lüfteranimationen. Der Encoder hier ist eine eigene Umsetzung.
- Das Funkprotokoll der Lüfter wurde durch Untersuchen der Herstellersoftware ermittelt, damit die Lüfter auch ohne sie laufen. Code oder Dateien der Hersteller sind nicht enthalten.

Frostwave steht unter der [GPL-2.0-or-later](LICENSE). Es ist ein privates Projekt ohne Verbindung zu ASUS, Lian Li oder G.Skill. Alle Marken gehören ihren Inhabern.

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest"><img src="bilder/banner-de.svg" width="100%" alt="Frostwave: kühlt, wenn du spielst. Leise, wenn nicht."></a>
</p>

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest"><img src="https://img.shields.io/github/v/release/t0m5d1n3r/frostwave?style=flat-square&label=Version&color=14a9ef&labelColor=0b1026" alt="Version"></a>
  <img src="https://img.shields.io/badge/Windows-11-3f8cf3?style=flat-square&labelColor=0b1026" alt="Windows 11">
  <img src="https://img.shields.io/badge/Rust-nativ-5a6ff4?style=flat-square&logo=rust&logoColor=white&labelColor=0b1026" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/Lizenz-GPL--2.0+-6a55f5?style=flat-square&labelColor=0b1026" alt="GPL-2.0-or-later"></a>
</p>

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe"><img src="bilder/download-de.png" width="300" alt="Für Windows laden"></a>
</p>

<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <b>Deutsch</b></p>

<p align="center">
  <a href="#warum-frostwave">Warum Frostwave</a> · <a href="#funktionen">Funktionen</a> · <a href="#schnellstart">Schnellstart</a> · <a href="#kompatibilität">Kompatibilität</a> · <a href="#fragen-und-antworten">Fragen</a> · <a href="#mitmachen">Mitmachen</a>
</p>

---

<h2 align="center">Dein PC weiß, wann du spielst. Deine Kühlung jetzt auch.</h2>

**Startest du ein Spiel, drehen Lüfter und Pumpe auf. Hörst du auf, wird dein PC wieder leise.** Das macht Frostwave von allein. Dazu regelt und übertaktet es deine Grafikkarte, stellt Maus und Tastatur ein, lässt einen Lichteffekt über deine Geräte laufen und bringt dein eigenes GIF auf die Tastatur. Alles in einem einzigen Programm mit 1,6 MB.

## Warum Frostwave

| Vorteil | Was du davon hast |
|---|---|
| 🎮 **Reagiert auf Spiele, nicht nur auf Hitze** | Die Kühlung zieht an, sobald das Spiel startet. Kein Profil von Hand umschalten. |
| 🧹 **Ein Programm statt drei** | Auf dem PC, für den es entstand, hat es L-Connect 3, AI Suite 3 und Armoury Crate ersetzt. |
| 🌊 **Eine Welle, viele Marken** | Lian-Li-Lüfter, ASUS-Mainboard, G.Skill-RAM und ROG-Tastatur laufen im Takt. OpenRGB bringt weitere dazu. |
| 🚀 **Grafikkarte im Griff** | Leistungsgrenze, Takt und Temperaturgrenze für NVIDIA, AMD und Intel, bei NVIDIA auch die Lüfter. Neu: Messwerte und Speichertakt sind an einer RTX 3090 getestet, die übrigen Einstellungen noch nicht. |
| 🖱️ **Maus und Tastatur ohne Herstellersoftware** | Akku, DPI und Abtastrate für Razer, Logitech, Corsair, ASUS und ältere SteelSeries-Mäuse, je nach Gerät. Ebenfalls neu: Das Auslesen und das Ändern der DPI-Stufen sind an einer DeathAdder V3 Pro getestet, die übrigen Einstellungen noch nicht. |
| 🪶 **Kaum zu bemerken** | In Rust geschrieben. Weniger als 1 % des Prozessors und rund 3 MB Arbeitsspeicher im Hintergrund, während auf allen Geräten das Licht läuft. |
| 🔒 **Lässt Windows in Ruhe** | Installiert keinen Treiber und keinen Dienst. |
| 🔎 **Findet selbst, was noch fehlt** | Frostwave listet auf, was es noch nicht steuern kann, und schreibt einen Bericht, damit es eingebaut werden kann. |
| 📴 **Geht nie ins Internet** | Kein Konto, kein Datensammeln, keine Werbung. Der Code ist offen, du kannst es nachprüfen. |

> [!IMPORTANT]
> Frostwave ist noch jung. Getestet ist es auf einem einzigen PC; die [Kompatibilitätsliste](#kompatibilität) zeigt genau, was das umfasst. Bei allem anderen hilft [deine Rückmeldung](#mitmachen).

## Funktionen

### Kühlt, wenn du spielst. Leise, wenn nicht.

Frostwave erkennt Spiele aus der Spieleliste von Windows, deiner Steam-Bibliothek und jedem Ordner, den du hinzufügst. Die Lüfter gehen auf 1200 U/min und die Pumpe auf 60 %, oder auf deine eigenen Werte, auch für jedes Spiel einzeln. Danach ist alles wieder wie vorher.

<p align="center"><img src="bilder/spiel-de.svg" width="100%" alt="Animation: Startet ein Spiel, steigen die Lüfter von 800 auf 1200 U/min; danach geht es zurück"></p>

### Eine Welle durchs ganze Gehäuse

Frostwave behandelt Lüfter, Mainboard, RAM und Tastatur wie eine einzige Fläche, auch wenn sie von verschiedenen Marken stammen. Eine Farbwelle läuft synchron durch alle hindurch. 22 Effekte stehen zur Wahl.

<p align="center"><img src="bilder/licht.svg" width="100%" alt="Animation: Eine Farbwelle läuft durch Lüfter, RAM und Tastatur"></p>

### Dein GIF auf deiner Tastatur

Das Display der ROG Azoth läuft ohne Armoury Crate: Temperaturen und Auslastung, Uhrzeit, Akkustand, sechs Animationen oder dein eigenes GIF. Du siehst es laufen, bevor du es überträgst.

<p align="center"><img src="bilder/tastatur-de.webp" width="100%" alt="Animation: die Seite Tastatur mit laufender Vorschau von sechs Animationen und einem Feld zum Laden eines GIFs"></p>

### Schutz, der ruhig bleibt

- **Drosselschutz:** Bei 90 °C läuft alles auf Maximum und geht danach langsam zurück. Kein Auf und Ab der Lüfter alle paar Sekunden.
- **Pumpenschutz:** Bleibt die Pumpe stehen, läuft sie mit voller Leistung neu an, und du bekommst eine Warnung.
- **Vorsichtig mit deiner Hardware:** Ungetestete Kühlgeräte bleiben aus, bis du sie einschaltest.

### Grafikkarte, Maus und Tastatur an einem Ort

- **Grafikkarte:** Temperatur, Auslastung, Leistung und Drehzahl auf einen Blick. Bei NVIDIA stellst du auch die Lüfter, fest oder nach eigener Kurve, und die Leistungsgrenze. Bei Hitze dreht Frostwave immer auf, und beim Beenden regelt wieder die Karte.
- **Übertakten:** Kern- und Speichertakt, Temperaturgrenze und Höchsttakt, bei AMD und Intel auch die Spannung, soweit der Treiber es erlaubt. Du schaltest es erst frei. Nach einem Absturz wendet Frostwave nichts von allein wieder an.
- **Maus und Tastatur:** Akkustand, DPI und Abtastrate ohne das Programm des Herstellers. Bei vielen Razer-Mäusen auch die bis zu fünf DPI-Stufen, die du an der Maus umschaltest, dazu Ruhezustand und Akkuwarnung. Geändert wird nur, was du mit einem Klick bestätigst.

Das alles ist neu. Getestet sind bisher Messwerte und Speichertakt einer RTX 3090 sowie Messwerte und DPI-Stufen einer Razer DeathAdder V3 Pro. Die übrigen Einstellungen, etwa Lüfter der Grafikkarte, Leistungsgrenze, Kerntakt und Abtastrate, sind eingebaut, aber noch nicht an echten Geräten bestätigt.

### Sieht nach dir aus

Zehn Skins, vom hellen Arktis bis zur Neonstadt bei Nacht. Oder lade dein eigenes Bild: Frostwave schneidet es zu, sucht passende Farben aus und hält die Schrift lesbar.

<p align="center"><img src="bilder/skins-de.webp" width="100%" alt="Animation: Frostwave wechselt durch seine zehn Skins"></p>

### Mit wenigen Klicks eingerichtet

Das Setup findet Mainboard, Lüftersteuerungen, RAM, Tastatur und Maus. Du schaltest ein, was Frostwave steuern soll, fertig. Ändern kannst du es jederzeit.

Du siehst nur, was dein PC wirklich hat: Ohne steuerbare Pumpe gibt es keine Pumpenregler, ohne Tastatur mit Display keine Seite dafür.

Neue Lian-Li-Funklüfter? Frostwave findet sie und koppelt sie mit einem Klick, ohne L-Connect.

<p align="center"><img src="bilder/setup-de.webp" width="560" alt="Animation des Setups mit Beispielgeräten: suchen, Geräte wählen, Optionen wählen, fertig"></p>

### Deine Hardware fehlt? Frostwave merkt es selbst

Du musst nichts heraussuchen. Auf der Seite System steht von selbst, welche Geräte Frostwave gefunden hat, aber noch nicht steuern kann.

1. **Ansehen:** Ein Klick zeigt dir den ganzen Bericht als Text. Seriennummern, Benutzer- und PC-Name stehen nicht darin.
2. **Kopieren:** Der zweite Klick kopiert ihn und öffnet das Formular auf GitHub.
3. **Abschicken:** Du fügst ihn ein und schickst ihn selbst ab. Frostwave sendet nichts.

Mit deinem Bericht lässt sich prüfen, ob und wie dein Gerät eingebaut werden kann.

### Und außerdem

- **Vier Profile:** Automatik, Leise, Leistung und Manuell, auch per Tastenkürzel.
- **Kühlkurven,** die du mit der Maus ziehst.
- **Dunkel, wenn du weg bist:** Das Licht geht aus, wenn der PC gesperrt ist, der Bildschirm aus ist oder nach Zeitplan.
- **Deutsch und Englisch:** richtet sich nach Windows oder nach deiner Wahl.

## Schnellstart

1. [**Frostwave-Setup.exe**](https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe) herunterladen und starten.
2. Erkannte Geräte prüfen, dann auf **Weiter** und **Installieren** klicken.
3. Andere Steuerprogramme wie L-Connect, AI Suite, Armoury Crate, iCUE oder NZXT CAM beenden oder deinstallieren. Zwei Programme am selben Gerät kommen sich in die Quere.

> [!NOTE]
> Die Datei ist nicht signiert, deshalb kann Windows beim ersten Mal warnen. Die SHA-256-Prüfsumme steht bei der [Veröffentlichung](https://github.com/t0m5d1n3r/frostwave/releases/latest). Administratorrechte sind nötig, um Lüfterchip und BIOS-Schnittstelle zu erreichen.

## Kompatibilität

✅ an einem echten PC getestet &nbsp;·&nbsp; 🧪 nach öffentlicher Dokumentation gebaut, noch nicht getestet

| | Gerät | Lüfter und Pumpe | Licht | Von Anfang an an |
|:-:|---|---|---|:-:|
| ✅ | ASUS ROG Crosshair VIII Dark Hero | Pumpe, Temperatur | Mainboard, 2 RGB- und 2 ARGB-Anschlüsse | Ja |
| ✅ | Lian-Li-Funklüfter der CL-Reihe, auch das Koppeln | Lüfter | Ja | Ja |
| 🧪 | Andere Lian-Li-Funklüfter am selben Controller | Lüfter | Ja | Ja |
| ✅ | G.Skill-RGB-RAM auf diesem Mainboard | – | Ja | Ja |
| ✅ | ASUS ROG Azoth, Tastenanordnung ISO, über den Funkempfänger | – | Ja, dazu das Display | Ja |
| 🧪 | Jede Marke mit [HID LampArray](https://learn.microsoft.com/windows-hardware/design/component-guidelines/dynamic-lighting-devices) (dynamische Beleuchtung in Windows) | – | Ja | Ja |
| 🧪 | [Von OpenRGB unterstützte Geräte](https://openrgb.org/devices.html), etwa viele von Corsair, Razer, Logitech, MSI und Gigabyte | – | Solange OpenRGB mit eingeschaltetem SDK-Server läuft | Ja |
| 🧪 | Corsair Commander Pro, Obsidian 1000D | Lüfter | – | Nein |
| 🧪 | NZXT Smart Device V2, RGB & Fan Controller | Lüfter | – | Nein |
| 🧪 | NZXT Kraken X, Z, 2023 und Elite | Pumpe, außer beim Kraken X auch Lüfter | – | Nein |
| 🧪 | Rund 170 ASUS-Mainboards, 300er bis 500er Reihe | Nur Temperatur, falls derselbe Lüfterchip verbaut ist | – | Ja |
| 🧪 | NVIDIA-Grafikkarten aller Marken mit eigenen Lüftern | Messwerte, Lüfter, Leistungsgrenze, Übertakten | Über OpenRGB | Ja, die Lüfter regelt zunächst die Karte |
| 🧪 | Grafikkarten von AMD und Intel | Messwerte; Leistungsgrenze und Übertakten, wenn der Treiber es anbietet | Über OpenRGB | Ja |

**Mäuse und Tastaturen** (🧪, an einem echten Gerät getestet sind bisher das Auslesen und die DPI-Stufen der DeathAdder V3 Pro)

| Marke | Akku | DPI | Abtastrate | Umfang |
|---|:-:|:-:|:-:|---|
| Razer | Ja | Ja | Ja | Rund 75 Mäuse und 13 Tastaturen, etwa DeathAdder V3 Pro, Viper V2 Pro und BlackWidow V4 |
| Logitech | Ja | Ja | Ja | Geräte mit HID++ 2.0, am Kabel oder an Lightspeed-, Unifying- und Bolt-Empfängern |
| Corsair | Ja | Ja | Ja | Geräte mit dem neueren Bragi-Protokoll, etwa Dark Core RGB Pro, K70 Pro und K100 |
| ASUS | – | Ja | Ja | 20 ROG- und TUF-Mäuse |
| SteelSeries | – | Nur setzen | Nur setzen | Ältere Rival, Sensei und Kinzu; neuere Modelle fehlen noch |

**Bekannte Grenzen**

- Lüfter an anderen Mainboards lassen sich nicht steuern. Der Lüfterchip ist bei jedem Modell anders belegt, und ein falscher Wert könnte eine Pumpe anhalten.
- Kühlkurven und Drosselschutz brauchen die Prozessortemperatur. Auf Mainboards, die oben nicht genannt sind, ist sie nicht lesbar, deshalb blendet Frostwave beides dort aus.
- Geräte ohne Schalter werden nur erkannt, nicht gesteuert.
- Grafikkarte: Lüfter lassen sich nur bei NVIDIA stellen, und Frostwave bedient nur eine Karte. Die Spannung einer NVIDIA-Karte fehlt, weil NVIDIA dafür keinen Befehl veröffentlicht. Bei AMD geht das Übertakten nur mit Karten, deren Treiber Overdrive 8 anbietet. Wird Frostwave gewaltsam beendet, bleiben Lüfter und Takt auf ihrem letzten Wert, bis Frostwave wieder startet.
- Mäuse und Tastaturen: Solange Razer Synapse, G HUB, iCUE, Armoury Crate oder SteelSeries GG laufen, wartet Frostwave bei den Geräten dieser Marke. Bei Logitech kann ein Profil im Speicher der Maus die Werte überschreiben.
- Im Display der Azoth ist Platz für eine Animation, in 16 Graustufen. Längere GIFs werden auf 36 Bilder gekürzt. Getestet ist die Übertragung einer mitgelieferten Animation; eigene GIFs nehmen denselben Weg, wurden aber noch nicht an einer echten Tastatur ausprobiert.

## Absichtlich klein

| Gemessen auf dem Entwicklungs-PC | |
|---|---|
| Installer und Programm in einer Datei | **1,6 MB** |
| Fenster öffnen | **0,2 bis 0,4 s**, bei Neo-City etwa 1 s |
| Arbeitsspeicher im Hintergrund | **etwa 3 MB**, bevor das Fenster zum ersten Mal offen war |
| Arbeitsspeicher mit offenem Fenster | **etwa 60 MB** |
| Prozessor bei einer Welle auf allen Geräten | **etwa 0,7 %** der Gesamtleistung (8 Threads) |

## Fragen und Antworten

<details>
<summary><b>Ist das sicher für meine Hardware?</b></summary>
<br>

Frostwave schreibt nur an Geräte, die es kennt. Ungetestete Kühlung bleibt aus, bis du sie einschaltest. Beim Beenden gelten wieder die normalen Werte. Trotzdem gilt: **Nutzung auf eigene Gefahr.** Behalte nach dem ersten Start die Temperaturen im Blick.

</details>

<details>
<summary><b>Mein Gerät steht in der Liste, hat aber keinen Schalter. Warum?</b></summary>
<br>

Frostwave erkennt es, kann es aber nicht steuern. Ist es ein RGB-Gerät, installiere [OpenRGB](https://openrgb.org), starte dort den SDK-Server und klicke auf der Seite System auf **Neu suchen**.

</details>

<details>
<summary><b>Mein Gerät fehlt ganz. Was kann ich tun?</b></summary>
<br>

Öffne die Seite System. Unter **Noch nicht steuerbar** listet Frostwave von selbst auf, was es gefunden hat, aber noch nicht steuern kann. Lüfter, die direkt am Mainboard hängen, melden ihr Modell nicht; die kannst du dazuschreiben. Im Bericht stehen Mainboard, Speichermodule, Grafikkarte und die technischen Angaben der USB- und Bluetooth-Geräte. Seriennummern, Benutzer- und PC-Name, Dateien und Spiele stehen nicht darin.

Du siehst den ganzen Bericht als Text und kannst jede Zeile löschen. Der zweite Knopf kopiert ihn und öffnet das Formular auf GitHub, dort fügst du ihn ein. Dafür brauchst du ein GitHub-Konto, und der Bericht ist dann öffentlich. Frostwave selbst sendet nichts.

Ein Bericht ist der erste Schritt, keine Zusage: Manche Geräte lassen sich nur mit einem eigenen Treiber oder gar nicht steuern.

</details>

<details>
<summary><b>Warum fehlen bei mir Seiten, die auf den Bildern zu sehen sind?</b></summary>
<br>

Frostwave zeigt nur, was es auf deinem PC steuern kann. Die Bilder stammen von einem PC, auf dem alles vorhanden ist. Schaltest du ein Gerät auf der Seite System ein, erscheint auch die passende Seite. Deine Einstellungen bleiben gespeichert, wenn ein Gerät fehlt.

</details>

<details>
<summary><b>Wie kopple ich Lian-Li-Funklüfter?</b></summary>
<br>

Schließ die Lüfter an den Strom an und beende L-Connect. Auf der Seite System gibt es den Bereich **Lian-Li-Funklüfter**. Neue Lüfter erscheinen dort von selbst; klick auf **Koppeln**. Lüfter, die zu einem anderen, gerade laufenden Controller gehören, lassen sich nicht übernehmen. Ist dieser Controller nicht zu empfangen, fragt Frostwave vorher nach. **Entkoppeln** gibt eine Gruppe wieder frei.

</details>

<details>
<summary><b>Das Licht flackert oder ändert sich von selbst</b></summary>
<br>

Wahrscheinlich steuert noch ein anderes Programm mit. Beende die Software des Herstellers und schalte in den Windows-Einstellungen unter Personalisierung → Dynamische Beleuchtung das Gerät aus.

</details>

<details>
<summary><b>Das Display der Tastatur bleibt nach einer Übertragung schwarz</b></summary>
<br>

Wahrscheinlich wurde die Übertragung unterbrochen. Schalte die Tastatur aus und wieder ein und übertrage noch einmal. Hilft das nicht, wähle auf der Seite Tastatur **Werksanimation**. Lass die Tastatur während der etwa 15 Sekunden eingeschaltet.

</details>

<details>
<summary><b>Welche Tastenkürzel gibt es?</b></summary>
<br>

| Tasten | Wirkung |
|---|---|
| <kbd>Strg</kbd> + <kbd>Alt</kbd> + <kbd>F5</kbd> … <kbd>F8</kbd> | Profil: Automatik, Leise, Leistung, Manuell |
| <kbd>Strg</kbd> + <kbd>Alt</kbd> + <kbd>F9</kbd> | Licht an oder aus |

</details>

<details>
<summary><b>Wie aktualisiere oder entferne ich es?</b></summary>
<br>

Zum Aktualisieren das neue Setup starten, deine Einstellungen bleiben. Entfernen geht über Windows-Einstellungen → Apps → Frostwave. Deine Einstellungen kannst du behalten.

</details>

## Mitmachen

Am meisten hilfst du, wenn du Frostwave mit Hardware ausprobierst, die mit 🧪 markiert ist oder noch fehlt, und auf der Seite System unter **Noch nicht steuerbar** einen Bericht schickst. Ohne Programm geht es [**direkt auf GitHub**](https://github.com/t0m5d1n3r/frostwave/issues/new/choose). „Funktioniert“ ist genauso wertvoll wie eine Fehlermeldung. Hinweise zum Code stehen in [CONTRIBUTING.md](CONTRIBUTING.md) (Englisch).

<details>
<summary><b>Selbst bauen</b></summary>
<br>

```sh
git clone https://github.com/t0m5d1n3r/frostwave
cd frostwave
cargo build --release
```

Das Projekt nutzt das Ziel `x86_64-pc-windows-gnu`, dafür muss `dlltool.exe` im Pfad liegen. Der Installer ist dasselbe Programm: `Frostwave.exe` kopieren und die Kopie `Frostwave-Setup.exe` nennen. `cargo test` läuft ohne echte Geräte.

</details>

## Quellen

- [OpenRGB](https://openrgb.org): LED-Nummern der ROG Azoth, SDK-Protokoll
- [OpenRazer](https://github.com/openrazer/openrazer): Gerätetabelle und Befehle für Razer
- [Solaar](https://github.com/pwr-Solaar/Solaar): Befehle für Logitech (HID++ 2.0)
- [ckb-next](https://github.com/ckb-next/ckb-next): Befehle für Corsair (Bragi)
- [libratbag](https://github.com/libratbag/libratbag): Gerätetabellen und Befehle für ASUS- und SteelSeries-Mäuse
- [NVML](https://developer.nvidia.com/management-library-nvml): Schnittstelle für NVIDIA-Grafikkarten
- [ADL](https://github.com/GPUOpen-LibrariesAndSDKs/display-library) und [IGCL](https://github.com/intel/drivers.gpu.control-library): Schnittstellen zum Übertakten von AMD und Intel
- [rog-azoth-oled](https://github.com/awesomehy/rog-azoth-oled), rog-azoth-control und azoth-nn: Befehle für das Display der ROG Azoth
- [Linux-Kernel](https://kernel.org): Befehle aus corsair-cpro, nzxt-smart2, nzxt-kraken3 und nct6775
- [ArduinoHidForWindows](https://github.com/microsoft/ArduinoHidForWindows): Aufbau der Berichte von HID LampArray
- [lian-li-linux](https://github.com/sgtaziz/lian-li-linux): Ablauf beim Koppeln der Funklüfter
- [tinyuz](https://github.com/sisong/tinyuz): Format der Lüfteranimationen; der Encoder hier ist eine eigene Umsetzung

Das Funkprotokoll der Lüfter wurde durch Untersuchen der Herstellersoftware ermittelt. Code oder Dateien der Hersteller sind nicht enthalten.

Lizenz: [GPL-2.0-or-later](LICENSE). Privates Projekt ohne Verbindung zu den genannten Herstellern. Alle Marken gehören ihren Inhabern.

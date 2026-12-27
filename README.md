<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest"><img src="bilder/banner-en.png" width="100%" alt="Frostwave: fans, pump and lights. One tiny app instead of three."></a>
</p>

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest"><img src="https://img.shields.io/github/v/release/t0m5d1n3r/frostwave?style=flat-square&label=release&color=14a9ef&labelColor=0b1026" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Windows-11-3f8cf3?style=flat-square&labelColor=0b1026" alt="Windows 11">
  <img src="https://img.shields.io/badge/Rust-native-5a6ff4?style=flat-square&logo=rust&logoColor=white&labelColor=0b1026" alt="Made with Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--2.0+-6a55f5?style=flat-square&labelColor=0b1026" alt="License: GPL-2.0-or-later"></a>
</p>

<p align="center">
  <b>English</b> &nbsp;·&nbsp; <a href="README.de.md">Deutsch</a>
</p>

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe"><img src="bilder/download-en.png" width="300" alt="Download for Windows"></a>
</p>

<p align="center">
  <a href="#-highlights">Highlights</a> ·
  <a href="#-ten-looks-or-your-own">Skins</a> ·
  <a href="#-hardware">Hardware</a> ·
  <a href="#-install">Install</a> ·
  <a href="#-build-from-source">Build</a>
</p>

---

**Frostwave replaces L-Connect 3, AI Suite 3 and Armoury Crate on one very specific PC.** It notices when you start a game, turns up the cooling and goes quiet again afterwards.

> [!IMPORTANT]
> Frostwave talks directly to hardware and was built for the [devices listed below](#-hardware). Nothing else has been tested.

## ⚡ Highlights

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🎮 Knows when you play</h3>
      Start a game: fans go to 1200 rpm, the pump to 60 %. Quit it: everything returns to where it was. You can change these values, even for each game.
    </td>
    <td width="50%" valign="top">
      <h3>🌡️ Cools your way</h3>
      Four profiles from quiet to full power, plus draggable temperature curves for fans and pump.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>🛡️ Throttle guard</h3>
      At 90 °C everything goes to maximum. It steps down slowly after a few minutes, so the fans don't keep surging.
    </td>
    <td valign="top">
      <h3>🪶 Really small</h3>
      One 1.5 MB file that draws its own interface. No browser engine, no runtime, no driver of its own.
    </td>
  </tr>
</table>

### 🌈 One wave through the whole case

Fans, motherboard, RGB headers, memory and keyboard show the same effect in sync. Choose from 22 effects.

<p align="center"><img src="bilder/licht.svg" width="100%" alt="Animation: one colour wave runs through fans, memory and keyboard"></p>

## 🎨 Ten looks, or your own

Velvet, steel, synthwave, northern lights and more. Or load your own picture: Frostwave crops it, picks matching colours and keeps the text readable.

<p align="center"><img src="bilder/skins-en.webp" width="100%" alt="Animation: Frostwave switching between its ten skins"></p>

## 📊 Measured, not promised

| | On the development PC |
|---|---|
| Installer and app together | **1.5 MB** |
| Opening the window | **about 0.1 s** |
| Memory with the window open | **about 30 MB** |
| CPU with a colour wave on all devices | **under 2 %** of total capacity (8 threads) |

## 🔧 Hardware

| Device | What Frostwave controls |
|---|---|
| **ASUS ROG Crosshair VIII Dark Hero** | Pump, temperature, Aura lighting, two RGB and two ARGB headers |
| **Lian Li wireless fans, CL series** | Speed and lighting through the wireless controller |
| **G.Skill RGB memory** | Lighting |
| **ASUS ROG Azoth** | Lighting (ISO layout) |

On any other motherboard, pump control stays off, because the fan chip is wired differently on every model.

## 📦 Install

<img align="right" src="bilder/installer-en.jpg" width="340" alt="Frostwave installer">

1. Download [**Frostwave-Setup.exe**](https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe) and run it.
2. Choose autostart and shortcuts, then click **Install**.
3. Close or uninstall L-Connect, AI Suite and Armoury Crate. Otherwise two apps fight over the same devices.

Frostwave speaks English and German. It follows your Windows language; you can switch in the installer or on the System page.

To remove it, go to Settings → Apps → Frostwave. You can keep your settings.

<br clear="right">

> [!NOTE]
> The file is not signed, so Windows may warn you the first time. Administrator rights are required to reach the fan chip and the BIOS interface.

<details>
<summary><b>Keyboard shortcuts</b></summary>
<br>

| Keys | Action |
|---|---|
| `Ctrl` + `Alt` + `F5` … `F8` | Profile: automatic, quiet, performance, manual |
| `Ctrl` + `Alt` + `F9` | Lights on or off |

</details>

<details>
<summary><b>How safe is it?</b></summary>
<br>

If the pump stops, the pump protection steps in. When you quit, Frostwave restores the devices' normal values. Still, **use it at your own risk** and keep an eye on temperatures after the first start.

</details>

## 🦀 Build from source

```sh
git clone https://github.com/t0m5d1n3r/frostwave
cd frostwave
cargo build --release
```

The project is built with the `x86_64-pc-windows-gnu` target, which needs `dlltool.exe` in your path. The installer is the same program: copy `Frostwave.exe` and name the copy `Frostwave-Setup.exe`. `cargo test` runs without real devices.

## 💙 Credits

- [OpenRGB](https://openrgb.org): LED numbers of the ROG Azoth (GPL-2.0-or-later).
- [tinyuz](https://github.com/sisong/tinyuz): the format used for fan animations. The encoder here is an independent implementation.
- The wireless fan protocol was worked out by examining the vendor's software, so the fans can run without it. No vendor code or files are included.

Frostwave is licensed under [GPL-2.0-or-later](LICENSE). It is a private project with no connection to ASUS, Lian Li or G.Skill. All trademarks belong to their owners.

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

**Frostwave started as a replacement for L-Connect 3, AI Suite 3 and Armoury Crate on one PC. Now it detects your hardware during setup and lets you pick what it controls.** It notices when you start a game, turns up the cooling and goes quiet again afterwards.

> [!IMPORTANT]
> Frostwave talks directly to hardware. Only the [devices marked as tested](#-hardware) have been tried on a real PC. Everything else follows public documentation and needs your feedback.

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
      One 1.6 MB file that draws its own interface. No browser engine, no runtime, no driver of its own.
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
| Installer and app together | **1.6 MB** |
| Opening the window | **about 0.1 s** |
| Memory with the window open | **about 30 MB** |
| CPU with a colour wave on all devices | **under 2 %** of total capacity (8 threads) |

## 🔧 Hardware

Setup looks for motherboard, fan controllers, memory, keyboard and mouse. You then switch on what Frostwave should control. You can change it later on the System page.

### Tested on a real PC

| Device | What Frostwave controls |
|---|---|
| **ASUS ROG Crosshair VIII Dark Hero** | Pump, temperature, Aura lighting, two RGB and two ARGB headers |
| **Lian Li wireless fans, CL series** | Speed and lighting through the wireless controller |
| **G.Skill RGB memory** | Lighting |
| **ASUS ROG Azoth** | Lighting (ISO layout) |

### Built from public documentation, not tested yet

| Device | What Frostwave controls | On by default |
|---|---|---|
| **Keyboards, mice and more with HID LampArray** (Windows Dynamic Lighting), any brand | Lighting | Yes |
| **Hundreds of RGB devices through [OpenRGB](https://openrgb.org)**, for example Corsair, Razer, Logitech, MSI, Gigabyte, ASRock | Lighting, in sync | Yes, while OpenRGB runs with its SDK server on |
| **Corsair Commander Pro**, Obsidian 1000D | Fans | No |
| **NZXT Smart Device V2, RGB & Fan Controller** | Fans | No |
| **NZXT Kraken X, Z, 2023, Elite** | Pump, fans | No |
| **About 170 ASUS motherboards** (300, 400 and 500 series) | Processor temperature only, if the board has the same fan chip | Yes |

### What it cannot do

- Control fans plugged into motherboards other than the Crosshair VIII Dark Hero. The fan chip is wired differently on every model, and a wrong value could stop a pump.
- Read the processor temperature on other brands. Temperature curves and the throttle guard do nothing there.
- Control devices that are only detected. Setup shows them without a switch.

If a device misbehaves, switch it off on the System page and [open an issue](https://github.com/t0m5d1n3r/frostwave/issues). If Windows controls the same lights, turn off Dynamic Lighting for that device in Windows Settings.

## 📦 Install

<img align="right" src="bilder/installer-en.jpg" width="340" alt="Frostwave installer">

1. Download [**Frostwave-Setup.exe**](https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe) and run it.
2. Check the detected devices, choose autostart and shortcuts, then click **Install**.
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
- [Linux kernel](https://kernel.org) drivers corsair-cpro, nzxt-smart2, nzxt-kraken3 and nct6775: commands for fan controllers and the list of ASUS boards (GPL-2.0-or-later).
- [ArduinoHidForWindows](https://github.com/microsoft/ArduinoHidForWindows): report layout of HID LampArray (MIT).
- [tinyuz](https://github.com/sisong/tinyuz): the format used for fan animations. The encoder here is an independent implementation.
- The wireless fan protocol was worked out by examining the vendor's software, so the fans can run without it. No vendor code or files are included.

Frostwave is licensed under [GPL-2.0-or-later](LICENSE). It is a private project with no connection to ASUS, Lian Li, G.Skill or any other manufacturer named here. All trademarks belong to their owners.

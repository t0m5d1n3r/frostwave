<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest"><img src="bilder/banner-en.svg" width="100%" alt="Frostwave: cool when you play, quiet when you don't."></a>
</p>

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest"><img src="https://img.shields.io/github/v/release/t0m5d1n3r/frostwave?style=flat-square&label=release&color=14a9ef&labelColor=0b1026" alt="release"></a>
  <img src="https://img.shields.io/badge/Windows-11-3f8cf3?style=flat-square&labelColor=0b1026" alt="Windows 11">
  <img src="https://img.shields.io/badge/Rust-native-5a6ff4?style=flat-square&logo=rust&logoColor=white&labelColor=0b1026" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--2.0+-6a55f5?style=flat-square&labelColor=0b1026" alt="GPL-2.0-or-later"></a>
</p>

<p align="center">
  <a href="https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe"><img src="bilder/download-en.png" width="300" alt="Download for Windows"></a>
</p>

<p align="center"><b>English</b> &nbsp;·&nbsp; <a href="README.de.md">Deutsch</a></p>

<p align="center">
  <a href="#why-frostwave">Why Frostwave</a> · <a href="#features">Features</a> · <a href="#quick-start">Quick start</a> · <a href="#compatibility">Compatibility</a> · <a href="#faq">FAQ</a> · <a href="#contributing">Contributing</a>
</p>

---

<h2 align="center">Your PC knows when you play. Now your cooling does too.</h2>

**Start a game and fans and pump speed up. Quit, and your PC goes quiet again.** Frostwave does that on its own. It also controls and overclocks your graphics card, sets up your mouse and keyboard, runs one light effect across your devices and puts your own GIF on your keyboard. All in a single 1.6 MB app.

## Why Frostwave

| Benefit | What you get |
|---|---|
| 🎮 **Reacts to games, not just to heat** | Cooling steps up as soon as the game starts. No profile to switch by hand. |
| 🧹 **One app instead of three** | On the PC it was built for, it replaced L-Connect 3, AI Suite 3 and Armoury Crate. |
| 🌊 **One wave, many brands** | Lian Li fans, ASUS board, G.Skill memory and ROG keyboard run in step. OpenRGB adds more. |
| 🚀 **Your graphics card under control** | Power limit, clocks and temperature limit for NVIDIA, AMD and Intel, plus fans on NVIDIA. New: readings and memory clock are tested on an RTX 3090, the other settings are not yet. |
| 🖱️ **Mouse and keyboard without vendor software** | Battery, DPI and polling rate for Razer, Logitech, Corsair, ASUS and older SteelSeries mice, depending on the device. Also new: reading and changing DPI stages are tested on a DeathAdder V3 Pro, the other settings are not yet. |
| 🪶 **Hardly noticeable** | Written in Rust. Less than 1 % of the processor and about 3 MB of memory in the background, with lights running on all devices. |
| 🔒 **Leaves Windows alone** | Installs no driver and no service. |
| 🔎 **Finds out what is missing** | Frostwave lists what it cannot control yet and writes a report, so support can be added. |
| 📴 **Never goes online** | No account, no telemetry, no ads. The code is open, so you can check. |

> [!IMPORTANT]
> Frostwave is young. It has been tested on one PC, and [the compatibility list](#compatibility) shows exactly what that covers. For everything else, [your report](#contributing) helps.

## Features

### Cool when you play, quiet when you don't

Frostwave recognises games from the Windows game list, your Steam library and any folder you add. Fans go to 1200 rpm and the pump to 60 %, or to whatever you choose, even per game. When you quit, everything returns to normal.

<p align="center"><img src="bilder/spiel-en.svg" width="100%" alt="Animation: when a game starts, the fans go from 800 to 1200 rpm and back afterwards"></p>

### One wave through the whole case

Frostwave treats fans, motherboard, memory and keyboard as one surface, even when they come from different brands. A colour wave runs through all of them in sync. Pick from 22 effects.

<p align="center"><img src="bilder/licht.svg" width="100%" alt="Animation: one colour wave runs through fans, memory and keyboard"></p>

### Your GIF on your keyboard

The ROG Azoth display works without Armoury Crate: live temperatures and load, clock, battery, six animations or your own GIF. You see it move before you transfer it.

<p align="center"><img src="bilder/tastatur-en.webp" width="100%" alt="Animation: the Keyboard page with moving previews of six animations and a button to load a GIF"></p>

### Protection that stays calm

- **Throttle guard:** at 90 °C everything goes to maximum, then steps down slowly. No fans surging up and down every few seconds.
- **Pump protection:** if the pump stops, it restarts at full power and you get a warning.
- **Careful with your hardware:** untested cooling devices stay off until you switch them on.

### Graphics card, mouse and keyboard in one place

- **Graphics card:** temperature, load, power and fan speed at a glance. On NVIDIA you can also set the fans, fixed or by your own curve, and the power limit. When it gets hot, Frostwave always speeds them up, and the card takes over again when Frostwave closes.
- **Overclocking:** core and memory clock, temperature limit and maximum clock, on AMD and Intel also voltage, as far as the driver allows. You unlock it first. After a crash, Frostwave never reapplies anything by itself.
- **Mouse and keyboard:** battery, DPI and polling rate without the vendor's software. Many Razer mice also get their up to five DPI stages, which you switch with the button on the mouse, plus sleep timer and low battery alert. Nothing changes until you confirm it with a click.

All of this is new. Tested so far: the readings and the memory clock of an RTX 3090, and the readings and DPI stages of a Razer DeathAdder V3 Pro. The other settings, such as graphics card fans, power limit, core clock and polling rate, are built in but not yet confirmed on real devices.

### Looks like yours

Ten skins, from bright Arctic to a neon city at night. Or load your own picture: Frostwave crops it, picks matching colours and keeps the text readable.

<p align="center"><img src="bilder/skins-en.webp" width="100%" alt="Animation: Frostwave switching between its ten skins"></p>

### Set up in a few clicks

Setup finds your motherboard, fan controllers, memory, keyboard and mouse. Switch on what Frostwave should control, done. You can change it any time.

You only see what your PC really has: no pump to control means no pump sliders, and no keyboard with a display means no page for it.

New Lian Li wireless fans? Frostwave finds them and pairs them with one click, without L-Connect.

<p align="center"><img src="bilder/setup-en.webp" width="560" alt="Animation of setup with example devices: search, pick devices, choose options, done"></p>

### Hardware missing? Frostwave notices

You don't have to look anything up. The System page lists by itself which devices Frostwave has found but cannot control yet.

1. **View:** one click shows you the whole report as text. Serial numbers, user name and PC name are not in it.
2. **Copy:** the second click copies it and opens the form on GitHub.
3. **Send:** you paste it and send it yourself. Frostwave sends nothing.

Your report shows whether and how support for your device can be added.

### And also

- **Four profiles:** automatic, quiet, performance and manual, also on keyboard shortcuts.
- **Cooling curves** you shape by dragging.
- **Dark when you are away:** lights go off when the PC is locked, when the screen is off or on a schedule.
- **English and German:** follows Windows, or switch it yourself.

## Quick start

1. Download [**Frostwave-Setup.exe**](https://github.com/t0m5d1n3r/frostwave/releases/latest/download/Frostwave-Setup.exe) and run it.
2. Check the detected devices, then click **Next** and **Install**.
3. Close or uninstall other control software such as L-Connect, AI Suite, Armoury Crate, iCUE or NZXT CAM. Two apps on the same device get in each other's way.

> [!NOTE]
> The file is not signed, so Windows may warn you the first time. The SHA-256 checksum is in the [release notes](https://github.com/t0m5d1n3r/frostwave/releases/latest). Frostwave needs administrator rights to reach the fan chip and the BIOS interface.

## Compatibility

✅ tested on a real PC &nbsp;·&nbsp; 🧪 built from public documentation, not tested yet

| | Device | Fans and pump | Lighting | On by default |
|:-:|---|---|---|:-:|
| ✅ | ASUS ROG Crosshair VIII Dark Hero | Pump, temperature | Board, 2 RGB and 2 ARGB headers | Yes |
| ✅ | Lian Li wireless fans, CL series, including pairing | Fans | Yes | Yes |
| 🧪 | Other Lian Li wireless fans on the same controller | Fans | Yes | Yes |
| ✅ | G.Skill RGB memory, on the board above | – | Yes | Yes |
| ✅ | ASUS ROG Azoth, ISO layout, through its wireless receiver | – | Yes, plus the display | Yes |
| 🧪 | Any brand with [HID LampArray](https://learn.microsoft.com/windows-hardware/design/component-guidelines/dynamic-lighting-devices) (Windows Dynamic Lighting) | – | Yes | Yes |
| 🧪 | [Devices supported by OpenRGB](https://openrgb.org/devices.html), such as many from Corsair, Razer, Logitech, MSI and Gigabyte | – | While OpenRGB runs with its SDK server on | Yes |
| 🧪 | Corsair Commander Pro, Obsidian 1000D | Fans | – | No |
| 🧪 | NZXT Smart Device V2, RGB & Fan Controller | Fans | – | No |
| 🧪 | NZXT Kraken X, Z, 2023 and Elite | Pump, and fans except on Kraken X | – | No |
| 🧪 | About 170 ASUS motherboards, 300 to 500 series | Temperature only, if they use the same fan chip | – | Yes |
| 🧪 | NVIDIA graphics cards of any brand with their own fans | Readings, fans, power limit, overclocking | Through OpenRGB | Yes, the card controls its fans at first |
| 🧪 | AMD and Intel graphics cards | Readings; power limit and overclocking if the driver offers it | Through OpenRGB | Yes |

**Mice and keyboards** (🧪, tested on a real device so far: reading and DPI stages on the DeathAdder V3 Pro)

| Brand | Battery | DPI | Polling rate | Covers |
|---|:-:|:-:|:-:|---|
| Razer | Yes | Yes | Yes | About 75 mice and 13 keyboards, such as DeathAdder V3 Pro, Viper V2 Pro and BlackWidow V4 |
| Logitech | Yes | Yes | Yes | Devices with HID++ 2.0, wired or on Lightspeed, Unifying and Bolt receivers |
| Corsair | Yes | Yes | Yes | Devices with the newer Bragi protocol, such as Dark Core RGB Pro, K70 Pro and K100 |
| ASUS | – | Yes | Yes | 20 ROG and TUF mice |
| SteelSeries | – | Set only | Set only | Older Rival, Sensei and Kinzu; newer models are still missing |

**Known limits**

- Fans plugged into any other motherboard cannot be controlled. The fan chip is wired differently on every model, and a wrong value could stop a pump.
- Curves and throttle guard need the processor temperature. Motherboards not listed above do not provide it, so Frostwave hides both there.
- Devices without a switch are only detected, not controlled.
- Graphics card: fans can only be set on NVIDIA, and Frostwave handles one card only. Voltage is missing on NVIDIA because NVIDIA publishes no command for it. On AMD, overclocking needs a card whose driver offers Overdrive 8. If Frostwave is killed, fans and clocks keep their last values until it starts again.
- Mice and keyboards: while Razer Synapse, G HUB, iCUE, Armoury Crate or SteelSeries GG is running, Frostwave waits with that brand's devices. On Logitech mice, an onboard profile can override the values.
- The Azoth display holds one animation at a time, in 16 shades of grey. Longer GIFs are reduced to 36 frames. Transferring a built-in animation is tested; loading your own GIF uses the same path but has not been tried on a real keyboard yet.

## Small on purpose

| Measured on the development PC | |
|---|---|
| Installer and app in one file | **1.6 MB** |
| Opening the window | **0.2 to 0.4 s**, Neo-City about 1 s |
| Memory in the background | **about 3 MB**, before the window is first opened |
| Memory with the window open | **about 60 MB** |
| CPU with one wave on all devices | **about 0.7 %** of total capacity (8 threads) |

## FAQ

<details>
<summary><b>Is it safe for my hardware?</b></summary>
<br>

Frostwave writes only to devices it knows. Untested cooling stays off until you switch it on. When you quit, normal values are restored. Still, **use it at your own risk** and watch the temperatures after the first start.

</details>

<details>
<summary><b>My device is listed but has no switch. Why?</b></summary>
<br>

Frostwave recognises it but has no way to control it. If it is an RGB device, install [OpenRGB](https://openrgb.org), start its SDK server and click **Search again** on the System page.

</details>

<details>
<summary><b>My device is missing completely. What can I do?</b></summary>
<br>

Open the System page. Under **No control yet**, Frostwave lists by itself what it has found but cannot control. Fans plugged into the motherboard do not report their model, so you can add them by hand. The report contains the motherboard, memory modules, graphics card and the technical details of USB and Bluetooth devices. Serial numbers, user and PC name, files and games are not in it.

You see the whole report as text and can delete any line. The second button copies it and opens the form on GitHub, where you paste it. You need a GitHub account for that, and the report is then public. Frostwave itself sends nothing.

A report is a first step, not a promise: some devices can only be controlled with their own driver, or not at all.

</details>

<details>
<summary><b>Why are pages from the pictures missing on my PC?</b></summary>
<br>

Frostwave only shows what it can control on your PC. The pictures come from a PC that has everything. Switch on a device on the System page and the matching page appears. Your settings are kept while a device is missing.

</details>

<details>
<summary><b>How do I pair Lian Li wireless fans?</b></summary>
<br>

Connect the fans to power and close L-Connect. Open the System page and look for **Lian Li wireless fans**. New fans show up there on their own; click **Pair**. Fans that belong to another controller that is running cannot be taken over. If that controller is out of reach, Frostwave asks first. **Unpair** releases a group again.

</details>

<details>
<summary><b>The lights flicker or change on their own</b></summary>
<br>

Another program is probably controlling them too. Close the vendor's software and turn off Dynamic Lighting for that device under Windows Settings → Personalisation → Dynamic Lighting.

</details>

<details>
<summary><b>The keyboard display stays black after a transfer</b></summary>
<br>

The transfer was probably interrupted. Switch the keyboard off and on again, then transfer once more. If that does not help, choose **Factory animation** on the Keyboard page. Keep the keyboard switched on during a transfer, which takes about 15 seconds.

</details>

<details>
<summary><b>Which keyboard shortcuts are there?</b></summary>
<br>

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>F5</kbd> … <kbd>F8</kbd> | Profile: automatic, quiet, performance, manual |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>F9</kbd> | Lights on or off |

</details>

<details>
<summary><b>How do I update or remove it?</b></summary>
<br>

To update, run the new setup; your settings stay. To remove it, go to Windows Settings → Apps → Frostwave. You can keep your settings.

</details>

## Contributing

The most useful thing you can do is try Frostwave on hardware that is marked 🧪 or still missing, and send a report from **No control yet** on the System page. Without the app, use the form [**on GitHub**](https://github.com/t0m5d1n3r/frostwave/issues/new/choose). Reports that something works count just as much as bugs. See [CONTRIBUTING.md](CONTRIBUTING.md) for code changes.

<details>
<summary><b>Build from source</b></summary>
<br>

```sh
git clone https://github.com/t0m5d1n3r/frostwave
cd frostwave
cargo build --release
```

The project uses the `x86_64-pc-windows-gnu` target, which needs `dlltool.exe` in your path. The installer is the same program: copy `Frostwave.exe` and name the copy `Frostwave-Setup.exe`. `cargo test` runs without real devices.

</details>

## Credits

- [OpenRGB](https://openrgb.org): LED numbers of the ROG Azoth, SDK protocol
- [OpenRazer](https://github.com/openrazer/openrazer): device table and commands for Razer
- [Solaar](https://github.com/pwr-Solaar/Solaar): commands for Logitech (HID++ 2.0)
- [ckb-next](https://github.com/ckb-next/ckb-next): commands for Corsair (Bragi)
- [libratbag](https://github.com/libratbag/libratbag): device tables and commands for ASUS and SteelSeries mice
- [NVML](https://developer.nvidia.com/management-library-nvml): interface for NVIDIA graphics cards
- [ADL](https://github.com/GPUOpen-LibrariesAndSDKs/display-library) and [IGCL](https://github.com/intel/drivers.gpu.control-library): overclocking interfaces of AMD and Intel
- [rog-azoth-oled](https://github.com/awesomehy/rog-azoth-oled), rog-azoth-control and azoth-nn: commands for the ROG Azoth display
- [Linux kernel](https://kernel.org): commands from corsair-cpro, nzxt-smart2, nzxt-kraken3 and nct6775
- [ArduinoHidForWindows](https://github.com/microsoft/ArduinoHidForWindows): HID LampArray report layout
- [lian-li-linux](https://github.com/sgtaziz/lian-li-linux): how pairing the wireless fans works
- [tinyuz](https://github.com/sisong/tinyuz): format of the fan animations; the encoder here is an independent implementation

The wireless fan protocol was worked out by examining the vendor's software. No vendor code or files are included.

Licensed under [GPL-2.0-or-later](LICENSE). Private project, not affiliated with any manufacturer named here. All trademarks belong to their owners.

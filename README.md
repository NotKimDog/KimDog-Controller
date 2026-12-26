<div align="center">

<img src="src-tauri/src/web_server/controller-icon.png" alt="KimDog Controller logo" width="110">

# KimDog Controller

**One app for your whole sim rig.** Wheel base, rim lights, pedals, shifter, handbrake and live game telemetry.

![Platform](https://img.shields.io/badge/platform-Windows%2011-7c3aed?style=for-the-badge)
![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202%20%2B%20Rust-9333ea?style=for-the-badge)
![Interface](https://img.shields.io/badge/interface-Svelte%205-a855f7?style=for-the-badge)
![Status](https://img.shields.io/badge/status-Early%20Access-c084fc?style=for-the-badge)

[**Download**](https://kimdog-logistics.com/controller) · [Supported games](https://kimdog-logistics.com/controller/supported-games) · [Live dashboard](https://kimdog-logistics.com/controller/dashboard) · [My setups](https://kimdog-logistics.com/controller/setups) · [What's changed](CHANGELOG.md)

<img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/screenshots/home.png" alt="The KimDog Controller home page showing live wheel input" width="900">

</div>

---

## What is it?

KimDog Controller is a desktop app for sim racing and truck sim rigs, written in Rust with a Svelte interface. It talks to your hardware directly, reads telemetry from your games and keeps your settings, presets and button maps in one place. It grew out of the original KimDog Controller and takes its cues from MOZA Pit House.

Everything on screen comes from the real device or the real game. If something isn't plugged in or a game isn't sending data, the app says so.

## Highlights

| | |
| :--- | :--- |
| **Wheel base** | Force feedback settings and curves, vibrations, centring, temperatures and presets filtered to your base |
| **Rim and lights** | Button colours and RPM lights with live animated previews, for rims that have them (CS V2, TSW truck wheel and others) |
| **Pedals, shifter, handbrake** | Live input, deadzones, curves and smoothing, with warnings when a sensor stops behaving |
| **Indicator stalks** | Key bindings and lane-change behaviour for ATS and ETS2 |
| **Presets and Follow game** | Favourite, rename and bind presets to games; the right one loads when the game starts |
| **Device manager** | Real device names and pictures, firmware versions and temperatures, updating as you plug things in |
| **Sharing** | Send your base settings, presets, button maps, lights and stalk keys to a mate as one link |
| **Telemetry** | Guided setup per game, plus forwarding to other apps on their own ports |
| **Looks after itself** | Installs or updates the vJoy driver it needs, updates itself and shows what changed |

<div align="center">
<img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/screenshots/wheel-base.png" alt="Wheel base settings page" width="900">
<br><br>
<img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/screenshots/pedals.png" alt="Pedal tuning page" width="445">
<img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/screenshots/handbrake.png" alt="Handbrake page" width="445">
</div>

## Built around real hardware

<div align="center">

| <img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/Moza/r12-base.png" width="150" alt="MOZA R12"> | <img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/Moza/r5-base.png" width="150" alt="MOZA R5"> | <img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/Moza/large/tsw-wheel.png" width="150" alt="MOZA TSW"> | <img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/Moza/large/cs-v2-wheel.png" width="150" alt="MOZA CS V2"> |
| :---: | :---: | :---: | :---: |
| R12 base | R5 base | TSW truck wheel | CS V2 wheel |
| <img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/Moza/crp-pedal.png" width="150" alt="MOZA CRP"> | <img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/Moza/hgp-shifter.png" width="150" alt="MOZA HGP"> | <img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/Moza/hbp-handbrake.png" width="150" alt="MOZA HBP"> | <img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/Moza/multi-function-stalk.png" width="150" alt="MOZA stalks"> |
| CRP pedals | HGP shifter | HBP handbrake | Multi-function stalks |

</div>

> Thrustmaster and Logitech devices are recognised too, but haven't been tested on as much real hardware as the MOZA gear above.

## Games

35 games with live telemetry. The [full list](https://kimdog-logistics.com/controller/supported-games) shows what each one needs.

| | Games |
| :--- | :--- |
| **Trucking and farming** | American Truck Simulator, Euro Truck Simulator 2, Farming Simulator 19, 22 and 25 |
| **Circuit racing** | Assetto Corsa, Competizione and EVO, iRacing, Le Mans Ultimate, Automobilista 1 and 2, RaceRoom, rFactor 1 and 2, Live for Speed |
| **Formula 1** | F1 2018 through F1 25 |
| **Rally** | Assetto Corsa Rally, DiRT 4, DiRT Rally, DiRT Rally 2.0, EA SPORTS WRC |
| **Open road and drifting** | BeamNG.drive, CarX Drift Racing Online, Forza Horizon 4, 5 and 6, Forza Motorsport |

<div align="center">
<img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/games/steam-227300.jpg" width="220" alt="Euro Truck Simulator 2">
<img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/games/steam-244210.jpg" width="220" alt="Assetto Corsa">
<img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/games/steam-690790.jpg" width="220" alt="DiRT Rally 2.0">
<img src="https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/games/steam-1551360.jpg" width="220" alt="Forza Horizon 5">
</div>

## Getting started

1. Download the Windows installer from [kimdog-logistics.com/controller](https://kimdog-logistics.com/controller) and run it.
2. Accept the hardware warning and complete **Rig Mode** setup. Nothing is written to your wheel base until you do.
3. If the vJoy driver is missing or out of date, the app sorts it out. Windows will ask you to approve it.
4. Start your game. Use **Telemetry Guide** if it needs setting up.

Your settings live in `Documents/KimDog Controller/`:

| Path | What's in it |
| :--- | :--- |
| `GameConfigInfo.xml` | Games, executables, install paths and priority |
| `input-mapping.ini` | Button bindings |
| `Presets/settings.ini` | Follow game and default presets |
| `Presets/Wheel Base/` | Wheel base presets |
| `Presets/Steering Wheel/` | Rim light presets |
| `Presets/Lighting/` | Ambient RGB presets |

**Safe mode:** close the app and start it with `--safe-mode` to open it with device scanning, hardware output and telemetry switched off.

---

## For developers

**Windows:** Rust, Node.js, Visual C++ Build Tools and WebView2.
**Linux:** the standard Tauri dependencies plus an AppIndicator library (`libayatana-appindicator` on CachyOS).

```sh
npm install
npm run tauri dev      # run it with hot reload
npm run tauri build    # release build, into builds/win64/ or builds/linux/
npm run publish        # send the release to the CDN and save it to GitHub
```

```
src/              Svelte 5 interface (pages in src/lib/pages)
src-tauri/src/    Rust backend: devices, telemetry, presets, lighting
android_app/      Android companion for viewing telemetry on a phone
scripts/          Build, changelog and publishing
```

### Releases

Write what changed under **Unreleased** in [CHANGELOG.md](CHANGELOG.md). A signed build (one where `%USERPROFILE%\.tauri\kimdog.key` exists) picks the version number, moves those notes under it and shows them in the app after the update. `npm run publish` then uploads it.

Keep `kimdog.key` backed up and private. Without it installed copies can't be updated, and anyone who has it can sign updates.

### Linux notes

Button mapping, shifter, pedals and handbrake feed a virtual device called **KimDog Virtual Controller**. It needs read access to your controller's event device and write access to `/dev/uinput`. Enable it before opening a game that only lists devices at launch.

---

<div align="center">

Made by [NotKimDog](https://github.com/NotKimDog) · [KimDog Studios](https://kimdog-logistics.com) · built with help from [Claude](https://claude.com/claude-code)

<sub>MOZA, Thrustmaster, Logitech and all game names belong to their owners, as do the device pictures and cover art. KimDog Controller is not affiliated with or endorsed by any of them.</sub>

</div>

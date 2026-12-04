# KimDog Controller

Rust/Tauri desktop port of the **KimDog Controller Master** application. Built with the original KimDog Controller branding across the window chrome, sidebar, startup screen, and desktop icons, it manages MOZA serial hardware, wheel/ambient RGB lighting, simulator telemetry, and button-to-keyboard bindings.

---

## First launch

Accept the hardware warning, then complete Rig Mode setup. KimDog holds wheelbase writes, RGB output, input emulation, and background hardware sessions until setup is complete. Setup can scan connected devices after acceptance. Open **Settings → Advanced → Run setup again** to revisit it. The update channel choice is saved locally.

## Core Features

### Overview & Hardware Detection
* **Live System Dashboard:** Displays detected MOZA serial hardware, the currently active lighting profile, and live simulator status.
* **Persistent State:** Lighting profile selections are automatically saved and restored between launches.

### Game Integrations & Telemetry
* **Supported Simulators:** Live telemetry support for **SCS (Revision 12)** (ATS/ETS2), **Assetto Corsa**, **RaceRoom (API 3.5)**, and **Farming Simulator** (MOZA feed), with built-in installers for the Master SCS and Farming Simulator packages.
* **Automatic Config Setup (`GameConfigInfo.xml`):** On startup, creates `Documents/KimDog Controller/GameConfigInfo.xml` if missing—copying from the neighboring `MOZA Pit House` directory when available, or falling back to the bundled Pit House catalog.
* **Smart Executable Detection:** Automatically populates blank truck simulator executable fields with `amtrucks.exe` and `eurotrucks2.exe`, and adds a dedicated **Assetto Corsa (CM)** entry for `Content Manager.exe`. Any manual edits made via the **Game Integrations** page are preserved across launches.

### Profiles, Presets & Follow Game
* **Auto-Switching (`Follow Game`):** Bind multiple games to a lighting preset with **Set as game default preset**, then enable **Follow game** on the **Profiles** page. KimDog polls executables from `GameConfigInfo.xml` every 2 seconds—if multiple assigned games are open, rank order in `GameConfigInfo.xml` determines priority, reverting to your manual preset when no assigned games are running.
* **Built-In & `.mzpreset` Library:** Generates categorized `.ini` files at startup for all **421 bundled official presets**, plus any `.mzpreset` archives dropped into the Pit House or KimDog Presets folders (hot-reloaded while the app is running).
* **Hardware-Aware Filtering & Preservation:** Automatically filters presets to connected hardware models, skips game assignments for undetected devices, preserves stable MOZA preset IDs and hardware parameters for future device support, and remembers presets deleted through the UI.

### Lighting Studio, Wheel LEDs & Ambient RGB
* **Standby & Startup Animations:** Shared editor for standby states and startup animations that play automatically on device connection.
* **Telemetry-Driven Wheel LEDs:** Sends batched MOZA telemetry frames during gameplay (outputting black when no feed is active or engine RPM is below the configured minimum) and automatically reverts to standby when the game exits. Includes a configurable redline flash (defaults to **90%** of live max RPM, with a configurable fallback maximum).
* **Bluetooth Ambient RGB:** Discovers compatible **Lotus Lantern**, **BLEDOM**, and **LEDBLE** controllers, verifies their GATT services, and supports manual MAC/address entry.

### Button Mapping & Indicator Stalks (Windows)
* **Input Remapping:** Supports buffered DirectInput buttons, live button numbers, search, **Hold / Pulse / Toggle** keyboard output modes, focus gating (restricting keyboard output to configured simulators), and SCS selector synchronization.
* **Indicator Stalks:** Dedicated sidebar page for ATS and ETS2 featuring button-to-key assignments, configurable lane-change duration, and a configurable quick-return threshold.

### Migration, Backup & Sync
* **Automatic Master Import:** On first run, imports existing settings from KimDog Controller Master into `input-mapping.ini`, `Presets/Steering Wheel/wheel-rgb.ini`, and `Presets/Lighting/ambient-rgb.ini` (preserving raw JSON for settings awaiting Rust equivalents), along with named wheel presets from the `LED Profiles` folder.
* **Local Backup & Restore:** The **Settings → Backups** page exports ZIP backups, imports older JSON backups, and restores settings on restart.

---

## Preset & Configuration Storage

All user configurations and preset libraries are stored under `Documents/KimDog Controller/`:

| Path | Purpose |
| :--- | :--- |
| `GameConfigInfo.xml` | Game titles, executables, install paths, and priority rank order |
| `input-mapping.ini` | DirectInput button bindings and Master migration data |
| `Presets/settings.ini` | `Follow game` toggle state, manual preset selection, and game defaults |
| `Presets/Wheel Base/` | Wheelbase hardware presets (`preset-<UUID>.ini`) |
| `Presets/Steering Wheel/` | Steering wheel LED presets (`preset-<UUID>.ini` & `wheel-rgb.ini`) |
| `Presets/Lighting/` | Ambient RGB presets (`preset-<UUID>.ini` & `ambient-rgb.ini`) |

> **Note:** Legacy `.ini` files placed directly in the root `Presets/` folder and manual selections saved by earlier Rust builds are also recognized.

---

## Run Locally

### Prerequisites
* **Windows:** Rust toolchain, Node.js, Visual C++ Build Tools, and Microsoft Edge WebView2.
* **Linux:** Standard Tauri build dependencies plus an AppIndicator library for packaging. On CachyOS, the package is `libayatana-appindicator`.

### Development Setup
From the project root directory:

```sh
npm install
npm run tauri dev
```

### Desktop builds

Run `npm run tauri build` from the project root. Windows x64 builds go in `builds/win64/` and Linux x64 builds go in `builds/linux/`. Look under `release/bundle/` inside that folder for the packages and installers. Other architectures get their own folders. With an explicit `--target`, Cargo also inserts the Rust target triple before `release/`.

Set `CARGO_TARGET_DIR` to use another base directory for these platform folders. On Linux, use an executable filesystem for the checkout and build output so Vite and Cargo can load and run their native tools.

### Safe Mode

Close any running KimDog Controller instance, then start the executable with `--safe-mode`. The app opens directly into its UI with device scanning, hardware output, and telemetry disabled. Launch it normally to use your rig again.

### Signed desktop updates

In **Settings → Updates**, select a release channel. With a signing key configured in the build, a newer release can be downloaded and verified while KimDog stays open. **Quit and install** asks for confirmation and checks the configured game executables before closing.

To package a signed release, pass a Tauri config override to the normal build command. Set `bundle.createUpdaterArtifacts` to `true` and `plugins.updater.pubkey` to the project's updater public key. Provide the matching private key through `TAURI_SIGNING_PRIVATE_KEY` in the release environment. The release page for each version must include the platform installers or AppImage files, their signatures, and a `latest.json` manifest for that same version. See the [Tauri updater guide](https://v2.tauri.app/plugin/updater/) for the manifest format and signing commands.

### Assetto Corsa telemetry

On Windows, Assetto Corsa, Assetto Corsa Competizione, Assetto Corsa EVO and Assetto Corsa Rally use game-provided shared memory. Begin a live session or rally stage to see RPM, speed and gear. Close other Assetto Corsa games that share the same mapping names before testing a feed.

### F1 telemetry

In F1 2018 through F1 25, open Settings → Telemetry Settings. Enable UDP Telemetry, leave broadcast off, set the address to `127.0.0.1` and port to `20777`, and select the matching UDP format year. KimDog shows setup instructions if the game is running and the feed is missing. Start a driving session, then check RPM, speed and gear on the Games page. The feed also drives telemetry lighting when enabled.

### iRacing telemetry

On Windows, start a driving session to use the built-in iRacing SDK shared memory. No plug-in or telemetry recording hotkey is required for the live feed.

### Linux button mapping

Open **Button mapping**, press a physical button, and choose **Add mapping** followed by **Use last input**. Choose a keyboard key, a virtual controller button, or both. Enable the corresponding outputs and save. Linux virtual buttons 1 to 56 are available on **KimDog Virtual Controller** regardless of app focus. Keyboard mappings can be limited to a configured foreground game where focus detection is available. If focus cannot be verified, the app keeps keyboard output off while the foreground restriction is enabled.

The **Shifter**, **Pedals**, and **Handbrake** pages use the same Linux virtual controller. Assign the H-pattern gears to buttons, pedals to X/Y/Z, and the handbrake to an auxiliary axis or a button. After importing Windows settings, use the live captures to confirm the shifter buttons and select Linux pedal and handbrake axes.

Linux needs read access to the controller's joystick event device and write access to `/dev/uinput`. If the game lists devices only at launch, enable the virtual controller before opening it.

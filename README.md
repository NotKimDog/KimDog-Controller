# KimDog Controller

Rust/Tauri desktop port of the **KimDog Controller Master** application. Built with the original KimDog Controller branding across the window chrome, sidebar, startup screen, and desktop icons, it manages MOZA serial hardware, wheel/ambient RGB lighting, simulator telemetry, and button-to-keyboard bindings.

---

## First launch

Accept the hardware warning, then complete Rig Mode setup. KimDog holds wheelbase writes, RGB output, input emulation, and background hardware sessions until setup is complete. Setup can scan connected devices after acceptance. Open **Settings & Sync → Run setup again** to revisit it. The update channel choice is saved locally.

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
* **Local Backup & Restore:** The **Settings & Sync** page exports local backups and restores them on restart.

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
* **Linux:** Standard Tauri build dependencies (bundle icon sizes are configured; packaging and hardware support are pending verification).

### Development Setup
From the project root directory:

```sh
npm install
npm run tauri dev
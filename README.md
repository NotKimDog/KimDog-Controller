# KimDog Controller

Rust/Tauri desktop port of the KimDog Controller Master app. The window, sidebar, startup screen, and desktop icons use the original KimDog Controller branding. The Overview shows detected serial hardware, the selected lighting profile, and simulator status. Lighting profile selections are saved between launches.

## Run locally

From the project directory:

```sh
npm install
npm run tauri dev
```

The Windows build requires Rust, Node.js, Visual C++ Build Tools, and WebView2. The Linux bundle icon sizes are configured. Linux packaging and hardware behavior still need verification on Linux.

## Game configuration

On startup, the app creates `KimDog Controller/GameConfigInfo.xml` in the operating system's Documents folder if the file is missing. It copies the Pit House file from the neighboring `MOZA Pit House` folder when available and uses the bundled Pit House catalog otherwise. The Game integrations page reads the KimDog copy and shows its titles, executables, and install paths. New configurations fill blank truck simulator executable entries with `amtrucks.exe` and `eurotrucks2.exe`, and add a separate Assetto Corsa(CM) entry for `Content Manager.exe`. Edits to that copy are preserved across launches.

## Presets and Follow game

The Profiles page can save, edit, and delete lighting presets and bind several games to each preset. Enable **Set as game default preset** when saving to assign it to those games, then enable **Follow game** in Profiles. KimDog checks the executable names from GameConfigInfo.xml every two seconds. If several assigned games are running, the game listed first in GameConfigInfo.xml rank order takes precedence. When no assigned game is running, KimDog uses the manual preset.

Custom presets are individual `preset-<UUID>.ini` files under `Documents/KimDog Controller/Presets`. Wheelbase presets use `Wheel Base`, wheel LED presets use `Steering Wheel`, and Ambient RGB presets use `Lighting`. The store also reads earlier INIs directly in the Presets folder. The folder's `settings.ini` stores the Follow game checkbox, manual selection, and game defaults. The first launch can read the manual selection saved by the earlier Rust build.

At startup, KimDog generates categorized INIs for the 421 bundled official presets and any additional `.mzpreset` archives in the Pit House or KimDog Presets folders. New archives are picked up while KimDog is open. Profiles lists presets for the connected models automatically. The Wheelbase selector filters to the currently selected base. KimDog skips game assignments for hardware it cannot detect and keeps the complete INI library available on disk. KimDog keeps the original MOZA preset ID stable, leaves existing INIs intact, and remembers presets deleted through the app. Saving from a MOZA base preserves its device parameters and uses supported indicator brightness, colour, and enable state for the KimDog lighting preview. The preset's MOZA hardware parameters are stored for future device support.

## RGB, button mapping and telemetry

Lighting Studio and Ambient RGB share a standby and startup editor. Wheel LEDs use MOZA telemetry batches and send black while a game feed is missing or the engine is below the configured minimum. Ambient RGB discovers compatible Lotus Lantern, BLEDOM and LEDBLE devices, verifies their GATT service, and also supports manually entered addresses. Enabled output plays the saved startup animation when the device connects. When game telemetry is enabled, a supported game takes over from standby and startup. The wheel waits for live frames and goes back to standby when the game closes. Redline flash is configurable and defaults to 90% of the live engine maximum RPM, with a configurable fallback maximum.

On first run, KimDog imports settings it finds from Master into `Documents/KimDog Controller/input-mapping.ini`, `Presets/Steering Wheel/wheel-rgb.ini`, and `Presets/Lighting/ambient-rgb.ini`. The original JSON is retained in the INI for settings that do not yet have Rust equivalents. Named Master wheel presets are imported from the LED Profiles folder when present. Individual new RGB presets use unique INI names.

The Windows Button mapping page supports buffered DirectInput buttons, learn mode, search, keyboard Hold, Pulse, Toggle and SCS selector synchronization. Indicator Stalks has a dedicated sidebar page for ATS and ETS2, with button-to-key assignments, a configurable lane-change duration, and a configurable quick-return threshold. The Settings & Sync page can transfer backups locally and restore them on restart. Focus gating can limit keyboard output to the configured simulators. Game integrations supports live SCS revision 12, Assetto Corsa, RaceRoom API 3.5 and the Farming Simulator MOZA feed. The page also offers installers for the Master SCS and Farming Simulator packages.

## Current scope

Live wheelbase presets and wheel RGB output require a compatible MOZA serial device. Windows DirectInput, shared-memory telemetry, and Bluetooth lighting need separate Linux implementations. Some Master axis/POV, ambient zone and profile-specific automation options are preserved as legacy data and still need runtime support. Settings transfer is local. The Master account/cloud service is pending.

# Changelog

Write what changed under Unreleased, in plain words for the people using the app.
One change per line. Start a line with `New:`, `Improved:` or `Bug Fix:` to label it
(`Fix:` and `Fixed` count as `Bug Fix:`). The build groups them in that order.
`npm run tauri build` moves it under the new version number.

## Unreleased

## 0.1.4 - 2026-12-27
- New: The H-pattern shifter can blip the throttle on a downshift through vJoy. Off unless you turn it on.
- New: The wheel base's Bluetooth is switched on the first time KimDog sees it. Turn it off and it stays off.
- New: Device manager shows the name your wheel base uses on Bluetooth.
- New: Redesigned Shifter screen: blip strength and length with Short, Full and Long, calibration, and a live gear gate.
- New: Play a startup tune to hear it, and two extra paddle modes on rims that report them.
- New: More MOZA settings, shown when your device has them: force feedback smoothing, startup tune, wheel button combinations, sequential shifter lights and paddle mode, Universal Hub ports, and dash lights, colours and rev points.
- New: Wheels with clutch paddles can have them calibrated, on the Wheel page.
- New: About tab in Settings, with the version, updates and links to the website, help and GitHub.
- Improved: Cards under Your rig on Home light up with your accent colour when you point at them.

## 0.1.3 - 2026-12-26
- MOZA, Thrustmaster and VRS device pictures are much sharper, at the same size on screen. Photos you add yourself are kept sharper too.
- New accent colour: KimDog Studios Purple.
- Make your own themes, with your own colours and corners. Each theme says who made it.
- A new Appearance page in Settings: dark, light, true black or match Windows, your own accent colour and normal, bold or extra bold text, saved with your account.
- Device pages open straight away with what they last read, instead of looking for the device every time.
- Every dot on a pedal or handbrake curve can be dragged, and the two ends set where the range starts and ends.
- Load cell brakes start at a 50/50 sensor mix, and pedal and handbrake curves show their starting point.
- The amber warning strip above the bottom bar is gone.
- Button mapping is simpler: bind like in a game, press the button on your rig, then the key, and it is saved. Options and copying a whole controller are folded away.
- Bug Fix: The Handbrake and Shifter pages no longer lose their two-column layout after a calibration.
- Pedals are shown as they sit, clutch, brake, then throttle, on Home and the Pedals page.
- An unplugged device shows a brief spinner, then its picture greyed out until it is back. A device with no picture now says so instead of showing a drawing.
- Gear from many more makers is named and shown with its live inputs, including Fanatec, Simagic, Simucube, Asetek, Heusinkveld, VRS, PXN and Cammus.

## 0.1.2 - 2026-12-26
- Cloud sync: your settings, presets and lighting are saved to your KimDog account and follow you to another PC.
- Truck lamps and warnings on the wheel in ATS and ETS2, with a set of effects for each game or truck.
- A new Telemetry effects page: it shows only what your game sends, and each effect has its own window with a live preview.
- Choose where each effect shows, wheel LEDs, buttons or both, and whether the RPM bar stays on. Rev lights are set under RPM & redline.
- Telemetry mode for button lights: your colours while you drive, off or dimmed with a truck's ignition and engine.
- Button animations in two colours of your choice, plus new Alternating fade and Steady.
- The startup animation plays on the rim lights and buttons together, saved for each rim, then shows green, amber or red.
- Nine more redline flashes, and animation menus play on the wheel itself at full brightness.
- A new title bar with notifications, a new sidebar with your account at the top, and a more useful bottom bar.
- Status lights pulse, and a Status tab in Settings shows whether KimDog's services are online.
- Wheel lighting now lives on the Steering Wheel page, and room lights are under Ambient RGB.
- Bug Fix: Starting the lights again brings the rim buttons back.

## 0.1.1 - 2026-12-26
- Share your setup with a link: base settings, any presets, button maps, rim lights and stalk keys.
- Button maps made on one MOZA base now load onto another.
- Save setups to your KimDog account and manage them on the website.
- Minimise to the system tray, on by default.
- New Settings page, and your app settings are kept with your account.
- The website's dashboard can show live telemetry from this PC.
- Updates now come from KimDog's own server.
- The app installs or updates the vJoy driver it needs by itself.


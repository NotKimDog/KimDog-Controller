# Changelog

Write what changed under Unreleased, in plain words for the people using the app.
One change per line. Start a line with `New:`, `Improved:` or `Bug Fix:` to label it
(`Fix:` and `Fixed` count as `Bug Fix:`). The build groups them in that order.
`npm run tauri build` moves it under the new version number.

## Unreleased

## 0.2.10 - 2026-12-29
- New: If a wheel will not say which it is, you can choose it once on the Wheel page.
- Improved: A wheel is no longer asked its name over and over, which some older rims may not like.
- Improved: A wheel that only answers now and then stays connected.

## 0.2.9 - 2026-12-29
- Improved: All Devices and the bar along the bottom show only what is plugged in, always in the order base, wheel, pedals, shifter, handbrake.
- Bug Fix: A wheel that will not give its name, but answers for its lights, now shows as connected and takes settings.

## 0.2.8 - 2026-12-29
- New: A plain USB joystick, such as a home-made shifter knob or button box, shows on All Devices.

## 0.2.7 - 2026-12-29
- Bug Fix: Button maps shared while your wheelbase was unplugged now load onto another MOZA base.

## 0.2.6 - 2026-12-28
- Bug Fix: A wheel that is slow to take a setting is asked again, and if it still refuses, the message says what it kept.
- Bug Fix: After a crash, or with wheel lights turned off, the wheel gets its own standby effect back instead of staying on a constant colour.

## 0.2.5 - 2026-12-28
- New: If the app crashed or froze, it shows what caused it the next time it opens, with a button to copy the report.
- Bug Fix: Gear that was renamed no longer leaves a disconnected card behind under its old name, and only the last wheel used is kept.
- Bug Fix: Another maker's base on the bottom bar opens its own details, not the MOZA base settings.
- Bug Fix: A wheel that stops giving its name, but still answers for its lights, is no longer shown as disconnected.

## 0.2.4 - 2026-12-28
- New: If the app stops responding, it says next time what it was doing.
- New: KimDog Controller tells KimDog Studios while it is open: its version, the game being played, your account if you are signed in, the racing gear connected (never serial numbers) and whether the wheel lights are working.
- Improved: Installing vJoy says each thing it is doing and how long it has been, and gives an error instead of waiting for ever.
- Improved: Your account sits in line with the rest of the sidebar, and no longer runs past its edge.
- Bug Fix: With more than one screen, opening the app now brings its window to the screen the mouse is on, and fits it to that screen.
- Bug Fix: A Thrustmaster T248 that calls itself Advanced Mode Racer now has its own name and picture.
- Bug Fix: A second base from another maker no longer shows the MOZA base's temperatures, steering angle or settings button.
- Bug Fix: Installing vJoy could get stuck, or freeze, until KimDog Controller was closed.
- Bug Fix: A wheel that goes quiet is now asked a second way before the app shows it as disconnected.
- Bug Fix: A MOZA CS V2 wheel is now named and pictured as one, and no longer offers button light or clutch paddle settings it does not have.

## 0.2.3 - 2026-12-28
- Bug Fix: The app and every changelog entry now use the proper names, KimDog Controller and KimDog Studios.

## 0.2.2 - 2026-12-28
- New: Status says what being down means for you, checks the API's database, and marks Settings when something is down.
- New: Settings > Status also shows your lighting server, if you have one set up.
- New: A new PC signed in to your account can restore your settings and presets instead of running setup again.
- New: With two wheel bases connected, one can be used just for its pedals.
- New: A guided pedal setup for other makes, including pedals plugged into the wheel base.
- New: Calibrate Thrustmaster, Logitech and other pedals on the Pedals vJoy output tab.
- New: Pedals and the handbrake have their own Deadzone slider, separate from Range Start.
- New: KimDog Controller installs and sets up vJoy by itself, with every axis and 128 buttons. You only say Yes when Windows asks.
- New: Click a drive in Drive History to see graphs of its speed, engine speed, pedals, motor temperature and every lap. Truck drives record your truck, load, route and pay.
- Improved: Service status is laid out in tiles, so it all fits on one screen.
- Improved: Service status has its own Settings tab, covers drive history, game add-ons and Steam too, and no longer shows web addresses.
- Improved: Logitech and Thrustmaster wheel settings are saved to your account too.
- Improved: The first run now asks whether you want to sign in, and lets you choose your theme, colour and units.
- Improved: With another make of pedals, shifter, handbrake or wheel, its page shows only what that device can use.
- Improved: Forza Horizon Compatibility, named as MOZA names it, is in Base Settings and in the pedals' Settings tab.
- Improved: "Saved" messages clear themselves after three seconds.
- Improved: VJoy output now uses exactly the curve and range set on your MOZA pedals, with no second curve on top.
- Improved: Pedals have their own Settings tab, and the brake's sensor mix is easier to read.
- Improved: Pedals, handbrake, shifter, stalks, button maps, lighting and telemetry ports now save as you change them, with no Save button to forget.
- Improved: Pedals no longer have a rate limit, and hardware pedal curves can no longer be drawn with a peak or dip in them.
- Improved: A drive's graphs, lap times and truck job are now saved to your account, so your other PCs and the website show them too.
- Improved: Settings is one tidy column of plain rows with a shorter menu. Tablet dashboards are under Devices, and troubleshooting is under About.
- Improved: Drive History now shows this week against last, the last 14 days, what you drive most and your drives day by day.
- Improved: Home puts the game you played last up front, with one line about your last drive and, in ATS and ETS2, your company and truck.
- Improved: The games row on Home has no scroll bar, and the mouse wheel moves it left and right.
- Bug Fix: Other makes of wheel base no longer show MOZA's presets and sliders, only what KimDog Controller can set on them.
- Bug Fix: Slider numbers now change while you drag, and the setting saves when you let go.
- Bug Fix: One missed pedal reading no longer drops the throttle for a moment, and unused vJoy axes rest at zero instead of halfway.
- Bug Fix: VJoy output now recovers by itself if the device is dropped or vJoy is repaired while KimDog Controller is open, and says why when it cannot be used.

## 0.2.1 - 2026-12-27
- New: Buttons can follow your ATS and ETS2 keys. Change a key in the game and the button changes with it. KimDog Controller finds your game folders by itself and asks which profile you play.
- New: Each game can have its own button map. A game uses its own buttons, and the every-game ones on any it does not use.
- New: Set Up a Game asks for each control in turn, so you only press the button you want.
- New: Phone and Tablet Control under Settings, off until you switch it on. Pair by scanning a QR code or with a code that stays hidden until you ask for it.
- New: Phones and tablets have their own Devices section under Settings, listing each one and when it was last used.
- New: Design your own tablet dashboards under Settings, Dashboards, and share them with a friend.
- New: Choose your units in Settings: miles or kilometres, °C or °F, kilograms, pounds or tonnes, PSI or bar, engine power, torque, fuel and a 12 or 24-hour clock.
- New: Settings, Audio, with separate switches and volumes for notification, alert and connection sounds.
- New: Pick from five sounds for device connections, notifications and alerts, each with a preview.
- New: Run as Administrator, for games that run as administrator. Off unless you turn it on.
- New: The games library shows whether each game came from Steam, Epic Games or Xbox, and finds Epic and Xbox installs.
- New: In ATS and ETS2, Discord shows the company your chosen profile drives for. Privacy mode hides it along with the rest.
- New: Drive History under Games keeps what you played, for how long, how far, your best laps and how hot the base got. It is saved to your KimDog Studios account when signed in.
- New: A green light beside each Game Effect that the running game is using.
- New: Gear Shift Jolt strength on the Wheelbase page, on bases that support it.
- New: Wheelbase Soft Restart under Steer Settings, to restart the base without switching its power off.
- New: Game Compatibility Mode for the base and pedals, and screen auto-rotate on wheels with a screen.
- New: Choose the font under Appearance: Geist, Geist Mono or your Windows default.
- Improved: Controls now show a card for each button you use, named by what it does, with key names in plain words.
- Improved: A new sidebar with names beside the icons and grouped pages. It can be narrowed to icons only.
- Improved: A new title bar with the current page and a search box in the middle.
- Improved: Settings has a new layout with its sections down the side.
- Improved: The app uses the Geist font from the KimDog Studios website, built in so it looks the same on every PC.
- Improved: The Wheelbase page saves changes to your preset by itself, marks each changed setting with a dot you can click to undo, describes each column, and dims effects set to 0%.
- Improved: Steering Range now sets the in-game range too, so there is one slider instead of two and a switch.
- Improved: Discord shows the game's cover and a button to get KimDog Controller, without repeating the app's name or listing your hardware.
- Improved: Every Forza game can be pointed at 127.0.0.1 or your PC's own address.
- Improved: Forza boost shows its unit, and engine power and torque no longer read below zero.
- Improved: KimDog Controller keeps updating at full speed while you play, so it stays live on a second screen.
- Improved: Closing a game now clears its telemetry, so the app goes back to showing no game.
- Improved: Car and track names in Drive History are written properly.
- Bug Fix: Forza tyre temperatures were shown in Fahrenheit without saying so; they now follow your temperature setting.
- Bug Fix: Turbo boost in the Assetto Corsa games now shows its unit and follows your psi or bar setting.
- Bug Fix: Game Effect strengths are now read correctly while a game is using them.
- Bug Fix: The live steering angle no longer shows wrong degrees on bases that are not MOZA. Without a known range it shows a percentage.
- Bug Fix: Only this PC can sign the KimDog Studios account in or out; devices on your network can no longer ask it to.
- Bug Fix: The Light theme now covers the whole app, including the title bar, sidebar and temperatures.

## 0.2.0 - 2026-12-27
- New: A phone or tablet on a USB cable shows in Device Manager, including with USB debugging on.
- New: Room lights have their own card in Device Manager, where you can rename, reorder and identify them.
- New: Ambient RGB can drive Bluetooth lights through a KimDog RGB Bridge server, for PCs without Bluetooth.
- New: Home has a banner for your game, and a Play now row of tall game posters.
- New: Your devices sit along the bottom of every page, one click from their settings, showing your steering angle as you turn.
- New: Games added to KimDog Controller's list show up without waiting for an app update.
- New: Optional sounds when a device connects or drops out, in Settings.
- New: Offline mode. Pictures are saved on your PC, so they still show without the internet, and the bottom bar says when you are offline.
- New: Telemetry support on the Games page lists every value KimDog Controller reads from that game, with live readings while you drive.
- New: Choose a wheel base preset for a game from the Games page.
- New: All devices, in the side menu, opens Device manager from any page.
- New: Hover the i beside a setting to see what it does.
- New: The wheel base page follows changes made elsewhere, such as in MOZA’s phone app, and saves them to your preset.
- New: Game force feedback and Torque limit show the torque in N·m for your base.
- New: Click the number beside a slider to type your own value, with its limits shown.
- New: KimDog Controller sets Performance output to Full the first time it sees a base, and leaves your choice alone after that.
- New: Logitech keyboards and mice on a USB receiver, such as the K400 Plus, show in All Devices with their battery level and an estimate of how long is left.
- New: A phone or tablet on Wi-Fi shows in All Devices while it has the dashboard open. The address to open is at the top of the page.
- New: Keyboard and mouse batteries are drawn green, amber or red, and fill from left to right while charging.
- New: Click a phone or tablet in All Devices to see its maker, model, USB details and whether file transfer and USB debugging are on.
- Improved: Quitting KimDog Controller switches the wheel and room lights off, and they come back when it opens.
- Improved: Device Manager splits into pages, with arrows, when your gear no longer fits.
- Improved: Ambient RGB effects run much more smoothly, especially through the bridge server.
- Improved: Indicator, redline and startup previews, and effect menus, play on your lights.
- Improved: Ambient RGB changes reach your lights and are saved as you make them.
- Improved: Games shows your own hardware and exactly what each game supports.
- Improved: Every page uses the whole window.
- Improved: Device pages share one header, named like the card you clicked, without a second picture of the device.
- Improved: Device settings are set out in titled columns that fill the window.
- Improved: Devices opens straight on your wheel base, and the cards along the bottom move between devices.
- Improved: The wheel base page is laid out in columns, with your angle and Center at the start and a status line on top.
- Improved: The side menu is slimmer, with a name under each icon.
- Improved: Games shows your list on the left and the chosen game on the right, with Play, your devices, a setup guide and telemetry.
- Improved: Settings has tabs along the top, with the app’s version and links beside them.
- Improved: Device manager loads a device's settings by itself and tidies the button grid.
- Improved: Redesigned Games page with your current game up front, bigger covers and one-click filters.
- Improved: Redesigned What's new window, with New, Improved and Bug Fix in their own colours.
- Improved: The telemetry guide is now part of each game on the Games page.
- Improved: Games opens on your installed games, in a tidier list.
- Improved: The vJoy output tabs for pedals, shifter and handbrake are laid out in columns, with Save always on screen.
- Improved: A cleaner sidebar with bigger icons.
- Improved: Pedal and handbrake graphs move smoothly.
- Improved: Two rows of devices fit in Device manager without scrolling.
- Improved: Device manager keeps to details about the device. Temperatures show when you open the wheel base, and its settings are on the wheel base page.
- Improved: A device’s details show its picture and every button, in the same panels as the rest of the app.
- Improved: The bar at the top of each device page no longer shows the COM port.
- Improved: Headings, buttons and setting names now use capital letters throughout.
- Improved: The force curve and equaliser are large graphs with points you drag.
- Improved: The base temperatures at the top of its page are coloured by how warm they are.
- Improved: Wheel lighting and Ambient RGB have a new layout, with a live preview, a section menu and clearer controls.
- Improved: The base’s temperature setting is now called Performance output, with Reserved and Full. It sits under Soft stop strength.
- Improved: Settings that change how the wheel feels sit with the other sliders, and Base settings keeps just the light, Bluetooth, standby and startup sound.
- Improved: The wheel base page has more room, with Soft stop and Safety in columns of their own.
- Improved: Bigger wheel and stalk pictures, so the button numbers are easier to read.
- Improved: The startup screen now reads your gear, lights and batteries, so pages show them straight away.
- Bug Fix: Picking a startup animation with “Use This” did nothing.
- Bug Fix: Ten games showed the wrong cover, such as GRID showing Grand Theft Auto, and the Richard Burns Rally logo was hard to see.
- Bug Fix: A Bluetooth light that is off or out of range now says so.
- Bug Fix: The base’s Bluetooth and status light switches were the wrong way round.
- Bug Fix: The pedal travel graph stopped short of the left edge.

## 0.1.4 - 2026-12-27
- New: The H-pattern shifter can blip the throttle on a downshift through vJoy. Off unless you turn it on.
- New: The wheel base's Bluetooth is switched on the first time KimDog Controller sees it. Turn it off and it stays off.
- New: Device manager shows the name your wheel base uses on Bluetooth.
- New: Redesigned Shifter screen: blip strength and length with Short, Full and Long, calibration, and a live gear gate.
- New: Play a startup tune to hear it, and two extra paddle modes on rims that report them.
- New: More MOZA settings, shown when your device has them: force feedback smoothing, startup tune, wheel button combinations, sequential shifter lights and paddle mode, Universal Hub ports, and dash lights, colours and rev points.
- New: Wheels with clutch paddles can have them calibrated, on the Wheel page.
- New: About tab in Settings, with the version, updates and links to the website, help and GitHub.
- Improved: Cards under Your rig on Home light up with your accent colour when you point at them.

## 0.1.3 - 2026-12-26
- New: Accent colour KimDog Studios Purple.
- New: Make your own themes, with your own colours and corners. Each theme says who made it.
- New: Appearance page in Settings: dark, light, true black or match Windows, your own accent colour and normal, bold or extra bold text, saved with your account.
- New: Gear from many more makers is named and shown with its live inputs, including Fanatec, Simagic, Simucube, Asetek, Heusinkveld, VRS, PXN and Cammus.
- Improved: MOZA, Thrustmaster and VRS device pictures are much sharper, at the same size on screen. Photos you add yourself are kept sharper too.
- Improved: Device pages open straight away with what they last read, instead of looking for the device every time.
- Improved: Every dot on a pedal or handbrake curve can be dragged, and the two ends set where the range starts and ends.
- Improved: Load cell brakes start at a 50/50 sensor mix, and pedal and handbrake curves show their starting point.
- Improved: The amber warning strip above the bottom bar is gone.
- Improved: Button mapping is simpler: bind like in a game, press the button on your rig, then the key, and it is saved. Options and copying a whole controller are folded away.
- Improved: Pedals are shown as they sit, clutch, brake, then throttle, on Home and the Pedals page.
- Improved: An unplugged device shows a brief spinner, then its picture greyed out until it is back. A device with no picture now says so instead of showing a drawing.
- Bug Fix: The Handbrake and Shifter pages no longer lose their two-column layout after a calibration.

## 0.1.2 - 2026-12-26
- New: Cloud sync: your settings, presets and lighting are saved to your KimDog Studios account and follow you to another PC.
- New: Truck lamps and warnings on the wheel in ATS and ETS2, with a set of effects for each game or truck.
- New: Telemetry effects page: it shows only what your game sends, and each effect has its own window with a live preview.
- New: Choose where each effect shows, wheel LEDs, buttons or both, and whether the RPM bar stays on. Rev lights are set under RPM & redline.
- New: Telemetry mode for button lights: your colours while you drive, off or dimmed with a truck's ignition and engine.
- New: Button animations in two colours of your choice, plus Alternating fade and Steady.
- New: Nine more redline flashes, and animation menus play on the wheel itself at full brightness.
- New: Title bar with notifications, sidebar with your account at the top, and a more useful bottom bar.
- New: Status lights pulse, and a Status tab in Settings shows whether KimDog Studios services are online.
- Improved: The startup animation plays on the rim lights and buttons together, saved for each rim, then shows green, amber or red.
- Improved: Wheel lighting now lives on the Steering Wheel page, and room lights are under Ambient RGB.
- Bug Fix: Starting the lights again brings the rim buttons back.

## 0.1.1 - 2026-12-26
- New: Share your setup with a link: base settings, any presets, button maps, rim lights and stalk keys.
- New: Save setups to your KimDog Studios account and manage them on the website.
- New: Minimise to the system tray, on by default.
- New: Settings page, and your app settings are kept with your account.
- New: The website's dashboard can show live telemetry from this PC.
- New: The app installs or updates the vJoy driver it needs by itself.
- Improved: Button maps made on one MOZA base now load onto another.
- Improved: Updates now come from the KimDog Studios server.


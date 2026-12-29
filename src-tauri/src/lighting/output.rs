use super::{buttons, dark, effects, watch::Watch};
use crate::{
    state::AppState,
    wheelbase::apply::{self, Session},
};
use std::{
    io,
    sync::{atomic::Ordering, Arc, Weak},
    thread,
    time::{Duration, Instant},
};

pub fn start(app: &Arc<AppState>) {
    let state = Arc::downgrade(app);
    crate::spawn_named("wheel-serial", move || wheel(state));
    #[cfg(windows)]
    {
        let state = Arc::downgrade(app);
        tauri::async_runtime::spawn(ambient(state));
    }
}

type Serial = Session<Box<dyn serialport::SerialPort>>;

fn read_setting(port: &mut Serial, command: u8) -> io::Result<u8> {
    let prefix = [command, 0];
    let answer = port.query(0x40, 0x17, &prefix, &[1], &prefix)?;
    if answer.len() == 1 {
        Ok(answer[0])
    } else {
        Err(io::Error::other("Unsupported wheel lighting readback."))
    }
}

fn write_setting(port: &mut Serial, command: u8, value: u8) -> io::Result<()> {
    port.send(0x3f, 0x17, &[command, 0], &[value])?;
    if read_setting(port, command)? == value {
        Ok(())
    } else {
        Err(io::Error::other("Wheel lighting mode was not verified."))
    }
}

fn frame_commands(pixels: &[[u8; 3]]) -> Vec<Vec<u8>> {
    let pixels = &pixels[..pixels.len().min(10)];
    // An empty mask releases ownership to the firmware idle effect, even if the
    // colour bytes are black. Keep all pixel slots selected.
    let mask = (1u16 << pixels.len()) - 1;
    let mut commands = Vec::with_capacity(3);
    for (half, group) in pixels.chunks(5).enumerate() {
        let mut payload = Vec::with_capacity(22);
        payload.extend([0x19, 0]);
        for (i, pixel) in group.iter().enumerate() {
            payload.push((half * 5 + i) as u8);
            payload.extend_from_slice(pixel);
        }
        commands.push(payload);
    }
    let bits = mask.to_le_bytes();
    commands.push(vec![0x1a, 0, bits[0], bits[1]]);
    commands
}

fn send_frame(port: &mut Serial, pixels: &[[u8; 3]]) -> io::Result<()> {
    for payload in frame_commands(pixels) {
        port.send(0x3f, 0x17, &payload, &[])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_light_glides_to_its_new_colour_and_can_snap() {
        let mut from = Vec::new();
        assert_eq!(glide(&mut from, &[[0, 0, 0]], 1.), [[0, 0, 0]]);
        assert_eq!(glide(&mut from, &[[200, 100, 0]], 0.5), [[100, 50, 0]]);
        assert_eq!(glide(&mut from, &[[200, 100, 0]], 1.), [[200, 100, 0]]);
    }

    #[test]
    fn black_frame_keeps_all_wheel_leds_under_external_control() {
        let commands = frame_commands(&[[0; 3]; 10]);
        assert_eq!(commands.len(), 3);
        assert_eq!(&commands[0][0..6], &[0x19, 0, 0, 0, 0, 0]);
        assert_eq!(&commands[1][0..6], &[0x19, 0, 5, 0, 0, 0]);
        assert_eq!(commands[2], vec![0x1a, 0, 0xff, 0x03]);
    }
}

struct Ownership {
    port: String,
    model: String,
    rim: String,
}

impl Ownership {
    fn restore(&self, app: &AppState) -> Result<(), String> {
        // Looked up now, so a choice made while KimDog held the lights wins.
        let kept = app.wheel_lighting_originals.lock().get(&self.rim).copied();
        let Some((mode, idle)) = kept else {
            return Ok(());
        };
        let mut port = apply::open_device(&self.port, &self.model)?;
        let idle = write_setting(&mut port, 0x1d, idle);
        let mode = write_setting(&mut port, 0x1c, mode);
        idle.and(mode).map_err(|error| error.to_string())?;
        app.wheel_lighting_originals.lock().remove(&self.rim);
        super::wheel_settings::remember(app);
        Ok(())
    }
}

/// The light a startup ends on: how the rig is at this moment.
fn ready_colour(app: &AppState) -> [u8; 3] {
    let health = app.base_health.read();
    let recent = health.at.is_some_and(|at| at.elapsed().as_secs() < 5);
    if recent && health.error.is_some_and(|code| code != 0) {
        effects::READY_FAULT
    } else if (recent && health.temperatures.iter().flatten().any(|&c| c >= 70.))
        || !app.input.read().view.alerts.is_empty()
    {
        effects::READY_ATTENTION
    } else {
        effects::READY_GOOD
    }
}

fn wheel(state: Weak<AppState>) {
    let mut ownership: Option<Ownership> = None;
    let mut last_frame = None;
    let mut last_sent = Instant::now();
    let mut retry = Instant::now();
    let mut session: Option<Serial> = None;
    let mut process_scan = Instant::now() - Duration::from_secs(4);
    let mut processes = sysinfo::System::new();
    let mut pit_house = false;
    let mut telemetry_game: Option<String> = None;
    let mut animator = effects::Animator::default();
    let mut buttons_streaming = false;
    let mut last_buttons: Option<(Vec<[u8; 3]>, Instant)> = None;
    let mut watch = Watch::default();
    // Held while lighting is off, so plugging gear in and out is still heard.
    let mut listener = None;
    // Vibration shares the base's port, so it is played from this loop.
    let mut haptics = crate::input::haptics::Player::default();
    let mut rim: Option<String> = None;
    let mut was_paused = false;
    // The rim whose lights have been looked at since KimDog started.
    let mut woken: Option<String> = None;
    // Reads of the rim's button colours that found none, and when to look again.
    let mut button_misses = 0;
    let mut button_retry = Instant::now();

    while let Some(app) = state.upgrade() {
        let frame_started = Instant::now();
        let stopping = app.rgb_stop.load(Ordering::Relaxed);
        let lights_paused = app.lights_paused.load(Ordering::Acquire);
        let (mut settings, elapsed, mut boot) = {
            let rgb = app.rgb.read();
            (
                rgb.wheel.settings.clone(),
                rgb.wheel.started.elapsed().as_secs_f64(),
                rgb.wheel.boot.map(|time| time.elapsed().as_secs_f64()),
            )
        };
        // Each rim keeps its own startup.
        if let Some(own) = app
            .wheel_rim
            .read()
            .as_ref()
            .and_then(|name| settings.rim_startups.get(name))
        {
            settings.startup.clone_from(&own.startup);
        }
        if boot.is_some_and(|seconds| seconds < effects::startup_duration(&settings)) {
            settings.ready_colour = Some(ready_colour(&app));
        }
        let telemetry = app.telemetry.read().clone();
        let game = if settings.telemetry && telemetry.expects_feed() {
            telemetry.active_game.clone()
        } else {
            None
        };
        let entered_game = game.is_some() && game != telemetry_game;
        if entered_game {
            app.rgb.write().wheel.boot = None;
            boot = None;
        }
        let target = app
            .devices
            .read()
            .iter()
            .find(|device| {
                device.kind == crate::devices::DeviceKind::Wheelbase
                    && device.connected
                    && device.manufacturer.eq_ignore_ascii_case("MOZA")
                    && device.port.is_some()
            })
            .and_then(|device| device.port.clone().map(|port| (port, device.model.clone())));
        if process_scan.elapsed() >= Duration::from_secs(2) {
            pit_house = apply::pit_house_running(&mut processes);
            process_scan = Instant::now();
        }
        if settings.enabled {
            if let Some(port) = listener.as_mut() {
                haptics.silence(port);
            }
            listener = None;
        }
        if !settings.enabled || stopping || target.is_none() || pit_house {
            if let Some(port) = session.as_mut() {
                haptics.silence(port);
            }
            session = None;
            if listener.is_none() {
                app.wheel_serial_open.store(false, Ordering::Release);
            }
            if let Some(owned) = ownership.take() {
                let _guard = app.serial_gate.lock();
                if let Some(port) = listener.as_mut() {
                    haptics.silence(port);
                }
                listener = None;
                if target.as_ref().is_some_and(|(port, _)| port == &owned.port) {
                    if buttons_streaming {
                        if let Ok(mut port) = apply::open_device(&owned.port, &owned.model) {
                            let _ = buttons::release(&mut port);
                        }
                    }
                    if stopping {
                        if let Err(err) =
                            apply::open_device(&owned.port, &owned.model).and_then(|mut port| {
                                send_frame(&mut port, &[[0; 3]; 10])
                                    .and_then(|()| dark::off(&mut port, &app, &owned.rim))
                                    .map_err(|error| error.to_string())
                            })
                        {
                            tracing::warn!("Could not switch the wheel lights off: {err}");
                        }
                    } else if let Err(err) = owned.restore(&app) {
                        tracing::warn!("Could not restore wheel RGB mode: {err}");
                    }
                }
                app.rgb.write().wheel.boot = None;
            }
            last_frame = None;
            last_buttons = None;
            buttons_streaming = false;
            telemetry_game = None;
            *app.wheel_buttons.write() = None;
            if target.is_none() {
                watch = Watch::default();
                rim = None;
                *app.wheel_rim.write() = None;
                app.wheel_nameless.store(false, Ordering::Release);
                app.base_accessories.write().clear();
            }
            app.rgb.write().wheel.status = if pit_house {
                "Close Pit House to let KimDog Controller control wheel RGB"
            } else if !settings.enabled {
                "Wheel RGB output is off"
            } else {
                "Waiting for a MOZA wheelbase and rim"
            }
            .into();
            if stopping {
                app.rgb_restored.store(true, Ordering::Release);
                return;
            }
            let listen = target.as_ref().filter(|_| {
                !pit_house
                    && app.onboarding.read().require_complete().is_ok()
                    && app.wheelbase_status.read().state != "applying"
                    && !app.serial_yield.load(Ordering::Acquire)
            });
            match listen {
                Some((port_name, model)) => {
                    if let Some(_guard) = app.serial_gate.try_lock() {
                        if listener.is_none() && !app.serial_yield.load(Ordering::Acquire) {
                            listener = apply::open_device(port_name, model).ok();
                        }
                        // Left dark last time and not being lit by us now: give it back.
                        let attached = app.wheel_rim.read().clone();
                        if let (Some(port), Some(name)) = (listener.as_mut(), attached) {
                            if !settings.enabled && woken.as_ref() != Some(&name) {
                                let kept = app.wheel_lighting_originals.lock().get(&name).copied();
                                if let Err(error) =
                                    dark::on(port, &app, &name, kept.map(|(mode, _)| mode))
                                {
                                    tracing::warn!("Could not restore the wheel lights: {error}");
                                }
                                // The standby effect too, or the wheel stays on
                                // the constant one set while lighting it.
                                if let Some((mode, idle)) = kept {
                                    match buttons::write(port, &[29, 0], &[idle])
                                        .and_then(|()| buttons::write(port, &[28, 0], &[mode]))
                                    {
                                        Ok(()) => {
                                            app.wheel_lighting_originals.lock().remove(&name);
                                            super::wheel_settings::remember(&app);
                                        }
                                        Err(error) => tracing::warn!(
                                            "Could not restore the wheel standby effect: {error}"
                                        ),
                                    }
                                }
                                woken = Some(name);
                            }
                        }
                        if listener.as_mut().is_some_and(|port| {
                            watch.tick(port, &app).is_err()
                                || haptics.tick(port, &app, &telemetry).is_err()
                        }) {
                            listener = None;
                        }
                        app.wheel_serial_open
                            .store(listener.is_some(), Ordering::Release);
                    }
                }
                None => {
                    if let Some(port) = listener.as_mut() {
                        haptics.silence(port);
                    }
                    listener = None;
                    app.wheel_serial_open.store(false, Ordering::Release);
                }
            }
        } else if app.wheelbase_status.read().state == "applying"
            || app.serial_yield.load(Ordering::Acquire)
        {
            // Release the handle before the wheelbase preset worker starts its serial transaction.
            if let Some(port) = session.as_mut() {
                haptics.silence(port);
            }
            session = None;
            app.wheel_serial_open.store(false, Ordering::Release);
        } else if Instant::now() >= retry {
            let (port_name, model) = target.unwrap();
            if ownership
                .as_ref()
                .is_some_and(|owned| owned.port != port_name || owned.model != model)
            {
                session = None;
                app.wheel_serial_open.store(false, Ordering::Release);
                ownership = None;
                last_frame = None;
                last_buttons = None;
                buttons_streaming = false;
                *app.wheel_buttons.write() = None;
                watch = Watch::default();
                rim = None;
                *app.wheel_rim.write() = None;
            }
            if let Some(_guard) = app.serial_gate.try_lock() {
                if app.wheelbase_status.read().state == "applying"
                    || app.serial_yield.load(Ordering::Acquire)
                {
                    if let Some(port) = session.as_mut() {
                        haptics.silence(port);
                    }
                    session = None;
                    app.wheel_serial_open.store(false, Ordering::Release);
                    continue;
                }
                // Starting the lights again takes the wheel over from scratch, so
                // nothing is left as stopping them put it.
                if was_paused && !lights_paused {
                    if let Some(port) = session.as_mut().filter(|_| buttons_streaming) {
                        let _ = buttons::release(port);
                    }
                    session = None;
                    app.wheel_serial_open.store(false, Ordering::Release);
                    ownership = None;
                    last_frame = None;
                    last_buttons = None;
                    buttons_streaming = false;
                    button_misses = 0;
                    *app.wheel_buttons.write() = None;
                }
                was_paused = lights_paused;
                let result = (|| -> Result<(), String> {
                    let reopened = session.is_none();
                    if reopened {
                        session = Some(apply::open_device(&port_name, &model)?);
                        app.wheel_serial_open.store(true, Ordering::Release);
                        last_frame = None;
                        last_buttons = None;
                    }
                    let port = session.as_mut().unwrap();
                    watch.tick(port, &app).map_err(|err| err.to_string())?;
                    haptics
                        .tick(port, &app, &telemetry)
                        .map_err(|err| err.to_string())?;
                    let attached = app.wheel_rim.read().clone();
                    if attached != rim {
                        // A different wheel: forget what was learned about the last one.
                        rim = attached;
                        ownership = None;
                        last_frame = None;
                        last_buttons = None;
                        buttons_streaming = false;
                        button_misses = 0;
                        *app.wheel_buttons.write() = None;
                    }
                    let Some(name) = rim.as_ref() else {
                        return Ok(());
                    };
                    if ownership.is_none() {
                        let mode = read_setting(port, 0x1c).map_err(|err| err.to_string())?;
                        let idle = read_setting(port, 0x1d).map_err(|err| err.to_string())?;
                        if mode > 2 || idle > 5 {
                            return Err("Wheel firmware lighting mode is unsupported".into());
                        }
                        {
                            // Telemetry with a constant standby is what KimDog
                            // sets, so it never replaces what was noted before.
                            // Nor does the darkness KimDog left it in when it closed.
                            let left_dark = dark::is_dark(&app, name);
                            let mut originals = app.wheel_lighting_originals.lock();
                            if (!left_dark && (mode, idle) != (1, 1))
                                || !originals.contains_key(name)
                            {
                                originals.insert(name.clone(), (mode, idle));
                            }
                        }
                        super::wheel_settings::remember(&app);
                        let record = Ownership {
                            port: port_name.clone(),
                            model: model.clone(),
                            rim: name.clone(),
                        };
                        if let Err(error) = (|| -> io::Result<()> {
                            if mode != 1 {
                                write_setting(port, 0x1c, 1)?;
                            }
                            if idle != 1 {
                                write_setting(port, 0x1d, 1)?;
                            }
                            Ok(())
                        })() {
                            let _ = write_setting(port, 0x1d, idle);
                            let _ = write_setting(port, 0x1c, mode);
                            return Err(error.to_string());
                        }
                        ownership = Some(record);
                        dark::on(port, &app, name, None).map_err(|error| error.to_string())?;
                        app.rgb.write().wheel.boot = Some(Instant::now());
                        boot = Some(0.);
                    } else if reopened || entered_game {
                        if read_setting(port, 0x1c).map_err(|err| err.to_string())? != 1 {
                            write_setting(port, 0x1c, 1).map_err(|err| err.to_string())?;
                        }
                        if read_setting(port, 0x1d).map_err(|err| err.to_string())? != 1 {
                            write_setting(port, 0x1d, 1).map_err(|err| err.to_string())?;
                        }
                    }

                    if settings.follow_rig_preset {
                        let devices = app.devices.read();
                        let store = app.presets.read();
                        let id = store.preferences.effective_for(
                            crate::presets::Category::SteeringWheel,
                            &store.running_games,
                            &devices,
                        );
                        if let Some(profile) = store
                            .preferences
                            .custom_profiles
                            .iter()
                            .find(|p| Some(p.id.as_str()) == id.as_deref())
                        {
                            if let Some(saved) = &profile.rgb_settings {
                                // Profiles can change appearance. The live telemetry switch and
                                // limiter controls belong to the wheel channel.
                                settings.primary.clone_from(&saved.primary);
                                settings.secondary.clone_from(&saved.secondary);
                                settings.brightness = saved.brightness;
                                settings.effect.clone_from(&saved.effect);
                                settings.speed = saved.speed;
                                settings.intensity = saved.intensity;
                                settings.trail = saved.trail;
                                settings.reverse = saved.reverse;
                                settings.repeat = saved.repeat;
                                settings.wheel_palette.clone_from(&saved.wheel_palette);
                                settings.palette_in_standby = saved.palette_in_standby;
                                settings.palette_in_telemetry = saved.palette_in_telemetry;
                                // A preset without a button animation leaves yours alone.
                                if saved.button_effect != effects::BUTTON_EFFECTS[0] {
                                    settings.button_effect.clone_from(&saved.button_effect);
                                    settings.button_speed = saved.button_speed;
                                }
                            } else {
                                settings.primary.clone_from(&profile.colour);
                                settings.brightness = profile.brightness;
                            }
                        }
                    }
                    let preview = app
                        .wheel_colour_preview
                        .read()
                        .filter(|(_, until)| Instant::now() < *until)
                        .map(|(rgb, _)| rgb);
                    let (trial_rim, trial_buttons) = {
                        let trial = app.light_trial.read();
                        (
                            super::LightTrial::fresh(&trial.rim),
                            super::LightTrial::fresh(&trial.buttons),
                        )
                    };
                    let frame = if lights_paused {
                        vec![[0; 3]; 10]
                    } else if let Some(mut shown) = trial_rim {
                        shown.resize(10, [0; 3]);
                        shown
                    } else {
                        preview.map_or_else(
                            || {
                                effects::render_live(
                                    &mut animator,
                                    &settings,
                                    elapsed,
                                    boot,
                                    Some(&telemetry),
                                )
                            },
                            |colour| vec![colour; 10],
                        )
                    };
                    // Maintain ownership during a steady colour or an all-black frame.
                    if last_frame.as_ref() != Some(&frame)
                        || last_sent.elapsed() >= Duration::from_millis(80)
                    {
                        send_frame(port, &frame).map_err(|err| err.to_string())?;
                        last_frame = Some(frame);
                        last_sent = Instant::now();
                    }

                    // Button LEDs: only ask the wheel about them when something wants them.
                    let test = app
                        .button_test
                        .read()
                        .map(|started| started.elapsed().as_secs_f64())
                        .filter(|seconds| *seconds < 6.0);
                    let starting =
                        boot.filter(|seconds| *seconds < effects::startup_duration(&settings));
                    let wanted = test.is_some()
                        || starting.is_some()
                        || settings.button_effect != effects::BUTTON_EFFECTS[0]
                        || settings.button_redline
                        || effects::truck_power(&settings, Some(&telemetry)).is_some()
                        || effects::buttons_driving(&settings, Some(&telemetry))
                        || super::alerts::button_lamps_off(
                            settings.rules_for(&telemetry),
                            &telemetry,
                        )
                        || settings
                            .rules_for(&telemetry)
                            .iter()
                            .any(|rule| rule.enabled && rule.target != super::alerts::TARGETS[0]);
                    let mut stored = app.wheel_buttons.read().clone();
                    // A wheel that is busy can miss a read, so ask a few times
                    // before taking it to have no button colours.
                    if wanted
                        && !crate::devices::moza::plain_rim(name)
                        && stored.is_none()
                        && button_misses < 3
                        && Instant::now() >= button_retry
                    {
                        let found = buttons::stored(port).unwrap_or_default();
                        if found.is_empty() {
                            button_misses += 1;
                            button_retry = Instant::now() + Duration::from_secs(2);
                        } else {
                            stored = Some(found);
                            app.wheel_buttons.write().clone_from(&stored);
                        }
                    }
                    let live = stored
                        .filter(|_| wanted)
                        .and_then(|stored| match test {
                            Some(seconds) => {
                                let mut trial = settings.clone();
                                trial.telemetry = true;
                                trial.button_effect = "RPM fill".into();
                                let revs = effects::rev_sweep(&trial, seconds);
                                effects::render_buttons(&trial, &stored, elapsed, Some(&revs))
                            }
                            None => starting
                                .and_then(|seconds| {
                                    effects::render_button_startup(&settings, stored.len(), seconds)
                                })
                                .or_else(|| {
                                    effects::render_buttons(
                                        &settings,
                                        &stored,
                                        elapsed,
                                        Some(&telemetry),
                                    )
                                }),
                        })
                        .map(|frame| {
                            if lights_paused {
                                vec![[0; 3]; frame.len()]
                            } else {
                                frame
                            }
                        });
                    // A menu's frame goes over whatever the buttons were doing.
                    let live = trial_buttons.filter(|_| !lights_paused).or(live);
                    if let Some(frame) = live {
                        let due = last_buttons.as_ref().is_none_or(|(last, sent)| {
                            (*last != frame && sent.elapsed() >= Duration::from_millis(33))
                                || sent.elapsed() >= Duration::from_millis(80)
                        });
                        if due {
                            buttons::stream(port, &frame).map_err(|err| err.to_string())?;
                            buttons_streaming = true;
                            last_buttons = Some((frame, Instant::now()));
                        }
                    } else if buttons_streaming {
                        buttons::release(port).map_err(|err| err.to_string())?;
                        buttons_streaming = false;
                        last_buttons = None;
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    if let Some(port) = session.as_mut() {
                        haptics.silence(port);
                    }
                    session = None;
                    app.wheel_serial_open.store(false, Ordering::Release);
                    last_frame = None;
                    retry = Instant::now() + Duration::from_secs(4);
                    app.rgb.write().wheel.status = format!("Wheel RGB unavailable: {error}");
                } else {
                    telemetry_game = game.clone();
                    let buttons = if buttons_streaming {
                        " · button animation"
                    } else {
                        ""
                    };
                    app.rgb.write().wheel.status = if rim.is_none() {
                        "Waiting for a wheel on the base".into()
                    } else if lights_paused {
                        "Wheel RGB · paused".into()
                    } else if app
                        .wheel_colour_preview
                        .read()
                        .is_some_and(|(_, until)| Instant::now() < until)
                    {
                        "Wheel RGB · live colour preview".into()
                    } else {
                        match effects::mode(&settings, boot, Some(&telemetry)) {
                            effects::Mode::Startup => "Wheel RGB · startup animation".into(),
                            effects::Mode::Standby => "Wheel RGB · standby".into(),
                            effects::Mode::WaitingForTelemetry => format!(
                                "Wheel RGB · waiting for live telemetry from {}",
                                game.as_deref().unwrap_or("the game")
                            ),
                            effects::Mode::Telemetry => match telemetry.rpm {
                                Some(rpm) if settings.redline_flash => format!(
                                    "Wheel RGB · telemetry · {rpm} RPM · redline flash at {} RPM",
                                    effects::redline_rpm(&settings, &telemetry)
                                ),
                                Some(rpm) => format!("Wheel RGB · telemetry · {rpm} RPM"),
                                None => "Wheel RGB · telemetry · waiting for engine RPM".into(),
                            },
                        }
                    };
                    app.rgb.write().wheel.status.push_str(buttons);
                }
            }
        }
        drop(app);
        thread::sleep(Duration::from_micros(16_667).saturating_sub(frame_started.elapsed()));
    }
}

/// How quickly a light catches up with its effect.
const GLIDE_SECONDS: f64 = 0.09;

/// Moves each light `blend` of the way to the frame, 1 being all the way.
fn glide(from: &mut Vec<[f64; 3]>, frame: &[[u8; 3]], blend: f64) -> Vec<[u8; 3]> {
    if from.len() != frame.len() {
        *from = frame.iter().map(|pixel| pixel.map(f64::from)).collect();
    }
    from.iter_mut()
        .zip(frame)
        .map(|(now, to)| {
            for (value, target) in now.iter_mut().zip(to) {
                *value += (f64::from(*target) - *value) * blend;
            }
            now.map(|value| value.round() as u8)
        })
        .collect()
}

#[cfg(windows)]
async fn ambient(state: Weak<AppState>) {
    use super::{
        bluetooth::{Discovery, Lamp},
        bridge,
    };
    use std::collections::{BTreeMap, BTreeSet};
    let mut lamps: BTreeMap<u64, Arc<Lamp>> = BTreeMap::new();
    let mut automatic = BTreeSet::new();
    let mut retry = BTreeMap::new();
    let mut failures = BTreeMap::new();
    let mut last = BTreeMap::new();
    let mut discovery = None;
    let mut discovery_error = None;
    let mut last_scan = Instant::now() - Duration::from_secs(15);
    let mut connected_scan: Option<tokio::task::JoinHandle<Vec<u64>>> = None;
    let mut windows_connected = Vec::new();
    let mut dial = tokio::task::JoinSet::new();
    let mut dialing = BTreeSet::new();
    let mut writes = tokio::task::JoinSet::new();
    let mut writing = BTreeSet::new();
    // Lights reached through the bridge server, sent to alongside our own.
    let client = bridge::client();
    let mut remote_writes = tokio::task::JoinSet::new();
    let mut remote_writing = BTreeSet::new();
    let mut remote_last: BTreeMap<String, ([u8; 3], Instant)> = BTreeMap::new();
    let mut remote_check: Option<tokio::task::JoinHandle<()>> = None;
    let mut remote_checked = Instant::now() - Duration::from_secs(5);
    let mut had_lights = false;
    let mut eased: Vec<[f64; 3]> = Vec::new();
    let mut eased_at = Instant::now();
    while let Some(app) = state.upgrade() {
        if app.rgb_stop.load(Ordering::Acquire) {
            drop(discovery);
            dial.shutdown().await;
            writes.shutdown().await;
            if let Some(task) = connected_scan {
                task.abort();
                let _ = task.await;
            }
            let mut blackout = tokio::task::JoinSet::new();
            for lamp in lamps.into_values() {
                blackout.spawn(async move { lamp.send([0, 0, 0]).await });
            }
            // Colours already on their way must land before the black one does.
            let _ = tokio::time::timeout(Duration::from_secs(1), async {
                while remote_writes.join_next().await.is_some() {}
            })
            .await;
            let (config, ready) = {
                let server = app.rgb_bridge.read();
                (server.config.clone(), server.ready())
            };
            if let Some(config) = config.filter(|_| app.rgb.read().ambient.settings.enabled) {
                for id in ready {
                    let (client, config) = (client.clone(), config.clone());
                    blackout.spawn(async move {
                        bridge::colour(&client, &config, &id, [0, 0, 0]).await
                    });
                }
            }
            let result = tokio::time::timeout(Duration::from_secs(2), async {
                while let Some(result) = blackout.join_next().await {
                    if !matches!(result, Ok(Ok(()))) {
                        tracing::warn!("A Bluetooth light did not acknowledge shutdown");
                    }
                }
            })
            .await;
            if result.is_err() {
                tracing::warn!("Timed out switching off Bluetooth lights");
                blackout.shutdown().await;
            }
            app.ambient_stopped.store(true, Ordering::Release);
            return;
        }
        let (mut settings, elapsed, mut boot) = {
            let rgb = app.rgb.read();
            (
                rgb.ambient.settings.clone(),
                rgb.ambient.started.elapsed().as_secs_f64(),
                rgb.ambient.boot.map(|time| time.elapsed().as_secs_f64()),
            )
        };
        if settings.enabled && settings.follow_rig_preset {
            let devices = app.devices.read();
            let store = app.presets.read();
            let id = store.preferences.effective_for(
                crate::presets::Category::Lighting,
                &store.running_games,
                &devices,
            );
            if let Some(profile) = store
                .preferences
                .custom_profiles
                .iter()
                .find(|profile| Some(profile.id.as_str()) == id.as_deref())
            {
                if let Some(saved) = &profile.rgb_settings {
                    let mut selected = saved.clone();
                    selected.enabled = settings.enabled;
                    selected.auto_connect_lights = settings.auto_connect_lights;
                    selected.devices = settings.devices;
                    settings = selected;
                } else if let Some(legacy) = &profile.ambient {
                    use crate::lighting::AmbientEffect;
                    if !legacy.enabled || legacy.effect == AmbientEffect::Off {
                        settings.effect = "LED Off".into();
                        settings.telemetry = false;
                        settings.indicators = false;
                        boot = None;
                    } else if legacy.effect == AmbientEffect::Solid {
                        settings.effect = "Static".into();
                        settings.primary.clone_from(&profile.colour);
                        settings.brightness = profile.brightness;
                        settings.palette_in_standby = false;
                        settings.telemetry = false;
                        settings.indicators = false;
                        boot = None;
                    }
                }
            }
        }
        if settings.enabled && settings.auto_connect_lights {
            if discovery.is_none()
                && (discovery_error.is_none() || last_scan.elapsed() >= Duration::from_secs(12))
            {
                match Discovery::start() {
                    Ok(watcher) => {
                        discovery = Some(watcher);
                        discovery_error = None;
                    }
                    Err(error) => discovery_error = Some(error.to_string()),
                }
            }
            if connected_scan
                .as_ref()
                .is_some_and(|task| task.is_finished())
            {
                windows_connected = connected_scan.take().unwrap().await.unwrap_or_default();
            }
            if connected_scan.is_none() && last_scan.elapsed() >= Duration::from_secs(12) {
                last_scan = Instant::now();
                connected_scan = Some(tokio::spawn(super::bluetooth::windows_connected_lights()));
            }
        } else {
            discovery = None;
            discovery_error = None;
            windows_connected.clear();
            if let Some(task) = connected_scan.take() {
                task.abort();
            }
            automatic.clear();
        }
        // A light the bridge server holds is left to the server, even if its
        // address is also listed here: this PC would only count it twice.
        let held: BTreeSet<u64> = app
            .rgb_bridge
            .read()
            .lights
            .iter()
            .filter(|light| light.enabled || light.connected)
            .filter_map(|light| super::bluetooth_address(&light.id))
            .collect();
        let mut devices: BTreeSet<_> = settings
            .devices
            .split([',', '\n'])
            .map(str::trim)
            .filter_map(super::bluetooth_address)
            .collect();
        if settings.auto_connect_lights {
            devices.extend(windows_connected.iter().copied());
            devices.extend(automatic.iter().copied());
            if let Some(watcher) = &discovery {
                devices.extend(watcher.addresses());
            }
        }

        let (server, remote, server_problem) = {
            let server = app.rgb_bridge.read();
            (
                server.config.clone(),
                server.ready(),
                server.problem.clone(),
            )
        };
        // Ask the server what it holds every few seconds, without waiting on it.
        if let Some(config) = &server {
            if remote_checked.elapsed() >= Duration::from_secs(5)
                && remote_check.as_ref().is_none_or(|task| task.is_finished())
            {
                remote_checked = Instant::now();
                let (client, config, app) = (client.clone(), config.clone(), app.clone());
                remote_check = Some(tokio::spawn(async move {
                    let answer = bridge::status(&client, &config).await;
                    let mut server = app.rgb_bridge.write();
                    // It may have been changed or forgotten while we asked.
                    if server.config.as_ref().map(|now| &now.address) != Some(&config.address) {
                        return;
                    }
                    server.online = answer.is_ok();
                    match answer {
                        Ok(lights) => {
                            server.lights = lights;
                            server.problem.clear();
                        }
                        Err(problem) => server.problem = problem,
                    }
                }));
            }
        }
        while let Some(result) = remote_writes.try_join_next() {
            if let Ok((id, pixel, result)) = result {
                remote_writing.remove(&id);
                match result {
                    Ok(()) => {
                        remote_last.insert(id, (pixel, Instant::now()));
                    }
                    // Stop sending until the next check says it is back.
                    Err(problem) => {
                        let mut server = app.rgb_bridge.write();
                        server.online = false;
                        server.problem = problem;
                        remote_last.clear();
                    }
                }
            }
        }
        remote_last.retain(|id, _| remote.contains(id));

        devices.retain(|address| !held.contains(address));

        *app.local_lights.write() = if settings.enabled {
            devices
                .iter()
                .map(|address| (*address, lamps.contains_key(address)))
                .collect()
        } else {
            Vec::new()
        };
        app.ambient_lights.store(
            if settings.enabled {
                lamps.len() + remote.len()
            } else {
                0
            },
            Ordering::Relaxed,
        );

        if !settings.enabled {
            had_lights = false;
            remote_last.clear();
            lamps.clear();
            retry.clear();
            failures.clear();
            last.clear();
            dial.abort_all();
            while dial.try_join_next().is_some() {}
            writes.abort_all();
            while writes.try_join_next().is_some() {}
            dialing.clear();
            writing.clear();
            app.rgb.write().ambient.boot = None;
            app.rgb.write().ambient.status = "Ambient RGB output is off".into();
        } else if devices.is_empty() && remote.is_empty() {
            had_lights = false;
            app.rgb.write().ambient.status = if server.is_some() {
                if server_problem.is_empty() {
                    "Waiting for lights on the bridge server".into()
                } else {
                    format!("Bridge server unavailable: {server_problem}")
                }
            } else if settings.auto_connect_lights {
                discovery_error.as_ref().map_or_else(
                    || "Scanning for compatible Bluetooth lights".into(),
                    |error| format!("Bluetooth discovery unavailable: {error}"),
                )
            } else {
                "Enable auto-connect or enter a Bluetooth address".into()
            };
        } else {
            lamps.retain(|address, _| devices.contains(address));
            last.retain(|address, _| devices.contains(address));
            retry.retain(|address, _| devices.contains(address));
            failures.retain(|address, _| devices.contains(address));
            while let Some(result) = dial.try_join_next() {
                if let Ok((address, result)) = result {
                    dialing.remove(&address);
                    if !devices.contains(&address) {
                        continue;
                    }
                    match result {
                        Ok(lamp) => {
                            retry.remove(&address);
                            failures.remove(&address);
                            if settings.auto_connect_lights
                                && !settings
                                    .devices
                                    .split([',', '\n'])
                                    .filter_map(|text| super::bluetooth_address(text.trim()))
                                    .any(|id| id == address)
                            {
                                automatic.insert(address);
                            }
                            lamps.insert(address, Arc::new(lamp));
                        }
                        Err(error) => {
                            retry.insert(address, Instant::now());
                            failures.insert(address, error);
                        }
                    }
                }
            }
            while let Some(result) = writes.try_join_next() {
                if let Ok((address, pixel, result)) = result {
                    writing.remove(&address);
                    if !devices.contains(&address) {
                        continue;
                    }
                    match result {
                        Ok(()) => {
                            last.insert(address, pixel);
                        }
                        Err(error) => {
                            lamps.remove(&address);
                            last.remove(&address);
                            retry.insert(address, Instant::now());
                            failures.insert(address, error);
                        }
                    }
                }
            }
            for &address in &devices {
                if dialing.len() >= 4 {
                    break;
                }
                if lamps.contains_key(&address)
                    || dialing.contains(&address)
                    || retry
                        .get(&address)
                        .is_some_and(|time: &Instant| time.elapsed() < Duration::from_secs(8))
                {
                    continue;
                }
                dialing.insert(address);
                let kind = discovery
                    .as_ref()
                    .and_then(|watcher| watcher.address_type(address));
                dial.spawn(async move { (address, Lamp::connect(address, kind).await) });
            }
            let has_lights = !lamps.is_empty() || !remote.is_empty();
            let came_on = has_lights && !had_lights;
            had_lights = has_lights;
            if came_on {
                let now = Instant::now();
                let mut rgb = app.rgb.write();
                let delay = if settings.synchronize_startup && rgb.wheel.settings.enabled {
                    rgb.wheel
                        .boot
                        .map(|started| {
                            (effects::startup_duration(&rgb.wheel.settings)
                                - started.elapsed().as_secs_f64())
                            .max(0.)
                        })
                        .unwrap_or(0.)
                } else {
                    0.
                };
                rgb.ambient.boot = Some(now + Duration::from_secs_f64(delay));
                boot = Some(0.);
            }
            let lights_paused = app.lights_paused.load(Ordering::Acquire);
            let total = devices.len() + remote.len();
            // A menu's frame goes over whatever the lights were doing.
            let trial = super::LightTrial::fresh(&app.light_trial.read().room)
                .filter(|shown| !shown.is_empty());
            let frame = if lights_paused {
                vec![[0; 3]; total]
            } else if let Some(shown) = trial {
                (0..total).map(|index| shown[index % shown.len()]).collect()
            } else {
                effects::render(&settings, elapsed, boot, Some(&app.telemetry.read()), total)
            };
            // Idle effects glide from one step to the next. Anything that has to
            // snap, such as a flash or an indicator, is left as it was drawn.
            let glides = !lights_paused
                && !matches!(
                    settings.effect.as_str(),
                    "Police Lights" | "Lightning" | "Sparkle" | "Confetti" | "Triple Flash"
                )
                && matches!(
                    effects::mode(&settings, boot, Some(&app.telemetry.read())),
                    effects::Mode::Standby
                );
            let blend = if glides {
                1. - (-eased_at.elapsed().as_secs_f64() / GLIDE_SECONDS).exp()
            } else {
                1.
            };
            eased_at = Instant::now();
            let frame = glide(&mut eased, &frame, blend);
            // Effects run along the lights in the order you gave them.
            let mut slots: Vec<String> = devices
                .iter()
                .map(|address| bridge::address_text(*address))
                .chain(remote.iter().cloned())
                .collect();
            app.rgb_bridge.read().prefs.sort(&mut slots);
            let flashing = app
                .identify_light
                .read()
                .clone()
                .filter(|(_, since)| since.elapsed() < Duration::from_secs(3));
            let shown = |id: &str| match &flashing {
                Some((wanted, since)) if wanted == id && !lights_paused => {
                    if since.elapsed().as_millis() / 300 % 2 == 0 {
                        [255, 255, 255]
                    } else {
                        [0, 0, 0]
                    }
                }
                _ => {
                    let at = slots.iter().position(|slot| slot == id).unwrap_or(0);
                    frame[at.min(frame.len() - 1)]
                }
            };
            for &address in &devices {
                let Some(lamp) = lamps.get(&address) else {
                    continue;
                };
                let pixel = shown(&bridge::address_text(address));
                if last.get(&address) == Some(&pixel) || writing.contains(&address) {
                    continue;
                }
                writing.insert(address);
                let lamp = lamp.clone();
                writes.spawn(async move { (address, pixel, lamp.send(pixel).await) });
            }

            // The server's lights follow on from our own, one frame in flight each.
            if let Some(config) = &server {
                for id in &remote {
                    let pixel = shown(id);
                    // An unchanged colour is repeated now and then, in case the
                    // strip missed it or came back after losing power.
                    let recent = remote_last.get(id).is_some_and(|(sent, at)| {
                        let wait = if *sent == pixel { 2000 } else { 35 };
                        at.elapsed() < Duration::from_millis(wait)
                    });
                    if recent || remote_writing.contains(id) {
                        continue;
                    }
                    remote_writing.insert(id.clone());
                    let (client, config, id) = (client.clone(), config.clone(), id.clone());
                    remote_writes.spawn(async move {
                        let result = bridge::colour(&client, &config, &id, pixel).await;
                        (id, pixel, result)
                    });
                }
            }

            let connected = lamps.len() + remote.len();
            app.rgb.write().ambient.status = if lights_paused && connected > 0 {
                "Ambient RGB · paused".into()
            } else if connected == 0 {
                failures.values().next().map_or_else(
                    || "Waiting for Bluetooth lights to reconnect".into(),
                    |error| format!("Bluetooth RGB unavailable: {error} · retrying"),
                )
            } else {
                format!(
                    "Ambient RGB · {connected} of {total} lights connected{}{}",
                    if remote.is_empty() {
                        ""
                    } else {
                        " · through the bridge server"
                    },
                    failures
                        .values()
                        .next()
                        .map_or_else(String::new, |error| format!(" · {error}"))
                )
            };
        }
        drop(app);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

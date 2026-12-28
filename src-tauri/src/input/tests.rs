use super::*;

#[test]
fn mirroring_preserves_keyboard_and_skips_reserved_gear_outputs() {
    let mut settings = Settings::default();
    settings.shifter.enabled = true;
    settings.shifter.source_buttons[1] = 5;
    settings.shifter.output_buttons[1] = 1;
    let device = Device {
        id: "wheel".into(),
        name: "Wheel".into(),
        button_count: 2,
    };
    settings.bindings.push(Binding {
        id: "existing".into(),
        device: device.id.clone(),
        label: device.name.clone(),
        button: 1,
        key: "Space".into(),
        mode: "Pulse".into(),
        milliseconds: 90,
        virtual_button: None,
        name: String::new(),
        game: Default::default(),
        action: String::new(),
    });
    assert!(settings.mirror_buttons(&device, 2).is_err());
    assert_eq!(settings.bindings[0].virtual_button, None);
    assert_eq!(settings.mirror_buttons(&device, 3).unwrap(), 2);
    assert_eq!(settings.bindings[0].key, "Space");
    assert_eq!(settings.bindings[0].virtual_button, Some(2));
    assert_eq!(settings.bindings[1].virtual_button, Some(3));
    assert_eq!(settings.required_virtual_buttons(), 3);
    assert!(!settings.virtual_buttons_enabled);
    assert_eq!(settings.mirror_buttons(&device, 3).unwrap(), 0);
}

#[test]
fn handbrake_button_holds_through_noise_and_releases_on_disconnect() {
    let settings = Handbrake::default();
    assert!(!settings.button_pressed(Some(0.49), false));
    assert!(settings.button_pressed(Some(0.50), false));
    assert!(settings.button_pressed(Some(0.48), true));
    assert!(!settings.button_pressed(Some(0.45), true));
    assert!(!settings.button_pressed(None, true));
}

#[test]
fn a_blip_follows_a_single_downshift_only() {
    let shifter = Shifter {
        blip: true,
        blip_percent: 40,
        blip_ms: 100,
        ..Default::default()
    };
    let start = Instant::now();
    let mut blip = Blip::default();
    assert_eq!(blip.step(Some(3), &shifter, start), None);
    assert_eq!(blip.step(None, &shifter, start), None);
    assert_eq!(blip.step(Some(2), &shifter, start), Some(0.4));
    assert_eq!(
        blip.step(Some(2), &shifter, start + Duration::from_millis(101)),
        None
    );
    // Up, two down at once and into reverse do nothing.
    let later = start + Duration::from_secs(1);
    for gear in [4, 2, 1, 0] {
        let level = blip.step(Some(gear), &shifter, later);
        assert_eq!(level.is_some(), gear == 1);
        blip.until = None;
    }
}

#[test]
fn shifter_rejects_duplicate_gear_buttons() {
    let mut settings = Shifter {
        enabled: true,
        device: "hgp".into(),
        source_buttons: [4, 5, 6, 7, 8, 9, 10, 11],
        output_buttons: [8, 1, 2, 3, 4, 5, 6, 7],
        ..Default::default()
    };
    assert!(settings.validate().is_ok());
    settings.output_buttons[1] = 8;
    assert!(settings.validate().is_err());
    settings.output_buttons[1] = 1;
    settings.source_buttons[1] = 4;
    assert!(settings.validate().is_err());
}

#[test]
fn curve_and_smoothing_shape_the_output() {
    let mut binding = VirtualAxis {
        source: "a".into(),
        curve: 50,
        ..Default::default()
    };
    let mut axes = vec![Axis {
        id: "a".into(),
        device_id: String::new(),
        standard_axis: None,
        device: String::new(),
        name: String::new(),
        raw: 50,
        min: 0,
        max: 100,
    }];
    assert_eq!(binding.output_fraction(&axes[0]), Some(0.25));
    binding.curve = -50;
    assert!((binding.output_fraction(&axes[0]).unwrap() - 0.5_f64.sqrt()).abs() < 1e-10);

    binding.curve = 0;
    let mut filter = AxisFilter::default();
    axes[0].raw = 0;
    assert_eq!(filter.step(&binding, &axes, 0.1).unwrap().output, 0.0);
    axes[0].raw = 100;
    // Nothing holds a stamped pedal back unless smoothing is asked for.
    assert_eq!(filter.step(&binding, &axes, 0.001).unwrap().output, 1.0);
    axes[0].raw = 0;
    filter.step(&binding, &axes, 0.001);
    axes[0].raw = 100;

    binding.smoothing_ms = 100;
    let smoothed = filter.step(&binding, &axes, 0.1).unwrap().output;
    assert!(smoothed > 0.6 && smoothed < 0.7);
    for _ in 0..100 {
        filter.step(&binding, &axes, 0.016);
    }
    assert_eq!(filter.step(&binding, &axes, 0.016).unwrap().output, 1.0);
    // One missed reading is ridden over; a pedal that has gone is let go.
    assert_eq!(filter.step(&binding, &[], 0.016).unwrap().output, 1.0);
    assert!(filter.step(&binding, &[], 0.1).is_none());
}

#[test]
fn pedal_deadzone_keeps_rest_at_zero_and_rescales_travel() {
    let mut binding = VirtualAxis {
        deadzone_percent: 5,
        ..Default::default()
    };
    let mut axis = Axis {
        id: String::new(),
        device_id: String::new(),
        standard_axis: None,
        device: String::new(),
        name: String::new(),
        raw: 4,
        min: 0,
        max: 100,
    };
    assert_eq!(binding.output_fraction(&axis), Some(0.0));
    axis.raw = 50;
    assert!((binding.output_fraction(&axis).unwrap() - 45.0 / 95.0).abs() < 1e-10);
    axis.raw = 100;
    assert_eq!(binding.output_fraction(&axis), Some(1.0));
    binding.invert = true;
    axis.raw = 96;
    assert_eq!(binding.output_fraction(&axis), Some(0.0));
    axis.raw = 0;
    assert_eq!(binding.output_fraction(&axis), Some(1.0));
    binding.deadzone_percent = 100;
    assert_eq!(binding.output_fraction(&axis), Some(0.0));
}

#[test]
fn a_calibrated_pedal_uses_its_own_ends() {
    let mut binding = VirtualAxis {
        low: 200,
        high: 800,
        ..Default::default()
    };
    let mut axis = Axis {
        id: String::new(),
        device_id: String::new(),
        standard_axis: None,
        device: String::new(),
        name: String::new(),
        raw: 10,
        min: 0,
        max: 100,
    };
    assert_eq!(binding.output_fraction(&axis), Some(0.0));
    axis.raw = 50;
    assert!((binding.output_fraction(&axis).unwrap() - 0.5).abs() < 1e-10);
    axis.raw = 90;
    assert_eq!(binding.output_fraction(&axis), Some(1.0));
    // The ends are of the travel, so they are read after inversion.
    binding.invert = true;
    assert_eq!(binding.output_fraction(&axis), Some(0.0));
}

#[test]
fn saving_keyboard_mappings_preserves_virtual_pedal_assignments() {
    let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let path = directory.join("input-mapping.ini");
    let mut store = Store::open(path.clone(), None);
    assert!(!store.view.settings.virtual_pedals.enabled);
    let stale_mapping_settings = store.view.settings.clone();

    let mut pedals = VirtualPedals {
        enabled: true,
        ..Default::default()
    };
    pedals.axes[1] = VirtualAxis {
        source: "pedals:1".into(),
        invert: true,
        deadzone_percent: 5,
        ..Default::default()
    };
    store.save_virtual_pedals(pedals).unwrap();
    store.save_mapping(stale_mapping_settings).unwrap();

    let reopened = Store::open(path, None);
    let saved = &reopened.view.settings.virtual_pedals;
    assert!(saved.enabled);
    assert_eq!(saved.axes[1].source, "pedals:1");
    assert!(saved.axes[1].invert);
    assert_eq!(saved.axes[1].deadzone_percent, 5);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn a_games_own_buttons_replace_the_every_game_ones() {
    let one = |id: &str, button: usize, game: &str| Binding {
        id: id.into(),
        device: "wheel".into(),
        label: "Wheel".into(),
        button,
        key: "H".into(),
        mode: "Hold".into(),
        milliseconds: 90,
        virtual_button: None,
        name: String::new(),
        game: game.into(),
        action: String::new(),
    };
    let all = [
        one("every", 1, ""),
        one("shared", 2, ""),
        one("truck", 1, "trucks"),
        one("rally", 1, "DiRT Rally 2.0"),
    ];
    let ids = |game| -> Vec<String> {
        for_game(&all, game)
            .into_iter()
            .map(|binding| binding.id)
            .collect()
    };
    assert_eq!(ids(Some("American Truck Simulator")), ["shared", "truck"]);
    assert_eq!(ids(Some("DiRT Rally 2.0")), ["shared", "rally"]);
    assert_eq!(ids(None), ["every", "shared"]);
}

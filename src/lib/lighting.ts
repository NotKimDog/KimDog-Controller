// Shapes shared by the lighting components; mirrors src-tauri/src/rgb.
export type Rule = {
  effect: string; enabled: boolean; colour: string; secondary: string; pattern: string; target: string;
  priority: number; brightness: number; flash_hz: number; first_led: number; last_led: number;
  fuel_litres: number; keep_rpm: boolean | null; dim_engine_off: boolean | null; engine_off: number;
};

export type Settings = {
  enabled: boolean; follow_rig_preset: boolean; effect: string; primary: string; secondary: string; brightness: number;
  speed: number; intensity: number; trail: number; reverse: boolean; repeat: boolean; startup: string;
  synchronize_startup: boolean;
  rim_startups: Record<string, { startup: string }>; startup_primary: string; startup_secondary: string; startup_speed: number;
  startup_brightness: number; startup_sequence: string; telemetry: boolean; max_rpm: number; redline_flash: boolean;
  redline_percent: number; idle_rpm: number; indicators: boolean; devices: string; auto_connect_lights: boolean;
  indicator_colour: string; random_colours: boolean; button_random: boolean; button_reverse: boolean; indicator_brightness: number; indicator_priority: boolean; redline_colour: string;
  wheel_palette: string[]; palette_in_standby: boolean; palette_in_telemetry: boolean;
  indicator_animation: number; indicator_leds: number; indicator_outside_in: boolean; indicator_duration_ms: number;
  indicator_adaptive: boolean; indicator_end_flash: boolean; redline_style: number; flash_speed: number;
  flash_intensity: number; button_effect: string; button_speed: number; button_redline: boolean;
  button_truck_power: boolean; button_engine_off: number; button_driving: string; effect_sets: Record<string, Rule[]>; button_two_colours: boolean; button_primary: string; button_secondary: string;
  telemetry_effects: Rule[];
};

export type Options = {
  indicators: string[]; limiters: string[]; buttons: string[]; random_effects: string[]; random_buttons: string[]; patterns: string[]; targets: string[];
  games: string[];
  effects: { rule: Rule; games: string; live: boolean | null; played: string[] }[];
};

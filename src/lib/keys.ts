// Key names as people say them. Saved keys come from the browser ("KeyH", "NumpadMultiply")
// or from older setups ("H", "D1", "Multiply", "Return"), and both read the same here.
const NAMES: Record<string, string> = {
  return: "Enter", enter: "Enter", space: "Space", escape: "Esc", backspace: "Backspace", tab: "Tab",
  multiply: "Numpad *", numpadmultiply: "Numpad *", divide: "Numpad /", numpaddivide: "Numpad /",
  add: "Numpad +", numpadadd: "Numpad +", subtract: "Numpad -", numpadsubtract: "Numpad -",
  decimal: "Numpad .", numpaddecimal: "Numpad .",
  bracketleft: "[", oem4: "[", bracketright: "]", oem6: "]", backslash: "\\", oem5: "\\",
  semicolon: ";", oem1: ";", quote: "'", oem7: "'", minus: "-", oemminus: "-", equal: "=", oemplus: "=",
  comma: ",", oemcomma: ",", period: ".", oemperiod: ".", slash: "/", oem2: "/", backquote: "`", oem3: "`",
  altleft: "Left Alt", leftalt: "Left Alt", altright: "Right Alt", rightalt: "Right Alt",
  shiftleft: "Left Shift", leftshift: "Left Shift", shiftright: "Right Shift", rightshift: "Right Shift",
  controlleft: "Left Ctrl", leftctrl: "Left Ctrl", leftcontrol: "Left Ctrl",
  controlright: "Right Ctrl", rightctrl: "Right Ctrl", rightcontrol: "Right Ctrl",
  arrowleft: "Left Arrow", arrowright: "Right Arrow", arrowup: "Up Arrow", arrowdown: "Down Arrow",
  pageup: "Page Up", prior: "Page Up", pagedown: "Page Down", next: "Page Down", numlock: "Num Lock",
};

export function keyName(code: string): string {
  // Ctrl, Shift or Alt with another key.
  if (code.includes("+") && code.length > 1) return code.split("+").filter(Boolean).map(keyName).join(" + ");
  const known = NAMES[code.toLowerCase()];
  if (known) return known;
  const number = /^(?:Digit|D)(\d)$/i.exec(code);
  if (number) return number[1];
  const pad = /^NumPad(\d)$/i.exec(code);
  if (pad) return `Numpad ${pad[1]}`;
  return code.replace(/^Key(?=.$)/i, "").toUpperCase();
}

// The keys the truck games come set to.
export const TRUCKS: [name: string, key: string, mode: string][] = [
  ["Engine Start and Stop", "KeyE", "Pulse"], ["Parking Brake", "Space", "Pulse"],
  ["Left Indicator", "BracketLeft", "Pulse"], ["Right Indicator", "BracketRight", "Pulse"],
  ["Hazard Lights", "KeyF", "Pulse"], ["Lights", "KeyL", "Pulse"], ["High Beam", "KeyK", "Pulse"],
  ["Flash Headlights", "KeyJ", "Hold"], ["Horn", "KeyH", "Hold"], ["Air Horn", "KeyN", "Hold"],
  ["Wipers", "KeyP", "Pulse"], ["Cruise Control", "KeyC", "Pulse"], ["Engine Brake", "KeyB", "Pulse"],
  ["Attach Trailer", "KeyT", "Pulse"], ["Beacons", "KeyO", "Pulse"], ["Differential Lock", "KeyV", "Pulse"],
  ["Interact", "Enter", "Pulse"], ["World Map", "KeyM", "Pulse"],
];

/** What a truck game does with this key as it comes, if anything. */
export function truckAction(code: string) {
  return code ? TRUCKS.find(([, key]) => keyName(key) === keyName(code))?.[0] : undefined;
}

/** What a button can follow in the truck games: the game's own name for it, ours, and how it presses. */
export const GAME_ACTIONS: [action: string, name: string, mode: string][] = [
  ["horn", "Horn", "Hold"], ["airhorn", "Air Horn", "Hold"], ["lighthorn", "Flash Headlights", "Hold"],
  ["light", "Lights", "Pulse"], ["hblight", "High Beam", "Pulse"],
  ["lblinker", "Left Indicator", "Pulse"], ["rblinker", "Right Indicator", "Pulse"],
  ["flasher4way", "Hazard Lights", "Pulse"], ["beacon", "Beacons", "Pulse"], ["wipers", "Wipers", "Pulse"],
  ["wipersback", "Wipers Back", "Pulse"], ["engine", "Engine Start and Stop", "Pulse"],
  ["engineelect", "Electrics", "Pulse"], ["parkingbrake", "Parking Brake", "Pulse"],
  ["trailerbrake", "Trailer Brake", "Hold"], ["motorbrake", "Motor Brake", "Hold"],
  ["engbraketog", "Engine Brake", "Pulse"], ["engbrakeup", "Engine Brake Increase", "Pulse"],
  ["engbrakedwn", "Engine Brake Decrease", "Pulse"], ["retarderup", "Retarder Increase", "Pulse"],
  ["retarderdown", "Retarder Decrease", "Pulse"], ["cruiectrl", "Cruise Control", "Pulse"],
  ["cruiectrlinc", "Cruise Speed Up", "Pulse"], ["cruiectrldec", "Cruise Speed Down", "Pulse"],
  ["cruiectrlres", "Cruise Resume", "Pulse"], ["gearup", "Gear Up", "Pulse"], ["geardown", "Gear Down", "Pulse"],
  ["attach", "Attach Trailer", "Pulse"], ["activate", "Interact", "Pulse"], ["diflock", "Differential Lock", "Pulse"],
  ["liftaxle", "Lift Axle", "Pulse"], ["quickpark", "Quick Park", "Pulse"], ["navmap", "World Map", "Pulse"],
  ["showmirrors", "Mirrors", "Pulse"], ["showhud", "Dashboard Display", "Pulse"],
  ["cam1", "Interior Camera", "Pulse"], ["cam2", "Chase Camera", "Pulse"], ["camcycle", "Next Camera", "Pulse"],
  ["lookleft", "Look Left", "Hold"], ["lookright", "Look Right", "Hold"], ["mpptt", "Push To Talk", "Hold"],
  ["screenshot", "Screenshot", "Pulse"], ["quicksave", "Quick Save", "Pulse"], ["quickload", "Quick Load", "Pulse"],
];

/** A truck game's profile, as it describes itself. */
export type GameProfile = { id: string; name: string; company: string; truck: string; distance_km: number; experience: number; played: number; picture: number };
/** What KimDog has read for one truck game. Keys are there once a profile is chosen. */
export type GameKeys = { id: string; name: string; profiles: GameProfile[]; profile: string | null; file: string | null; saved: number | null; chosen_folder: string | null; keys: Record<string, string> };

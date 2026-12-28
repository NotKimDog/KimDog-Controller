import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

// How measurements are shown. Everything is recorded and sent in metric; this only changes the screen.
// The PC keeps a copy, so a paired phone or tablet shows the same and can change them.
export type Units = {
  distance: "mi" | "km";
  temperature: "C" | "F";
  weight: "kg" | "lb" | "t";
  pressure: "psi" | "bar";
  power: "bhp" | "kW" | "PS";
  torque: "Nm" | "lbft";
  fuel: "L" | "gal" | "usgal";
  time: "12" | "24";
};

/** Every unit that can be chosen, as Settings and the first run list them. */
export const UNIT_ROWS: { key: keyof Units; title: string; choices: [string, string][] }[] = [
  { key: "distance", title: "Speed and Distance", choices: [["mi", "Miles and mph"], ["km", "Kilometres and km/h"]] },
  { key: "temperature", title: "Temperature", choices: [["C", "Celsius °C"], ["F", "Fahrenheit °F"]] },
  { key: "power", title: "Engine Power", choices: [["bhp", "bhp"], ["kW", "kW"], ["PS", "PS"]] },
  { key: "torque", title: "Torque", choices: [["Nm", "Newton Metres"], ["lbft", "Pound-Feet"]] },
  { key: "fuel", title: "Fuel", choices: [["L", "Litres"], ["gal", "UK Gallons"], ["usgal", "US Gallons"]] },
  { key: "weight", title: "Weight", choices: [["kg", "Kilograms"], ["lb", "Pounds"], ["t", "Tonnes"]] },
  { key: "pressure", title: "Pressure", choices: [["psi", "PSI"], ["bar", "Bar"]] },
  { key: "time", title: "Clock", choices: [["12", "12-hour · 1:00 pm"], ["24", "24-hour · 13:00"]] },
];

const KEY = "units";
export const KM_PER_MILE = 1.609344;
const LB_PER_KG = 2.2046226;
const PSI_PER_BAR = 14.503774;
const WATTS_PER = { bhp: 745.69987, kW: 1000, PS: 735.49875 };
const LBFT_PER_NM = 0.73756215;
const LITRES_PER = { gal: 4.54609, usgal: 3.785411784 };

/** A sensible start for where this PC says it is: British roads in miles, temperatures in Celsius. */
function local(): Omit<Units, "time"> {
  // The time zone first: plenty of British PCs are set to US English.
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const region = zone === "Europe/London" ? "GB" : (navigator.language.split("-")[1] ?? "").toUpperCase();
  if (region === "US") return { distance: "mi", temperature: "F", weight: "lb", pressure: "psi", power: "bhp", torque: "lbft", fuel: "usgal" };
  if (region === "GB") return { distance: "mi", temperature: "C", weight: "kg", pressure: "psi", power: "bhp", torque: "Nm", fuel: "L" };
  return { distance: "km", temperature: "C", weight: "kg", pressure: "bar", power: "kW", torque: "Nm", fuel: "L" };
}

function load(): Units {
  // The clock starts on 12-hour everywhere.
  const start: Units = { ...local(), time: "12" };
  try {
    return { ...start, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return start;
  }
}

export const units = $state(load());

export function setUnit<K extends keyof Units>(key: K, value: Units[K]) {
  units[key] = value;
  localStorage.setItem(KEY, JSON.stringify(units));
  void invoke("save_units", { units: { [key]: value } }).catch(() => {});
}

/** Takes what the PC has kept, and gives it any unit it has not been told yet. */
async function matchPc() {
  const kept = await invoke<Partial<Units>>("get_units");
  Object.assign(units, kept);
  localStorage.setItem(KEY, JSON.stringify(units));
  const missing = Object.fromEntries(Object.entries(units).filter(([key]) => !(key in kept)));
  if (Object.keys(missing).length) await invoke("save_units", { units: missing });
}

// Outside the app, as in a plain browser, the copy kept here is all there is.
if ("__TAURI_INTERNALS__" in window) {
  void matchPc().catch(() => {});
  void listen("settings-changed", () => void matchPc().catch(() => {}));
}

/** A date or time in the chosen clock: 1:00 pm or 13:00. */
export const clock = (when: Date | number, options: Intl.DateTimeFormatOptions = {}) =>
  new Date(when).toLocaleString(undefined, { hour: "numeric", minute: "2-digit", ...options, hour12: units.time === "12" });

export const speedUnit = () => (units.distance === "mi" ? "mph" : "km/h");
export const speedOf = (kmh: number) => (units.distance === "mi" ? kmh / KM_PER_MILE : kmh);
export const temperatureUnit = () => `°${units.temperature}`;
export const degreesOf = (celsius: number) => Math.round(units.temperature === "F" ? celsius * 1.8 + 32 : celsius);
export const temperature = (celsius: number) => `${degreesOf(celsius)} ${temperatureUnit()}`;

/** A weight, pressure, power, torque or amount of fuel from a game, in the chosen unit. Nothing for any other kind of value. */
export function converted(value: number | null, unit: string): { value: number | null; unit: string } | null {
  const by = (factor: number, to: string) => ({ value: value == null ? null : value * factor, unit: to });
  const power = unit === "W" ? 1 : unit === "kW" ? 1000 : unit === "bhp" || unit === "hp" ? WATTS_PER.bhp : 0;
  if (power) return by(power / WATTS_PER[units.power], units.power);
  if (unit === "N·m" || unit === "Nm" || unit === "N*m") return by(units.torque === "lbft" ? LBFT_PER_NM : 1, units.torque === "lbft" ? "lb·ft" : "N·m");
  if (unit === "L" || unit === "l") return units.fuel === "L" ? by(1, "L") : by(1 / LITRES_PER[units.fuel], units.fuel === "gal" ? "gal" : "US gal");
  if (unit === "°C") return { value: value == null || units.temperature === "C" ? value : value * 1.8 + 32, unit: temperatureUnit() };
  if (unit === "kg" && units.weight === "lb") return by(LB_PER_KG, "lb");
  // Tonnes are for truck cargo: anything under one stays in kilograms.
  if (unit === "kg" && units.weight === "t" && value != null && value >= 1000) return by(0.001, "t");
  if (unit === "psi" && units.pressure === "bar") return by(1 / PSI_PER_BAR, "bar");
  if (unit === "bar" && units.pressure === "psi") return by(PSI_PER_BAR, "psi");
  if (unit === "kPa") return units.pressure === "psi" ? by(PSI_PER_BAR / 100, "psi") : by(0.01, "bar");
  return null;
}

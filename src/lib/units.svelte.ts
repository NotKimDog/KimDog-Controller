// How measurements are shown. Everything is recorded and sent in metric; this only changes the screen.
export type Units = {
  distance: "mi" | "km";
  temperature: "C" | "F";
  weight: "kg" | "lb" | "t";
  pressure: "psi" | "bar";
  time: "12" | "24";
};

const KEY = "units";
export const KM_PER_MILE = 1.609344;
const LB_PER_KG = 2.2046226;
const PSI_PER_BAR = 14.503774;

/** A sensible start for where this PC says it is: British roads in miles, temperatures in Celsius. */
function local(): Omit<Units, "time"> {
  // The time zone first: plenty of British PCs are set to US English.
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const region = zone === "Europe/London" ? "GB" : (navigator.language.split("-")[1] ?? "").toUpperCase();
  if (region === "US") return { distance: "mi", temperature: "F", weight: "lb", pressure: "psi" };
  if (region === "GB") return { distance: "mi", temperature: "C", weight: "kg", pressure: "psi" };
  return { distance: "km", temperature: "C", weight: "kg", pressure: "bar" };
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
}

/** A date or time in the chosen clock: 1:00 pm or 13:00. */
export const clock = (when: Date | number, options: Intl.DateTimeFormatOptions = {}) =>
  new Date(when).toLocaleString(undefined, { hour: "numeric", minute: "2-digit", ...options, hour12: units.time === "12" });

export const speedUnit = () => (units.distance === "mi" ? "mph" : "km/h");
export const speedOf = (kmh: number) => (units.distance === "mi" ? kmh / KM_PER_MILE : kmh);
export const temperatureUnit = () => `°${units.temperature}`;
export const degreesOf = (celsius: number) => Math.round(units.temperature === "F" ? celsius * 1.8 + 32 : celsius);
export const temperature = (celsius: number) => `${degreesOf(celsius)} ${temperatureUnit()}`;

/** A weight or pressure from a game, in the chosen unit. Nothing for any other kind of value. */
export function converted(value: number | null, unit: string): { value: number | null; unit: string } | null {
  const by = (factor: number, to: string) => ({ value: value == null ? null : value * factor, unit: to });
  if (unit === "°C") return { value: value == null || units.temperature === "C" ? value : value * 1.8 + 32, unit: temperatureUnit() };
  if (unit === "kg" && units.weight === "lb") return by(LB_PER_KG, "lb");
  // Tonnes are for truck cargo: anything under one stays in kilograms.
  if (unit === "kg" && units.weight === "t" && value != null && value >= 1000) return by(0.001, "t");
  if (unit === "psi" && units.pressure === "bar") return by(1 / PSI_PER_BAR, "bar");
  if (unit === "bar" && units.pressure === "psi") return by(PSI_PER_BAR, "psi");
  if (unit === "kPa") return units.pressure === "psi" ? by(PSI_PER_BAR / 100, "psi") : by(0.01, "bar");
  return null;
}

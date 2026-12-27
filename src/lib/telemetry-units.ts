import { converted, units as chosen } from "./units.svelte";

export type TelemetryUnits = "auto" | "metric" | "imperial";

const preferenceKey = "kimdog.telemetry.units";
const kilometresPerMile = 1.609344;
const distanceChannel = /^(route distance|stage distance|stage length|distance travelled|track length|delivered distance|fuel range|odometer)$/i;

export function loadTelemetryUnits(): TelemetryUnits {
  try {
    const value = localStorage.getItem(preferenceKey);
    if (value === "metric" || value === "imperial") return value;
  } catch {
    // Unit selection still works in the current view if storage is unavailable.
  }
  return "auto";
}

export function saveTelemetryUnits(value: TelemetryUnits) {
  try {
    localStorage.setItem(preferenceKey, value);
  } catch {
    // Storage can be disabled by the WebView.
  }
}

export function usesMiles(units: TelemetryUnits, game?: string | null) {
  return units === "imperial" || (units === "auto" && (chosen.distance === "mi" || game === "American Truck Simulator"));
}

export function convertTelemetryReading(label: string, value: number | null, unit: string | undefined, imperial: boolean) {
  if (unit === "km/h") {
    return { value: value == null ? null : imperial ? value / kilometresPerMile : value, unit: imperial ? "mph" : "km/h" };
  }
  if ((unit === "m" || unit === "km") && distanceChannel.test(label)) {
    return {
      value: value == null ? null : value / (unit === "m" ? 1000 : 1) / (imperial ? kilometresPerMile : 1),
      unit: imperial ? "mi" : "km",
    };
  }
  // Some games name the unit in the label only.
  const known = unit || (/\(kg\)$/i.test(label) ? "kg" : undefined);
  return (known && converted(value, known)) || { value, unit };
}

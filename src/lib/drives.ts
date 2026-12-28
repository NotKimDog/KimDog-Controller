// What Drive History keeps, and how it is written out.
import { loadTelemetryUnits, usesMiles } from "./telemetry-units";
import { KM_PER_MILE } from "./units.svelte";

export type Drive = {
  started: number; ended: number; game: string; car: string; track: string;
  movingSeconds: number; distanceKm: number; topKmh: number; laps: number;
  bestLapSeconds: number | null;
  peakMotor: number | null; peakMosfet: number | null; peakMcu: number | null;
  // Missing from drives recorded before these were kept.
  lapTimes?: number[]; cargo?: string; from?: string; to?: string; earned?: number;
};

/** How a drive went: speed, engine speed, throttle, brake, gear and motor temperature, one point every `every` seconds of driving. */
export type Trace = { every: number; points: (number | null)[][] };

const gameUnits = loadTelemetryUnits();
export const miles = (game: string) => usesMiles(gameUnits, game);
export const distanceOf = (km: number, game: string) => (miles(game) ? km / KM_PER_MILE : km);
export const distanceText = (km: number, game: string) => {
  const value = distanceOf(km, game);
  return `${value.toFixed(value < 100 ? 1 : 0)} ${miles(game) ? "mi" : "km"}`;
};
export const speedUnit = (game: string) => (miles(game) ? "mph" : "km/h");
export const speedText = (kmh: number, game: string) => `${Math.round(distanceOf(kmh, game))} ${speedUnit(game)}`;

export function duration(seconds: number) {
  const minutes = Math.round(seconds / 60);
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

export function lapText(seconds: number) {
  const thousandths = Math.round(seconds * 1000);
  return `${Math.floor(thousandths / 60000)}:${((thousandths % 60000) / 1000).toFixed(3).padStart(6, "0")}`;
}

// Some games send file names, such as "ks_porsche_911_gt3". Names already written properly are left alone.
const SHOUTED = new Set(["acs", "amg", "bmw", "gmc", "gt", "gtr", "jdm", "ktm", "mg", "rs", "rsr", "tvr", "vw"]);
export const named = (text: string) => {
  if (/[A-Z]/.test(text) && !text.includes("_")) return text;
  return text.split(/[_\-\s]+/).filter((word) => word && word !== "ks").map((word) => {
    const lower = word.toLowerCase();
    if (lower === "kimdog") return "KimDog";
    if (/^v\d/.test(lower)) return lower;
    // Model codes such as E36M3 or GT3, and a few makers.
    if (SHOUTED.has(lower) || /[a-z]\d/.test(lower)) return word.toUpperCase();
    return word.charAt(0).toUpperCase() + word.slice(1);
  }).join(" ");
};

/** The car and place, or the load and route. Empty when the game sends neither. */
export const about = (drive: Drive) => {
  const route = drive.from && drive.to ? `${drive.from} to ${drive.to}` : drive.to ?? "";
  return [named(drive.car), named(drive.track), drive.cargo ?? "", route].filter(Boolean).join(" · ");
};

export const money = (amount: number, game: string) =>
  `${game.startsWith("Euro") ? "€" : "$"}${amount.toLocaleString()}`;

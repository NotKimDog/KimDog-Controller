// Which gear has been seen on this rig, and what each piece is doing now.
import { invoke } from "@tauri-apps/api/core";
import { every } from "./ui.svelte";
import { BANDS, baseTemperatures, type BaseHealth } from "./temperatures";

export type State = "connected" | "attention" | "disconnected";
export type Known = { key: string; name: string; kind: string; manufacturer: string; lastSeen: number };
type Seen = { name: string; kind: string; manufacturer: string; connected: boolean };

const KEY = "knownDevices";
/** A name is steadier than an id, which can change with the USB port. */
export const keyOf = (device: { kind: string; name: string }) => `${device.kind}:${device.name}`;

function read(): Record<string, Known> {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); }
  catch { return {}; }
}

// Gear the app has since learnt to name properly: the old name is not other gear.
const WAS: Record<string, string> = {
  "wheel:MOZA CS V2 Wheel": "wheel:MOZA CS Wheel",
  "wheelbase:Thrustmaster T248": "wheelbase:Thrustmaster Advanced Mode Racer",
};

function withoutOldNames(all: Record<string, Known>) {
  for (const [now, before] of Object.entries(WAS)) if (all[now]) delete all[before];
  return all;
}

export const known = $state<Record<string, Known>>(withoutOldNames(read()));
const save = () => localStorage.setItem(KEY, JSON.stringify(known));

export function remember(devices: Seen[]) {
  const now = Date.now();
  let changed = false;
  for (const { name, kind, manufacturer, connected } of devices) {
    if (!connected) continue;
    const key = keyOf({ kind, name });
    // The time is only rewritten now and then, not on every look.
    if (known[key] && now - known[key].lastSeen < 30_000) continue;
    known[key] = { key, name, kind, manufacturer, lastSeen: now };
    withoutOldNames(known);
    changed = true;
  }
  if (changed) save();
}

export function forget(key: string) {
  delete known[key];
  save();
}

export const trouble = $state({ pitHouse: false, baseHot: false, baseError: false, inputs: [] as string[] });

/** Why a connected device needs a look, if it does. */
export function concern(device: { kind: string; manufacturer: string }): string {
  if (trouble.pitHouse && device.manufacturer === "MOZA") return "Pit House is using it";
  if (device.kind === "wheelbase" && trouble.baseError) return "The base reports a fault";
  if (device.kind === "wheelbase" && trouble.baseHot) return "Running hot";
  const controls = device.kind === "pedals" ? ["throttle", "brake", "clutch"] : device.kind === "handbrake" ? ["handbrake"] : [];
  const odd = trouble.inputs.find((control) => controls.includes(control.toLowerCase()));
  return odd ? `Check the ${odd.toLowerCase()} input` : "";
}

let watchers = 0;
let stopLooking = () => {};

/** Keeps `trouble` current while something on screen shows it. One look serves all. */
export function watchTrouble() {
  if (!watchers++) stopLooking = start();
  return () => { if (!--watchers) stopLooking(); };
}

function start() {
  let busy = false;
  const look = async () => {
    if (busy) return;
    busy = true;
    try {
      const [pitHouse, health, alerts] = await Promise.all([
        invoke<boolean>("pit_house_open").catch(() => false),
        invoke<BaseHealth | null>("get_base_health").catch(() => null),
        invoke<{ control: string }[]>("get_input_alerts").catch(() => []),
      ]);
      trouble.pitHouse = pitHouse;
      trouble.baseError = !!health?.error;
      trouble.baseHot = baseTemperatures(health).some((reading) => reading.celsius >= BANDS[2].below);
      trouble.inputs = alerts.map((alert) => alert.control);
    } finally { busy = false; }
  };
  void look();
  return every(3000, look);
}

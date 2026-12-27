// What has been read from the rig, kept while the app is open. The startup screen
// fills it, so pages show it straight away and only refresh it.
import { invoke } from "@tauri-apps/api/core";
import { keep } from "./page-cache";
import type { Buttons } from "./components/WheelButtons.svelte";
import type { RoomLight } from "./components/RoomLights.svelte";

export type Device = {
  id: string; name: string; kind: string; connected: boolean;
  manufacturer: string; model: string; firmware?: string | null; port?: string | null;
};
export type Visitor = { id: string; name: string; kind: "Phone" | "Tablet"; system: string; browser: string; address: string };
export type Portable = {
  id: string; name: string; apple: boolean; manufacturer: string; model: string;
  vendor: string; product: string; serial: string; files: boolean; debugging: boolean;
  // Set for one that has the dashboard open instead of being plugged in.
  wifi?: Visitor;
};
// Keyboards and mice on a Logitech receiver or their own cable.
export type Peripheral = {
  id: string; name: string; kind: string; battery: number | null;
  charging: boolean; connected: boolean; receiver: number;
  days_left: number | null; hours_left: number | null; measured: boolean; wired: boolean;
};
export type Setting = {
  key: string; group: string; label: string; min: number; max: number; step: number; unit: string;
  choices: { label: string; value: number }[]; value: number | null; warning: string | null;
  colour: boolean; readonly: boolean;
};
export type Found = { settings: Setting[]; calibrations: [string, string][] };

export const rig = $state({
  /** Null until the first look. */
  devices: null as Device[] | null,
  handsets: [] as Portable[],
  peripherals: [] as Peripheral[],
  lights: [] as RoomLight[],
  address: null as string | null,
  buttons: null as Buttons | null,
  buttonsRim: undefined as string | undefined,
});

/** The settings each device last gave. */
export const settingsRead: Record<string, Found> = {};

const wireless = (wifi: Visitor): Portable => ({
  id: wifi.id, name: wifi.name, apple: /^iP/.test(wifi.system), manufacturer: "", model: "",
  vendor: "", product: "", serial: "", files: false, debugging: false, wifi,
});

export async function findHandsets() {
  try {
    const [plugged, visitors] = await Promise.all([
      invoke<Portable[]>("get_portable_devices"), invoke<Visitor[]>("get_visitors"),
    ]);
    rig.handsets = [...plugged, ...visitors.map(wireless)];
  } catch { rig.handsets = []; }
}

export async function findPeripherals() {
  try { rig.peripherals = await invoke<Peripheral[]>("get_peripherals"); }
  catch { rig.peripherals = []; }
}

export async function findAddress() {
  try { rig.address = await invoke<string | null>("get_dashboard_address"); }
  catch { rig.address = null; }
}

const MOZA_SETTINGS = ["wheelbase", "wheel", "pedals", "handbrake", "shifter", "meter"];

/** The slower reads off the gear itself, one at a time as they share a port. */
async function readGear(devices: Device[]) {
  const rim = devices.find((device) => device.kind === "wheel")?.model;
  if (rim) {
    // The wheel page's own settings, button lights among them.
    try { keep("wheel", await invoke("get_wheel_settings")); }
    catch { /* The wheel's page asks again. */ }
    try {
      rig.buttons = await invoke<Buttons | null>("get_wheel_buttons");
      rig.buttonsRim = rim;
    } catch { /* The wheel's page asks again. */ }
  }
  for (const device of devices) {
    if (device.manufacturer !== "MOZA" || !(MOZA_SETTINGS.includes(device.kind) || /hub/i.test(device.name))) continue;
    try {
      const found = await invoke<Found>("read_device_settings", { id: device.id });
      settingsRead[device.id] = found;
      // The pedal, handbrake and shifter pages keep their own copy.
      if (["pedals", "handbrake", "shifter"].includes(device.kind)) keep(`panel:${device.kind}`, { device, found });
    } catch { /* Read when its page opens instead. */ }
  }
}

/** Everything the pages would otherwise wait for. `gear` is false while another program holds it. */
export async function gather(devices: Device[], gear: boolean) {
  rig.devices = devices.filter((device) => device.connected);
  await Promise.all([
    findPeripherals(),
    findHandsets(),
    findAddress(),
    invoke<RoomLight[]>("get_room_lights").then((lights) => rig.lights = lights, () => {}),
    gear ? readGear(rig.devices) : Promise.resolve(),
  ]);
}

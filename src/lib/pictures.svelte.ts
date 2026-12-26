// Device pictures: the user's own photo, or the one from their Pit House install.
import { invoke } from "@tauri-apps/api/core";
const KEY = "devicePictures";
const ARTWORK = "https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/";

export const CREDIT = "Device pictures are the property of their makers (Moza Racing, Logitech, Thrustmaster), who hold the copyright. " +
  "KimDog Controller is not affiliated with or endorsed by any of them.";

/** Logitech's names for the pictures G HUB ships, matched against what Windows calls a device. */
const LOGITECH: [RegExp, string][] = [
  [/g29\b/i, "g29"],
  [/g920\b/i, "g920"],
  [/g923.*xbox/i, "g923-xbox"],
  [/g923.*(playstation|ps)/i, "g923-ps4"],
  [/g923/i, "g923-pc"],
  [/rs50/i, "rs50-base"],
  [/pro racing pedals/i, "pro-racing-pedals"],
  [/rs pedals/i, "rs-pedals"],
  [/pro.*wheel/i, "pro-wheel-base"],
  [/shifter.*handbrake/i, "rs-shifter-handbrake"],
  [/shifter/i, "rs-h-shifter"],
];

/** File names for the pictures taken from My Thrustmaster Panel. */
const THRUSTMASTER: [RegExp, string][] = [
  [/base pedals/i, "base-pedals"],
  [/t-?lcm/i, "t-lcm-pedals"],
  [/th8s/i, "th8s-shifter"],
  [/th8/i, "th8a-shifter"],
  [/t3pa/i, "t3pa-pedals"],
  [/raceline/i, "raceline-pedals"],
  [/tss/i, "tss-handbrake"],
  [/t-?gt/i, "t-gt"],
  [/ts-?xw/i, "ts-xw"],
  [/ts-?pc/i, "ts-pc"],
  [/t128.*(x\b|xbox)/i, "t128-xbox"],
  [/t128/i, "t128"],
  [/t150/i, "t150"],
  [/t248.*(x\b|xbox)/i, "t248-xbox"],
  [/t248/i, "t248"],
  [/t300/i, "t300"],
  [/t500/i, "t500"],
  [/t598/i, "t598"],
  [/t818/i, "t818"],
  [/tmx/i, "tmx"],
  [/\btx\b/i, "tx"],
];

/** Where the CDN keeps a picture of a MOZA device, for PCs without Pit House. */
export function cdnPicture(name: string) {
  if (name.startsWith("Logitech ")) {
    const match = LOGITECH.find(([pattern]) => pattern.test(name));
    return match ? `${ARTWORK}Logitech/${match[1]}.webp` : "";
  }
  if (name.startsWith("Thrustmaster ")) {
    const file = THRUSTMASTER.find(([pattern]) => pattern.test(name))?.[1];
    return file ? `${ARTWORK}Thrustmaster/${file}.png` : "";
  }
  if (!name.startsWith("MOZA ")) return "";
  const slug = name.slice(5).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").replace(/s$/, "");
  return `${ARTWORK}Moza/${slug}.png`;
}

/** The large device page picture on the CDN, for PCs without Pit House. */
export function cdnArt(name: string) {
  const small = cdnPicture(name);
  if (!name.startsWith("MOZA ") || !small) return null;
  const large = small.replace("/Moza/", "/Moza/large/");
  return { picture: large, numbers: name.endsWith(" Wheel") ? large.replace(/\.png$/, "-numbers.png") : null };
}

/** Whether the CDN is serving files right now. The query keeps a cached copy from answering. */
export function cdnReachable(timeout = 6000) {
  return new Promise<boolean>((resolve) => {
    const probe = new Image();
    const done = (reached: boolean) => { window.clearTimeout(timer); resolve(reached); };
    const timer = window.setTimeout(() => done(false), timeout);
    probe.onload = () => done(true);
    probe.onerror = () => done(false);
    probe.src = `${ARTWORK}Moza/hbp-handbrake.png?check=${Date.now()}`;
  });
}

function read(): Record<string, string> {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); }
  catch { return {}; }
}

export const pictures = $state<Record<string, string>>(read());
export const official = $state<Record<string, string>>({});

/** CDN pictures that did not load. */
export const unavailable = $state<Record<string, boolean>>({});

/** The maker's own artwork for a device, if there is any. */
export function oemPicture(name: string): string | undefined {
  return official[name] ?? (unavailable[name] ? undefined : cdnPicture(name) || undefined);
}

const asked = new Set<string>();
let waiting: string[] = [];

/** Asks Pit House once per device name, gathering the names of one render. */
export function findPicture(name: string) {
  if (!name || asked.has(name) || /^(Logitech|Thrustmaster) /.test(name)) return;
  asked.add(name);
  if (!waiting.length) {
    queueMicrotask(async () => {
      const names = waiting;
      waiting = [];
      try { Object.assign(official, await invoke<Record<string, string>>("get_device_pictures", { names })); }
      catch { /* The drawing stays. */ }
    });
  }
  waiting.push(name);
}

/** Shrinks the photo to card size before keeping it. */
export async function setPicture(name: string, file: File) {
  const image = await createImageBitmap(file);
  const scale = Math.min(1, 400 / image.width, 280 / image.height);
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(image.width * scale));
  canvas.height = Math.max(1, Math.round(image.height * scale));
  canvas.getContext("2d")!.drawImage(image, 0, 0, canvas.width, canvas.height);
  image.close();
  const next = { ...pictures, [name]: canvas.toDataURL("image/webp", 0.9) };
  localStorage.setItem(KEY, JSON.stringify(next));
  pictures[name] = next[name];
}

export function clearPicture(name: string) {
  delete pictures[name];
  localStorage.setItem(KEY, JSON.stringify(pictures));
}

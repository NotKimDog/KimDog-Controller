// Device pictures: the user's own photo, or the one from their Pit House install.
import { invoke } from "@tauri-apps/api/core";
import { ART } from "./cdn";
const KEY = "devicePictures";
const ARTWORK = `${ART}devices/`;
/** Asked directly, to see whether the CDN itself answers. */
const LIVE = "https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/";

export const CREDIT = "Device pictures are the property of their makers (Moza Racing, Logitech, Thrustmaster, Cammus, Fanatec, Heusinkveld, Simagic, Simsonn, VRS), who hold the copyright. " +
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

/** Makers whose gear is recognised only. A picture is used if the CDN has one. */
const OTHER_MAKERS = ["Ascher", "Asetek", "Cammus", "Conspit", "Cube Controls", "Gomez", "Hori", "VNM", "Fanatec", "FFBeast", "Heusinkveld", "Leo Bodnar", "Lite Star", "MMOS", "Oddor",
  "OpenFFBoard", "PXN", "SHH", "Simagic", "Simgrade", "SimJack", "Sim-Lab", "Simnet", "SimRuito", "Simsonn", "Simtrecs",
  "Simucube", "SimXperience", "Turtle Beach", "VRS"];

/** The maker to letter on the drawing when there is no picture. */
export function makerMark(name: string): string | undefined {
  return OTHER_MAKERS.find((maker) => name.startsWith(`${maker} `));
}

/** Where the CDN keeps a picture of a MOZA device, for PCs without Pit House. */
export function cdnPicture(name: string) {
  if (name.startsWith("Logitech ")) {
    const match = LOGITECH.find(([pattern]) => pattern.test(name));
    if (match) return `${ARTWORK}Logitech/${match[1]}.webp`;
    // Keyboards, mice and the rest are filed under their own names.
    const file = name.slice(9).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
    return `${ARTWORK}Logitech/${file}.png`;
  }
  if (name.startsWith("Thrustmaster ")) {
    const file = THRUSTMASTER.find(([pattern]) => pattern.test(name))?.[1];
    return file ? `${ARTWORK}Thrustmaster/${file}.png` : "";
  }
  const other = makerMark(name);
  if (other) {
    const file = name.slice(other.length + 1).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
    return `${ARTWORK}${other.replace(/ /g, "-")}/${file}.png`;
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
    probe.src = `${LIVE}Moza/hbp-handbrake.png?check=${Date.now()}`;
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

/** Whether there is a photo to show, the maker's or the user's own. */
export function hasPicture(name: string) {
  return !!(oemPicture(name) ?? pictures[name]);
}

const asked = new Set<string>();
let waiting: string[] = [];

/** Asks Pit House once per device name, gathering the names of one render. */
export function findPicture(name: string) {
  if (!name || asked.has(name) || /^(Logitech|Thrustmaster) /.test(name) || makerMark(name)) return;
  asked.add(name);
  if (!waiting.length) {
    queueMicrotask(async () => {
      const names = waiting;
      waiting = [];
      try {
        const found = await invoke<Record<string, { picture: string; sharp: string | null }>>("get_device_pictures", { names });
        for (const [device, { picture, sharp }] of Object.entries(found)) {
          official[device] = picture;
          void (sharp ? sharpen(picture, sharp) : larger(picture, cdnPicture(device)))
            .then((better) => (official[device] = better)).catch(() => {});
        }
      }
      catch { /* The drawing stays. */ }
    });
  }
  waiting.push(name);
}

async function load(source: string) {
  const image = new Image();
  image.src = source;
  await image.decode();
  return image;
}

/** The CDN's enlarged copy of the same picture, where Pit House only has a small one. */
async function larger(picture: string, url: string) {
  const [small, copy] = await Promise.all([load(picture), load(url)]);
  const sameShape = Math.abs(copy.naturalWidth / copy.naturalHeight - small.naturalWidth / small.naturalHeight) < 0.01;
  return sameShape && copy.naturalWidth > small.naturalWidth ? url : picture;
}

/** The part of a picture that is not empty border. */
function drawn(image: HTMLImageElement) {
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d", { willReadFrequently: true })!;
  context.drawImage(image, 0, 0);
  const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
  let left = canvas.width, top = canvas.height, right = 0, bottom = 0;
  for (let at = 3, pixel = 0; at < data.length; at += 4, pixel++) {
    if (data[at] <= 12) continue;
    const x = pixel % canvas.width, y = (pixel / canvas.width) | 0;
    left = Math.min(left, x); right = Math.max(right, x + 1);
    top = Math.min(top, y); bottom = Math.max(bottom, y + 1);
  }
  if (right <= left) throw new Error("empty picture");
  return { x: left, y: top, width: right - left, height: bottom - top };
}

/**
 * Redraws a card picture from a larger one of the same shot. The border and the
 * size of the device within it stay as they were, so nothing moves on screen.
 */
async function sharpen(picture: string, sharp: string) {
  const [small, large] = await Promise.all([load(picture), load(sharp)]);
  const into = drawn(small), from = drawn(large);
  // Never enlarged past what the large picture really holds.
  const scale = Math.min(3, Math.max(1, from.width / into.width, from.height / into.height));
  const fit = Math.min((into.width * scale) / from.width, (into.height * scale) / from.height);
  const width = from.width * fit, height = from.height * fit;
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(small.naturalWidth * scale);
  canvas.height = Math.round(small.naturalHeight * scale);
  const context = canvas.getContext("2d")!;
  context.imageSmoothingQuality = "high";
  context.drawImage(large, from.x, from.y, from.width, from.height,
    (into.x + into.width / 2) * scale - width / 2, (into.y + into.height / 2) * scale - height / 2, width, height);
  return canvas.toDataURL("image/webp", 0.95);
}

/** Shrinks the photo to a sharp card size before keeping it. */
export async function setPicture(name: string, file: File) {
  const image = await createImageBitmap(file);
  const scale = Math.min(1, 1000 / image.width, 700 / image.height);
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

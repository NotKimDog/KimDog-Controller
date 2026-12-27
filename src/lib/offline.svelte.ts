// Watches whether KimDog's server can be reached, and catches up when it can again.
import { invoke } from "@tauri-apps/api/core";
import { images, keepListedArt } from "./artwork";
import { GAME_ART, keepPictures } from "./cdn";
import { cdnArt, cdnPicture, unavailable } from "./pictures.svelte";

const PROBE = "https://cdn.kimdog-logistics.com/KimDog_Controller/releases/latest.json";

const LIST_ART = "https://cdn.kimdog-logistics.com/KimDog_Controller/data/game-artwork.json";

export const net = $state({ online: true });

async function reachable() {
  try {
    // Any answer at all means the server was reached.
    await fetch(PROBE, { method: "HEAD", cache: "no-store", signal: AbortSignal.timeout(6000) });
    return true;
  } catch { return false; }
}

/** Saves the game covers and the pictures of what is plugged in. */
async function save() {
  // New games and their covers, listed on the CDN between releases.
  await invoke("update_game_list").catch(() => {});
  await fetch(LIST_ART, { cache: "no-store", signal: AbortSignal.timeout(8000) })
    .then(async (response) => { if (response.ok) keepListedArt(await response.text()); })
    .catch(() => {});
  const games = Object.values(images).map((image) => GAME_ART + image.file);
  const devices = await invoke<{ name: string; connected: boolean }[]>("list_devices").catch(() => []);
  const rig = devices.filter((device) => device.connected).flatMap(({ name }) => {
    const large = cdnArt(name);
    return [cdnPicture(name), large?.picture, large?.numbers].filter((url): url is string => !!url);
  });
  await keepPictures([...new Set([...rig, ...games])]);
}

let saved = false;
async function check() {
  const online = await reachable();
  // Anything that failed while cut off gets another try.
  if (online && !net.online) for (const name of Object.keys(unavailable)) delete unavailable[name];
  if (online && (!saved || !net.online)) { saved = true; void save(); }
  net.online = online;
}

/** Starts watching; the returned function stops it. */
export function watchConnection() {
  void check();
  const timer = window.setInterval(check, 30_000);
  for (const event of ["online", "offline"]) window.addEventListener(event, check);
  return () => {
    window.clearInterval(timer);
    for (const event of ["online", "offline"]) window.removeEventListener(event, check);
  };
}

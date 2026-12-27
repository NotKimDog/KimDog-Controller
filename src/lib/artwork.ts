import bundled from "./game-artwork.json";
import { GAME_ART as cdn } from "./cdn";

type Cover = { file: string; source: string };
const KEY = "gameArtwork";

/** Covers listed on the CDN, kept from the last time it was read. Plain file names only. */
function listed(): Record<string, Cover> {
  try {
    const entries = Object.entries(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, Cover>);
    return Object.fromEntries(entries.filter(([, cover]) => /^[\w.-]+$/.test(cover?.file ?? "")));
  } catch { return {}; }
}

export const images: Record<string, Cover> = { ...bundled, ...listed() };

export function keepListedArt(json: string) {
  localStorage.setItem(KEY, json);
  Object.assign(images, listed());
}

const normalise = (name: string) => name.toLowerCase().replace(/[^a-z0-9]/g, "");
const byName = new Map(Object.entries(images).map(([title, image]) => [normalise(title), image]));

/** Cover art candidates for a game, best first. Empty when none is known. */
export function gameArt(name: string): string[] {
  const image = byName.get(normalise(name));
  return [image?.file ? cdn + image.file : undefined, image?.source].filter(
    (url): url is string => !!url,
  );
}

/** onerror handler: try the next candidate, then hide the broken image. */
export function nextArt(event: Event, urls: string[]) {
  const image = event.currentTarget as HTMLImageElement;
  const next = urls[urls.indexOf(image.src) + 1];
  if (next) image.src = next;
  else image.hidden = true;
}

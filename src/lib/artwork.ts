import artwork from "./game-artwork.json";

const images: Record<string, { file?: string; source?: string }> = artwork;
const cdn = "https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/games/";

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

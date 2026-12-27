// Pictures from the CDN go through the app, which keeps a copy on this PC.
import { convertFileSrc } from "@tauri-apps/api/core";

export const ART = convertFileSrc("", "art");
export const GAME_ART = `${ART}games/`;

/** Loads pictures one at a time so that they are saved before they are needed. */
export async function keepPictures(urls: string[]) {
  for (const url of urls) {
    await new Promise<void>((done) => {
      const image = new Image();
      image.onload = image.onerror = () => done();
      image.src = url;
    });
  }
}

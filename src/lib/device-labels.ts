// What a device is called, shared by the bottom cards and the page it opens.
import { makerMark } from "./pictures.svelte";

/** Gear from a maker KimDog knows goes first. */
export const branded = (name: string) => /^(MOZA|Logitech|Thrustmaster) /.test(name) || !!makerMark(name);

// From anyone else, such as a home-made device, the name says what it is, or it is only an accessory.
const SAYS: [string, RegExp][] = [
  ["handbrake", /hand[ _-]?brake/i], ["pedals", /pedal/i], ["shifter", /shifter|h[ _-]pattern/i], ["stalks", /stalk/i],
  ["wheelbase", /wheel[ _-]?base|\bbase\b/i], ["wheel", /wheel|\brim\b/i],
];
export const told = (name: string) => SAYS.find(([, words]) => words.test(name))?.[0];
export const clear = (device: { name: string }) => branded(device.name) || !!told(device.name);

export const TITLES: Record<string, string> = {
  wheelbase: "Base", wheel: "Wheel", pedals: "Pedals", shifter: "Shifter", handbrake: "Handbrake", stalks: "Stalks",
};

/** The order gear is listed in everywhere; anything else follows. */
export const ORDER = ["wheelbase", "wheel", "pedals", "shifter", "handbrake", "stalks"];
export const rank = (kind: string) => (ORDER.indexOf(kind) + ORDER.length) % (ORDER.length + 1);

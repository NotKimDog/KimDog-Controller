// Starred items, and the one order every list in the app uses:
// favourites first, then alphabetical.
import { invoke } from "@tauri-apps/api/core";

const KEY = "favourites";

function load(): Record<string, string[]> {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); }
  catch { return {}; }
}

const starred = $state<Record<string, string[]>>(load());

// Follow game runs in the backend, so it needs to know the starred presets.
const share = () => void invoke("set_favourite_presets", { names: starred.presets ?? [] }).catch(() => {});
share();

export const byName = (left: string, right: string) =>
  left.trim().localeCompare(right.trim(), undefined, { numeric: true, sensitivity: "base" });

export const isFavourite = (list: string, name: string) => starred[list]?.includes(name.trim()) ?? false;

export function toggleFavourite(list: string, name: string) {
  const value = name.trim();
  const names = starred[list] ?? [];
  starred[list] = names.includes(value) ? names.filter((other) => other !== value) : [...names, value];
  localStorage.setItem(KEY, JSON.stringify(starred));
  if (list === "presets") share();
}

export function ordered<T>(list: string, items: readonly T[], name: (item: T) => string): T[] {
  return [...items].sort((left, right) =>
    Number(isFavourite(list, name(right))) - Number(isFavourite(list, name(left))) || byName(name(left), name(right)));
}

// MOZA devices store settings of their own. Other makes are set up through
// KimDog, so their pages leave the MOZA parts out.
import { onMount } from "svelte";
import { invoke } from "@tauri-apps/api/core";
import { keep, recall } from "./page-cache";
import { every } from "./ui.svelte";

export type Plugged = { id: string; kind: string; name: string; manufacturer: string; connected: boolean };

/** What is plugged in, for a page that changes with the make. Empty until read. */
export function plugged() {
  let found = $state(recall<Plugged[]>("plugged") ?? null);
  const read = () => invoke<Plugged[]>("list_devices").then((next) => { found = next; keep("plugged", next); }).catch(() => {});
  onMount(() => {
    void read();
    return every(2000, read);
  });
  return () => found;
}

/** False once it is known that no MOZA device of this kind is plugged in. */
export const hasMoza = (devices: Plugged[] | null, kind: string) =>
  !devices || devices.some((device) => device.kind === kind && device.manufacturer === "MOZA" && device.connected);

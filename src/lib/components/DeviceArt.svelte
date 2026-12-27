<script module lang="ts">
  /** When each device was unplugged and, once it is, when it came back. */
  const changes = new Map<string, { left: number; back: number }>();
  /** How long the spinner shows after a device is unplugged or plugged back in. */
  const SETTLE = 1500;
</script>

<script lang="ts">
  // A photo of the device where there is one, greyed out while it is unplugged.
  // A spinner covers the moment it goes or comes back.
  import { pictures, official, unavailable, oemPicture, findPicture } from "../pictures.svelte";
  import Spinner from "./Spinner.svelte";
  import type { Snippet } from "svelte";
  // `fallback` is drawn when there is no picture, instead of the words.
  let { name = "", away = false, fallback }: { kind: string; name?: string; away?: boolean; fallback?: Snippet } = $props();
  // The maker's artwork wins; a user's own photo only fills a gap.
  const oem = $derived(oemPicture(name));
  const photo = $derived(oem ?? pictures[name]);
  let settling = $state(false);
  $effect(() => findPicture(name));

  $effect(() => {
    const device = name;
    const gone = away;
    settling = false;
    let change = changes.get(device);
    if (gone) {
      if (!change || change.back) changes.set(device, change = { left: Date.now(), back: 0 });
    } else if (change) {
      change.back ||= Date.now();
    } else return;
    // Timed from the change itself, so changing page does not start it again.
    const wait = (gone ? change.left : change.back) + SETTLE - Date.now();
    if (wait <= 0) return;
    settling = true;
    const timer = window.setTimeout(() => (settling = false), wait);
    return () => window.clearTimeout(timer);
  });
</script>

{#if settling}
<div class="state"><Spinner size={28} /></div>
{:else if photo}
<img src={photo} class:away class:padded={photo === oem && name.startsWith("MOZA ")} alt="" onerror={() => { if (photo === oem && !official[name]) unavailable[name] = true; }} />
{:else if name}
<div class="state" class:away>{#if fallback}{@render fallback()}{:else}No image available{/if}</div>
{/if}

<style>
  img { display: block; width: 100%; height: 100%; object-fit: contain; border-radius: var(--radius-sm); }
  .state { display: grid; place-items: center; width: 100%; height: 100%; text-align: center; font-size: 12px; color: var(--kmd-muted); }
  .away { opacity: 0.35; filter: grayscale(1); }
  /* Moza's square pictures carry a wide empty border. */
  .padded { transform: scale(1.3); }
</style>

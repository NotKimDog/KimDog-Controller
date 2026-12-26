<script lang="ts">
  // A photo of the device where there is one, otherwise original line artwork.
  import { pictures, official, unavailable, oemPicture, findPicture } from "../pictures.svelte";
  let { kind, name = "" }: { kind: string; name?: string } = $props();
  const id = $props.id();
  // The maker's artwork wins; a user's own photo only fills a gap.
  const oem = $derived(oemPicture(name));
  const photo = $derived(oem ?? pictures[name]);
  $effect(() => findPicture(name));
</script>

{#if photo}
<img src={photo} class:padded={photo === oem && name.startsWith("MOZA ")} alt="" onerror={() => { if (photo === oem && !official[name]) unavailable[name] = true; }} />
{:else}
<svg viewBox="0 0 160 110" aria-hidden="true">
  <defs>
    <linearGradient id="{id}-metal" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#4a5166" />
      <stop offset="0.45" stop-color="#242836" />
      <stop offset="1" stop-color="#12141c" />
    </linearGradient>
    <linearGradient id="{id}-ember" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#c4a5fd" />
      <stop offset="1" stop-color="#6d28d9" />
    </linearGradient>
  </defs>
  <ellipse cx="80" cy="101" rx="56" ry="5" fill="#000" opacity="0.5" />
  <g fill="url(#{id}-metal)" stroke="#69728c" stroke-width="1" stroke-linejoin="round">
    {#if kind === "wheelbase"}
      <path d="M46 30h76a10 10 0 0 1 10 10v38a10 10 0 0 1-10 10H46z" />
      <path d="M58 88l-4 10h70l-4-10" />
      <circle cx="48" cy="59" r="31" />
      <circle cx="48" cy="59" r="20" fill="#0d0f15" />
      <circle cx="48" cy="59" r="9" fill="url(#{id}-ember)" stroke="none" />
      <path d="M92 40v38M100 40v38M108 40v38M116 40v38" fill="none" opacity="0.6" />
    {:else if kind === "wheel"}
      <path d="M46 14h68c16 6 26 24 24 46-2 22-12 36-24 36l-10-18H56L46 96c-12 0-22-14-24-36C20 38 30 20 46 14z" />
      <path d="M50 27h60c10 5 15 14 15 27l-20 10H55L35 54c0-13 5-22 15-27z" fill="#0d0f15" />
      <rect x="62" y="34" width="36" height="22" rx="5" />
      <path d="M60 20h40" fill="none" stroke="url(#{id}-ember)" stroke-width="4" stroke-linecap="round" stroke-dasharray="3 5" />
    {:else if kind === "pedals"}
      <path d="M18 84h124l8 14H10z" />
      {#each [30, 68, 106] as x, index}
        <path d="M{x + 8} 84l4-24h4l4 24" />
        <rect {x} y={index === 1 ? 20 : 28} width="26" height={index === 1 ? 46 : 38} rx="6" />
        <path d="M{x + 6} {index === 1 ? 30 : 38}h14M{x + 6} {index === 1 ? 38 : 46}h14M{x + 6} {index === 1 ? 46 : 54}h14" fill="none" stroke={index === 1 ? `url(#${id}-ember)` : "#69728c"} stroke-width="2.5" stroke-linecap="round" />
      {/each}
    {:else if kind === "stalks"}
      <rect x="62" y="34" width="36" height="52" rx="12" />
      <circle cx="80" cy="60" r="11" fill="#0d0f15" />
      <path d="M62 46L16 30a7 7 0 0 0-5 13l51 19zM98 46l46-16a7 7 0 0 1 5 13L98 62z" />
      <path d="M20 31l-4 12M140 31l4 12" fill="none" stroke="url(#{id}-ember)" stroke-width="5" stroke-linecap="round" />
    {:else if kind === "shifter" && name === "Shift Knob"}
      <!-- A truck gear knob: splitter on the front, range switch on the side. -->
      <path d="M70 80h20l5 18H65z" />
      <path d="M52 30c0-16 12-22 28-22s28 6 28 22l-7 40c-2 8-10 12-21 12s-19-4-21-12z" />
      <ellipse cx="80" cy="25" rx="20" ry="11" fill="#0d0f15" />
      <path d="M70 21v8M80 21v8M90 21v8M70 25h20" fill="none" stroke="url(#{id}-ember)" stroke-width="1.6" />
      <rect x="71" y="44" width="18" height="22" rx="6" fill="#0d0f15" />
      <rect x="74" y="47" width="12" height="8" rx="3" fill="url(#{id}-ember)" stroke="none" />
      <path d="M104 34l9 3v20l-12 3z" />
    {:else if kind === "shifter"}
      <path d="M48 66h64l8 32H40z" />
      <path d="M76 66l2-38h6l2 38" />
      <circle cx="81" cy="22" r="14" />
      <path d="M75 19h12M75 25h12M81 19v6" fill="none" stroke="url(#{id}-ember)" stroke-width="2" />
      <path d="M62 82h38M70 74v16M81 74v16M92 74v16" fill="none" opacity="0.7" />
    {:else if kind === "handbrake"}
      <path d="M38 78h84l8 20H30z" />
      <path d="M66 80L98 18l10 5-28 60z" />
      <path d="M95 24l8-17c3-4 13 1 11 5l-8 17z" fill="url(#{id}-ember)" stroke="none" />
      <circle cx="72" cy="80" r="8" />
    {:else}
      <rect x="34" y="28" width="92" height="62" rx="14" />
      <circle cx="62" cy="59" r="13" fill="#0d0f15" />
      <circle cx="100" cy="51" r="5" fill="url(#{id}-ember)" stroke="none" />
      <circle cx="100" cy="68" r="5" />
    {/if}
  </g>
</svg>
{/if}

<style>
  svg, img { display: block; width: 100%; height: 100%; }
  img { object-fit: contain; border-radius: var(--radius-sm); }
  /* Moza's square pictures carry a wide empty border. */
  .padded { transform: scale(1.3); }
</style>

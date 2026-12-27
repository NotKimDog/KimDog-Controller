<script lang="ts">
  // Details of things that are not rig gear: a tablet, a phone, a keyboard or a mouse.
  import DeviceHeader from "./DeviceHeader.svelte";
  import DeviceArt from "./DeviceArt.svelte";
  import Battery from "./Battery.svelte";
  import { privacy } from "../privacy.svelte";

  type Row = [string, string | null | undefined];
  // `art` is the name the maker's picture is filed under, where there may be one.
  let { title, name, connected, maker, icon, art = "", battery = null, groups, onBack }: {
    title: string; name: string; connected: boolean; maker: string; icon: string; art?: string;
    // Drawn at the top of the Power panel.
    battery?: { level: number; charging: boolean } | null;
    groups: [string, Row[]][]; onBack: () => void;
  } = $props();

  // Rows with nothing to say are left out, and so is a panel with no rows.
  const shown = $derived(groups
    .map(([heading, rows]) => [heading, rows.filter((row): row is [string, string] => !!row[1])] as const)
    .filter(([, rows]) => rows.length));
  let copied = $state(false);
  let error = $state("");

  async function copy() {
    const text = shown.flatMap(([, rows]) => rows.map(([label, value]) => `${label}: ${value}`)).join("\n");
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      window.setTimeout(() => copied = false, 2000);
    } catch { error = "Could not copy to the clipboard."; }
  }
</script>

<div class="details">
  <DeviceHeader {title} device={{ name, kind: "other", connected }}>
    {#snippet info()}<span>{maker}</span>{/snippet}
    {#snippet actions()}
      <button onclick={onBack}>← All Devices</button>
      <button onclick={copy}>{copied ? "Copied" : "Copy Details"}</button>
    {/snippet}
  </DeviceHeader>

  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}

  <div class="groups">
    <section class="panel picture" aria-hidden="true">
      {#snippet drawing()}<svg viewBox="0 0 24 24"><path d={icon} /></svg>{/snippet}
      {#if art}<DeviceArt kind="other" name={art} fallback={drawing} />{:else}{@render drawing()}{/if}
    </section>
    {#each shown as [heading, rows] (heading)}
      <section class="panel">
        <h2>{heading}</h2>
        {#if heading === "Power" && battery}<Battery large level={battery.level} charging={battery.charging} />{/if}
        <dl>{#each rows as [label, value] (label)}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}</dl>
      </section>
    {/each}
  </div>
</div>

<style>
  .details { display: flex; flex-direction: column; gap: 10px; animation: details-in 0.35s cubic-bezier(0.2, 0.7, 0.2, 1) backwards; }
  @keyframes details-in { from { opacity: 0; transform: translateX(28px); } }
  .groups { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr)); gap: 10px; }
  .panel { min-width: 0; margin: 0; padding: 14px 16px; border: 1px solid transparent; border-radius: 6px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); box-shadow: none; }
  .picture { position: relative; display: grid; place-items: center; min-height: 190px; }
  /* Placed against the panel, so a large picture can never stretch the row. */
  .picture > :global(img), .picture > :global(.state) { position: absolute; inset: 14px; width: calc(100% - 28px); height: calc(100% - 28px); }
  .picture svg { width: 120px; height: 120px; fill: color-mix(in srgb, var(--kmd-glow) 18%, transparent); stroke: var(--kmd-accent); stroke-width: 1.2; stroke-linecap: round; stroke-linejoin: round; filter: drop-shadow(0 0 14px var(--kmd-glow)); }
  h2 { margin: 0 0 12px; padding-bottom: 10px; border-bottom: 1px solid var(--kmd-stroke); font-size: 15px; }
  dl { margin: 0; display: grid; gap: 9px; }
  dl div { display: flex; justify-content: space-between; gap: 14px; font-size: 13px; }
  dt { color: var(--kmd-muted); }
  dd { margin: 0; text-align: end; overflow-wrap: anywhere; user-select: text; }
  .error { color: var(--kmd-warning); }
</style>

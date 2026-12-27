<script lang="ts">
  // Who made this copy, which version it is, and where to go for more.
  import { open } from "@tauri-apps/plugin-shell";
  import { CREDIT } from "../pictures.svelte";
  import Icon from "./Icon.svelte";

  let { version, platform, onUpdates }: { version: string; platform: string; onUpdates: () => void } = $props();

  const links = [
    { title: "Website", hint: "Downloads and your account", icon: "cloud", url: "https://kimdog-logistics.com/controller" },
    { title: "Help and support", hint: "Ask when something is not right", icon: "help", url: "https://kimdog-logistics.com/support" },
    { title: "GitHub", hint: "Releases and source code", icon: "", url: "https://github.com/NotKimDog/KimDog-Controller" },
  ];
  let error = $state("");

  async function visit(url: string) {
    error = "";
    try { await open(url); }
    catch (reason) { error = String(reason); }
  }
</script>

<section class="card hero">
  <img src="/kimdog.png" alt="" />
  <div class="name">
    <h2>KimDog Controller</h2>
    <p>Made by <strong>KimDog Studios</strong></p>
    <div class="chips"><span>Version {version}</span><span>{platform}</span></div>
  </div>
  <button class="primary" type="button" onclick={onUpdates}><Icon name="refresh" size={16} /> Updates and what's new</button>
</section>

<div class="links">
  {#each links as link (link.title)}
    <button type="button" onclick={() => visit(link.url)}>
      <span class="mark">{#if link.icon}<Icon name={link.icon} size={20} />{:else}<img src="/github-mark.png" alt="" />{/if}</span>
      <span class="words"><b>{link.title}</b><small>{link.hint}</small></span>
    </button>
  {/each}
</div>
{#if error}<p class="error" role="alert">{error}</p>{/if}

<p class="legal">{CREDIT}</p>

<style>
  .hero { display: flex; align-items: center; flex-wrap: wrap; gap: 22px; padding: 28px; background: linear-gradient(135deg, color-mix(in srgb, var(--kmd-glow) 24%, transparent), transparent 65%), var(--kmd-surface); }
  .hero > img { width: 88px; height: 88px; object-fit: contain; filter: drop-shadow(0 8px 22px color-mix(in srgb, var(--kmd-glow) 55%, transparent)); }
  .name { display: grid; gap: 6px; flex: 1; min-width: 200px; }
  h2 { margin: 0; font-size: 26px; }
  p { margin: 0; color: var(--kmd-muted); }
  strong { color: var(--kmd-text); }
  .chips { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 4px; }
  .chips span { padding: 3px 11px; border: 1px solid var(--kmd-accent); border-radius: 99px; background: var(--kmd-accent-subtle); font-size: 12px; }
  .hero button { display: inline-flex; align-items: center; gap: 8px; }
  .links { display: grid; grid-template-columns: repeat(auto-fit, minmax(230px, 1fr)); gap: 14px; }
  .links button { display: flex; align-items: center; gap: 14px; padding: 16px; text-align: left; background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); }
  .links button:hover { border-color: var(--kmd-accent); }
  .mark { display: grid; place-items: center; flex: none; width: 42px; height: 42px; border-radius: 12px; background: var(--kmd-accent-subtle); color: var(--kmd-accent); }
  .mark img { width: 20px; height: 20px; }
  :global([data-theme="light"]) .mark img { filter: invert(1); }
  .words { display: grid; gap: 3px; }
  small { color: var(--kmd-muted); font-weight: 400; }
  .legal { padding: 0 4px; font-size: 11.5px; line-height: 1.6; }
  .error { color: var(--kmd-warning); }
</style>

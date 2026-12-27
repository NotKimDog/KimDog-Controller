<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";
  import { installedMessage } from "../telemetry-setup";

  type Integration = {
    id: string; name: string; notes: string;
    setup_mode: "automatic" | "built_in" | "guided"; setup_steps: string[];
  };
  type Result = { ok: boolean; text: string };

  // One game's way to live telemetry. `others` is every installed game KimDog
  // can set up by itself, for doing them all at once.
  let { game, folder, others, windows, isRunning, onDone, onCheck }: {
    game: Integration;
    folder: string;
    others: { game: Integration; folder: string; running: boolean }[];
    windows: boolean;
    isRunning: boolean;
    onDone: () => void;
    onCheck: () => void;
  } = $props();

  const MODES = { automatic: "One-Click Setup", built_in: "Nothing to set up", guided: "Set up in the game" };
  const automatic = $derived(windows && game.setup_mode === "automatic");
  // Only some installers need telling where the game is.
  const needsFolder = $derived(!/^(dirt-|fs)|^ea-sports-wrc$/.test(game.id));
  let directory = $state("");
  $effect(() => { directory = folder; });
  let busy = $state(false);
  let result = $state<Result | null>(null);
  let all = $state<{ name: string; ok: boolean; text: string }[]>([]);
  let confirm: HTMLDialogElement;

  async function setUp(target: Integration, where: string): Promise<Result> {
    try {
      const destination = await invoke<string>("install_game_telemetry", { game: target.id, directory: where.trim() || null });
      return { ok: true, text: installedMessage(target.id, destination) };
    } catch (reason) {
      return { ok: false, text: String(reason) };
    }
  }

  async function install(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    result = await setUp(game, directory);
    if (result.ok) onDone();
    busy = false;
  }

  async function installAll() {
    confirm.close();
    if (busy) return;
    busy = true;
    all = [];
    for (const other of [...others]) {
      const done = other.running ? { ok: false, text: "Skipped: close the game first." } : await setUp(other.game, other.folder);
      all.push({ name: other.game.name.trim(), ...done });
    }
    onDone();
    busy = false;
  }
</script>

<ol class="steps">
  <li>
    <header><h3>Set Up Telemetry</h3><em>{MODES[game.setup_mode]}</em></header>
    <p>{game.notes}.</p>
    {#if automatic}
      <form onsubmit={install}>
        {#if needsFolder}
          <label>Game Installation Folder <input type={privacy.enabled ? "password" : "text"} autocomplete="off" bind:value={directory} required /></label>
        {/if}
        <button class="primary" aria-busy={busy} disabled={busy || isRunning}>
          {busy ? "Configuring…" : game.id === "beamng-drive" ? "Install Telemetry Add-on" : "Set Up Automatically"}
        </button>
        {#if isRunning}<p>Close the game to change its telemetry setup.</p>{/if}
      </form>
    {/if}
    {#if result}<p class={result.ok ? "ok" : "bad"} role="status">{privacy.text(result.text)}</p>{/if}
    {#if automatic}
      <details><summary>What it does, or how to do it by hand</summary><ul>{#each game.setup_steps as step}<li>{step}</li>{/each}</ul></details>
    {:else}
      <ul>{#each game.setup_steps as step}<li>{step}</li>{/each}</ul>
    {/if}
  </li>
  <li>
    <header><h3>Start Driving</h3></header>
    <p>Press Play, then go into a driving session. Menus usually send nothing.</p>
  </li>
  <li>
    <header><h3>Check It Is Live</h3></header>
    <p>Your revs, gear and speed show under Telemetry support while you drive.</p>
    <button type="button" onclick={onCheck}>Open Telemetry Support</button>
  </li>
</ol>

{#if windows && others.length > 1}
  <div class="all">
    <p>Set up every installed game that can be done in one click.</p>
    <button type="button" disabled={busy} onclick={() => confirm.showModal()}>Set Up All ({others.length})</button>
  </div>
{/if}
{#each all as entry (entry.name)}
  <p class={entry.ok ? "ok" : "bad"} role="status"><strong>{entry.name}:</strong> {privacy.text(entry.text)}</p>
{/each}

<dialog bind:this={confirm} aria-labelledby="all-title">
  <h2 id="all-title">Set up {others.length} games?</h2>
  <p>This adds or changes telemetry files for:</p>
  <ul>{#each others as other (other.game.id)}<li>{other.game.name.trim()}</li>{/each}</ul>
  {#if others.some((other) => other.game.id === "carx-drift-racing-online")}
    <p>CarX downloads and installs the KiNO, KSL and ErinsMod mod loader into the game.</p>
  {/if}
  <p>Running games are skipped.</p>
  <div class="actions">
    <button type="button" onclick={() => confirm.close()}>Cancel</button>
    <button type="button" class="primary" onclick={installAll}>Set Up All</button>
  </div>
</dialog>

<style>
  p { margin: 0; color: var(--kmd-muted); }
  .steps { display: grid; gap: 10px; margin: 0; padding: 0; list-style: none; counter-reset: step; }
  .steps > li { position: relative; display: flex; flex-direction: column; align-items: flex-start; gap: 9px; padding: 14px 16px 14px 58px; border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); counter-increment: step; }
  .steps > li::before { content: counter(step); position: absolute; left: 16px; top: 14px; display: grid; place-items: center; width: 28px; height: 28px; border-radius: 50%; background: var(--kmd-accent-1); color: #fff; font-weight: 700; }
  header { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; min-height: 28px; }
  h3 { margin: 0; font-size: 14px; }
  em { padding: 2px 8px; border: 1px solid var(--kmd-accent); border-radius: 4px; color: var(--kmd-accent); font-size: 10.5px; font-style: normal; font-weight: 700; }
  form { display: grid; justify-items: start; align-self: stretch; gap: 9px; }
  label { display: grid; gap: 4px; justify-self: stretch; max-width: 640px; font-size: 13px; }
  .steps ul { margin: 0; padding-inline-start: 1.1rem; color: var(--kmd-muted); font-size: 13px; }
  details ul { margin-top: 8px; }
  summary { cursor: pointer; color: var(--kmd-muted); font-size: 12.5px; }
  .all { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; }
  .ok { color: var(--kmd-live); }
  .bad { color: var(--kmd-warning); }
  dialog { width: min(30rem, calc(100vw - 32px)); margin: auto; padding: 22px; border: 1px solid var(--kmd-stroke); border-radius: 12px; background: var(--panel); color: var(--kmd-text); }
  dialog::backdrop { background: #000a; }
  dialog p { margin-top: 10px; }
  .actions { display: flex; justify-content: flex-end; gap: 12px; margin-top: 16px; }
</style>

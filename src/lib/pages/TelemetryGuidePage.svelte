<script lang="ts">
  import Spinner from "../components/Spinner.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";
  import { installedMessage } from "../telemetry-setup";
  import Star from "../components/Star.svelte";
  import { ordered } from "../favourites.svelte";

  type Integration = {
    id: string; name: string; status: string; notes: string;
    setup_mode: "automatic" | "built_in" | "guided"; setup_steps: string[];
  };
  type Installed = { name: string; folder: string };
  type Result = { ok: boolean; text: string };

  let { windows }: { windows: boolean } = $props();

  let supported = $state<Integration[]>([]);
  let installed = $state<Installed[] | null>(null);
  let running = $state<string[]>([]);
  let results = $state<Record<string, Result>>({});
  let search = $state("");
  let showAll = $state(false);
  let busy = $state("");
  let error = $state("");
  let confirm: HTMLDialogElement;

  const modes = { automatic: "One click", built_in: "Nothing to set up", guided: "Set up in game" };
  const key = (name: string) => name.replace(/[®™]/g, "").trim().toLowerCase();
  const installs = $derived(new Map((installed ?? []).map((game) => [key(game.name), game])));
  const runningKeys = $derived(new Set(running.map(key)));
  const games = $derived(ordered("games", supported
    .filter((game) => game.status === "available" && key(game.name).includes(key(search)) && (showAll || installs.has(key(game.name)))),
    (game) => game.name));
  // Everything "Configure all" would change.
  const automatic = $derived(windows ? ordered("games", supported.filter((game) =>
    game.status === "available" && game.setup_mode === "automatic" && installs.has(key(game.name))), (game) => game.name) : []);

  onMount(() => {
    void invoke<{ supported_games: Integration[] }>("get_telemetry_status")
      .then((data) => supported = data.supported_games).catch((reason) => error = String(reason));
    void invoke<Installed[]>("scan_installed_games")
      .then((found) => installed = found).catch((reason) => { installed = []; error = String(reason); });
    const read = () => invoke<string[]>("get_running_games").then((names) => running = names).catch(() => {});
    void read();
    const timer = window.setInterval(read, 2000);
    return () => window.clearInterval(timer);
  });

  async function setUp(game: Integration) {
    if (runningKeys.has(key(game.name))) {
      results[game.id] = { ok: false, text: "Skipped: close the game first." };
      return;
    }
    try {
      const destination = await invoke<string>("install_game_telemetry", {
        game: game.id, directory: installs.get(key(game.name))?.folder || null,
      });
      results[game.id] = { ok: true, text: installedMessage(game.id, destination) };
    } catch (reason) {
      results[game.id] = { ok: false, text: String(reason) };
    }
  }

  async function configure(game: Integration) {
    if (busy) return;
    busy = game.id;
    await setUp(game);
    busy = "";
  }

  async function configureAll() {
    confirm.close();
    if (busy) return;
    for (const game of [...automatic]) {
      busy = game.id;
      await setUp(game);
    }
    busy = "";
  }

  const done = $derived(automatic.filter((game) => results[game.id]?.ok).length);
  const failed = $derived(automatic.filter((game) => results[game.id] && !results[game.id].ok).length);
</script>

<div class="page">
  <header>
    <div>
      <h1>Telemetry Guide</h1>
      <p>Get live revs, gear and speed out of each game.</p>
    </div>
    <button class="primary" aria-busy={!!busy} disabled={!!busy || !automatic.length} onclick={() => confirm.showModal()}>
      {busy ? "Configuring…" : `Configure all (${automatic.length})`}
    </button>
  </header>

  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if done || failed}<p role="status">{done} set up{failed ? `, ${failed} need attention` : ""}.</p>{/if}

  <div class="toolbar">
    <input type="search" aria-label="Find a game" placeholder="Search games" bind:value={search} />
    <label><input type="checkbox" bind:checked={showAll} /> Include games that are not installed</label>
  </div>

  {#if installed === null}
    <Spinner label="Looking for installed games…" />
  {:else if !games.length}
    <p>{search ? "No games match your search." : "No installed games with telemetry found."}</p>
  {:else}
    <ul>
      {#each games as game (game.id)}
        {@const here = installs.has(key(game.name))}
        {@const result = results[game.id]}
        <li>
          <div class="row">
            <Star list="games" name={game.name} />
            <div class="title">
              <strong>{game.name.trim()}</strong>
              <small>{game.notes}</small>
            </div>
            <span class="pill">{modes[game.setup_mode]}</span>
            {#if game.setup_mode === "automatic" && windows}
              <button disabled={!here || !!busy || runningKeys.has(key(game.name))} aria-busy={busy === game.id} onclick={() => configure(game)}>
                {busy === game.id ? "Configuring…" : !here ? "Not installed" : runningKeys.has(key(game.name)) ? "Close game first" : result?.ok ? "Run again" : "Configure"}
              </button>
            {/if}
          </div>
          {#if result}<p class={result.ok ? "ok" : "error"} role="status">{privacy.text(result.text)}</p>{/if}
          <details>
            <summary>Steps</summary>
            <ol>{#each game.setup_steps as step}<li>{step}</li>{/each}</ol>
          </details>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<dialog bind:this={confirm} aria-labelledby="confirm-title">
  <h2 id="confirm-title">Configure {automatic.length} {automatic.length === 1 ? "game" : "games"}?</h2>
  <p>This adds or changes telemetry files for:</p>
  <ul class="names">{#each automatic as game (game.id)}<li>{game.name.trim()}</li>{/each}</ul>
  {#if automatic.some((game) => game.id === "carx-drift-racing-online")}
    <p>CarX downloads and installs the KiNO, KSL and ErinsMod mod loader into the game.</p>
  {/if}
  <p>Running games are skipped.</p>
  <div class="actions">
    <button onclick={() => confirm.close()}>Cancel</button>
    <button class="primary" onclick={configureAll}>Configure all</button>
  </div>
</dialog>

<style>
  .page { max-width: 1100px; }
  header, .row, .toolbar, .actions { display: flex; align-items: center; gap: 12px; }
  header { justify-content: space-between; margin-bottom: 16px; }
  p, small, summary, ol { color: var(--kmd-muted); }
  .toolbar { flex-wrap: wrap; margin: 12px 0 16px; }
  label { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  ul { list-style: none; padding: 0; display: grid; gap: 10px; }
  ul > li { padding: 14px 18px; border: 1px solid var(--kmd-stroke); border-radius: var(--radius); background: var(--panel); }
  .title { flex: 1; min-width: 0; display: grid; gap: 3px; }
  small { font-size: 12px; }
  .row button { min-width: 140px; }
  details { margin-top: 8px; }
  summary { cursor: pointer; font-size: 12.5px; }
  ol { margin: 8px 0 0; padding-inline-start: 1.35rem; font-size: 13px; }
  li p { margin-top: 8px; font-size: 13px; }
  .ok { color: var(--kmd-live); }
  .error { color: var(--kmd-warning); }
  dialog { color: var(--kmd-text); background: var(--panel); padding: 22px; border: 1px solid var(--kmd-stroke); border-radius: 12px; width: min(30rem, calc(100vw - 32px)); margin: auto; }
  dialog::backdrop { background: #000a; }
  dialog p { margin-top: 10px; }
  .names { list-style: disc; display: block; padding-inline-start: 1.35rem; margin-top: 8px; }
  .names li { padding: 0; border: 0; background: none; }
  .actions { justify-content: flex-end; margin-top: 16px; }
</style>

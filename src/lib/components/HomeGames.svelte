<script lang="ts">
  // The top of Home: the game in front of you, then your installed games to start from.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { GAME_ART } from "../cdn";
  import { images } from "../artwork";
  import { ordered } from "../favourites.svelte";
  import { privacy } from "../privacy.svelte";
  import { every } from "../ui.svelte";
  import { loadTelemetryUnits, usesMiles } from "../telemetry-units";
  import { KM_PER_MILE } from "../units.svelte";
  import type { GameKeys } from "../keys";

  type Installed = { name: string; can_launch: boolean };
  type Drive = { started: number; ended: number; game: string; movingSeconds: number; distanceKm: number };
  const distanceUnits = loadTelemetryUnits();

  let { onNavigate }: { onNavigate: (page: string) => void } = $props();

  let installed = $state<Installed[] | null>(null);
  let running = $state<string[]>([]);
  let starting = $state("");
  let error = $state("");
  let drives = $state<Drive[] | null>(null);
  let truckGames = $state<GameKeys[]>([]);

  const key = (name: string) => name.replace(/[®™]/g, "").trim().toLowerCase();
  const runningKeys = $derived(new Set(running.map(key)));
  const games = $derived(ordered("games", installed ?? [], (game) => game.name));
  /** Real drives, newest first: a game opened and closed again is not one. */
  const driven = $derived([...(drives ?? [])].filter((drive) => drive.movingSeconds >= 60).sort((a, b) => b.ended - a.ended));
  // The game that is running, or else the one driven last.
  const featured = $derived(games.find((game) => runningKeys.has(key(game.name)))
    ?? driven.map((drive) => games.find((game) => key(game.name) === key(drive.game))).find(Boolean)
    ?? games[0] ?? null);

  function day(at: number) {
    const midnight = (time: number) => new Date(time).setHours(0, 0, 0, 0);
    const ago = Math.round((midnight(Date.now()) - midnight(at)) / 86_400_000);
    if (ago <= 0) return "today";
    if (ago === 1) return "yesterday";
    return new Date(at).toLocaleDateString(undefined, { day: "numeric", month: "short" });
  }

  /** One line about a game: the truck profile, then the last drive. */
  function about(name: string) {
    const parts: string[] = [];
    const truck = truckGames.find((game) => key(game.name) === key(name));
    const profile = truck?.profiles.find((item) => item.id === truck.profile);
    if (profile && !privacy.enabled) parts.push(...[profile.company, profile.truck].filter(Boolean));
    const drive = driven.find((item) => key(item.game) === key(name));
    if (drive && !runningKeys.has(key(name))) {
      const minutes = Math.round(drive.movingSeconds / 60);
      const miles = usesMiles(distanceUnits, name);
      parts.push(`Last played ${day(drive.ended)}`);
      parts.push(minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`);
      if (drive.distanceKm >= 1) parts.push(`${Math.round(miles ? drive.distanceKm / KM_PER_MILE : drive.distanceKm)} ${miles ? "mi" : "km"}`);
    }
    return parts.join(" · ");
  }
  const cover = (name: string) => images[name.trim()];

  /** Tries the next picture, then leaves the name to show by itself. */
  function fallback(event: Event, rest: string[]) {
    const image = event.currentTarget as HTMLImageElement;
    const tried = Number(image.dataset.tried ?? 0);
    if (rest[tried]) {
      image.dataset.tried = String(tried + 1);
      image.classList.add("wide");
      image.src = rest[tried];
    } else image.hidden = true;
  }

  async function play(game: Installed) {
    if (!game.can_launch || runningKeys.has(key(game.name))) { onNavigate("games"); return; }
    starting = game.name;
    error = "";
    try { await invoke("launch_installed_game", { game: game.name }); }
    catch (reason) { error = String(reason); }
    finally { window.setTimeout(() => starting = "", 4000); }
  }

  /** Turning the wheel over the row moves it sideways. */
  function sideways(event: WheelEvent) {
    const row = event.currentTarget as HTMLElement;
    // Some mice count in lines rather than pixels.
    const by = (event.deltaY || event.deltaX) * (event.deltaMode === 1 ? 40 : 1);
    const before = row.scrollLeft;
    row.scrollLeft += by;
    // At either end the page is left to scroll as usual.
    if (row.scrollLeft !== before) event.preventDefault();
  }

  onMount(() => {
    void invoke<Installed[]>("scan_installed_games").then((found) => installed = found).catch(() => installed = []);
    const read = () => invoke<string[]>("get_running_games").then((found) => running = found).catch(() => {});
    void read();
    void invoke<Drive[]>("get_drive_history").then((found) => drives = found).catch(() => drives = []);
    void invoke<GameKeys[]>("get_game_keys").then((found) => truckGames = found).catch(() => {});
    return every(2000, read);
  });
</script>

{#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}

<!-- Waits for the history, so the banner does not change under you. -->
{#if featured && drives}
  {@const line = about(featured.name)}
  {@const art = cover(featured.name)}
  {@const isRunning = runningKeys.has(key(featured.name))}
  <section class="banner" class:running={isRunning} aria-label="Featured Game">
    {#if art}
      {#key art.file}<img src={`${GAME_ART}hero/${art.file}`} alt="" onerror={(event) => fallback(event, [GAME_ART + art.file])} />{/key}
    {/if}
    <div class="words">
      <p>{isRunning ? "Running Now" : "Ready to Drive"}</p>
      <h2>{featured.name.trim()}</h2>
      {#if line}<span class="about">{line}</span>{/if}
      <div>
        {#if featured.can_launch}
          <button class="primary" disabled={isRunning || !!starting} onclick={() => play(featured)}>{isRunning ? "Running" : starting === featured.name ? "Launching…" : "▶ Play"}</button>
        {/if}
        <button onclick={() => onNavigate("games")}>All Games</button>
      </div>
    </div>
  </section>
{/if}

{#if installed === null || games.length}
  <h2 class="title">Play Now</h2>
  <ul class="shelf" onwheel={sideways}>
    {#if installed === null}
      {#each { length: 7 } as _, index (index)}<li class="waiting"></li>{/each}
    {/if}
    {#each games as game (game.name)}
      {@const art = cover(game.name)}
      {@const isRunning = runningKeys.has(key(game.name))}
      <li>
        <button class:running={isRunning} title={game.name.trim()} aria-label={`Play ${game.name.trim()}`} onclick={() => play(game)}>
          <span class="name">{game.name.trim()}</span>
          {#if art}
            {#key art.file}<img src={`${GAME_ART}tall/${art.file}`} alt="" loading="lazy" onerror={(event) => fallback(event, [GAME_ART + art.file])} />{/key}
          {/if}
          <span class="go">{isRunning ? "Running" : starting === game.name ? "Launching…" : game.can_launch ? "▶ Play" : "Open"}</span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .error { color: var(--kmd-warning); margin-bottom: 10px; }
  .banner { position: relative; display: flex; align-items: flex-end; flex: 1; min-height: 160px; margin-top: 12px; padding: 24px 28px; overflow: hidden; border: 1px solid transparent; border-radius: 6px; background: linear-gradient(128deg, var(--kmd-navigation), var(--kmd-raised)); }
  .banner.running { border-color: var(--kmd-live); }
  .banner img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: center 30%; }
  /* The wide cover standing in for banner art keeps its own shape. */
  .banner img:global(.wide) { left: auto; width: auto; max-width: 70%; }
  .banner::after { content: ""; position: absolute; inset: 0; background: linear-gradient(90deg, rgba(0, 0, 0, 0.88), rgba(0, 0, 0, 0.35) 45%, transparent 75%), linear-gradient(0deg, color-mix(in srgb, var(--kmd-glow) 30%, transparent), transparent 55%); }
  .words { position: relative; z-index: 1; display: grid; gap: 8px; color: #fff; }
  .words p { margin: 0; font-size: 11px; font-weight: 700; letter-spacing: 0.16em; text-transform: uppercase; }
  .words h2 { margin: 0; font-size: 32px; line-height: 1.15; }
  .about { font-size: 13px; color: rgba(255, 255, 255, 0.82); }
  .words div { display: flex; gap: 8px; margin-top: 4px; }
  .title { margin: 14px 2px 6px; font-size: 18px; }
  .shelf { display: flex; flex: none; align-items: flex-start; gap: 14px; margin: 0; padding: 4px 2px 8px; overflow-x: auto; list-style: none; scrollbar-width: none; }
  /* Covers give up a little width so a row that only just overflows fits instead of
     scrolling. With more games than that, they stop shrinking and the row scrolls. */
  .shelf li { --wide: calc(clamp(180px, 27vh, 330px) * 2 / 3); flex: 0 1 var(--wide); min-width: calc(var(--wide) * 0.93); aspect-ratio: 2 / 3; }
  .waiting { border-radius: 4px; background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); }
  .shelf button { position: relative; display: grid; place-items: center; width: 100%; height: 100%; padding: 0; overflow: hidden; border: 1px solid transparent; border-radius: 4px; background: linear-gradient(160deg, var(--kmd-raised), var(--kmd-navigation)); box-shadow: none; transition: transform 0.16s ease-out, border-color 0.16s, box-shadow 0.16s; }
  .shelf button:hover:not(:disabled), .shelf button:focus-visible { transform: translateY(-4px); border-color: var(--kmd-accent); box-shadow: 0 14px 26px -12px var(--kmd-glow); }
  .shelf button.running { border-color: var(--kmd-live); }
  .shelf img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .shelf img:global(.wide) { object-fit: contain; background: var(--kmd-navigation); }
  .name { padding: 10px; font-size: 13px; color: var(--kmd-muted); text-align: center; }
  .go { position: absolute; z-index: 1; left: 0; right: 0; bottom: 0; padding: 26px 8px 10px; background: linear-gradient(transparent, rgba(0, 0, 0, 0.9)); color: #fff; font-size: 12.5px; font-weight: 700; opacity: 0; transition: opacity 0.15s; }
  .shelf button:hover .go, .shelf button:focus-visible .go, .shelf button.running .go { opacity: 1; }
</style>

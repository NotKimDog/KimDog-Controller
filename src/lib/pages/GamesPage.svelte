<script lang="ts">
  import { GAME_ART as cdn } from "../cdn";
  import Spinner from "../components/Spinner.svelte";
  import { every } from "../ui.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import artwork from "../game-artwork.json";
  import TelemetryForward from "../components/TelemetryForward.svelte";
  import { convertTelemetryReading, loadTelemetryUnits, usesMiles } from "../telemetry-units";
  import { privacy } from "../privacy.svelte";
  import Star from "../components/Star.svelte";
  import { ordered } from "../favourites.svelte";
  import { installedMessage } from "../telemetry-setup";

  type Integration = {
    id: string; name: string; status: string; notes: string;
    setup_mode: "automatic" | "built_in" | "guided"; setup_steps: string[];
  };
  type Telemetry = {
    active_game: string | null; connected: boolean; feed_state: string; note: string;
    rpm: number | null; speed_kmh: number | null; gear: number | null;
  };
  type Game = { name: string; rank: number; path: string; program: string };
  type Installed = { name: string; executable: string; folder: string; can_launch: boolean; custom_path: boolean };
  type GameConfig = { path: string; games: Game[] };
  const images: Record<string, { file: string; source: string }> = artwork;

  let { windows, onTelemetry }: { windows: boolean; onTelemetry: () => void } = $props();
  let config = $state<GameConfig | null>(null);
  let telemetry = $state<Telemetry | null>(null);
  let supported = $state<Integration[]>([]);
  let installed = $state<Installed[]>([]);
  let scanning = $state(false);
  let scanError = $state("");
  let launching = $state(false);
  let launchStatus = $state("");
  let launchError = $state("");
  let running = $state<string[]>([]);
  let search = $state("");
  let filter = $state("installed");
  let editingPath = $state(false);
  let configError = $state("");
  let statusError = $state("");
  let selected = $state<Game | null>(null);
  let details: HTMLDialogElement;
  let setupSection = $state<HTMLElement>();
  let gameDirectory = $state("");
  let installing = $state(false);
  let installMessage = $state("");
  let forwards = $state<TelemetryForward>();
  // The games whose telemetry arrives over UDP, so it can be passed on.
  const sendsUdp = (id: string) => /^(dirt-|f1-|forza-)|^(beamng-drive|carx-drift-racing-online|lfs|ea-sports-wrc)$/.test(id);
  let installError = $state("");
  let reading = false;

  const key = (name: string) => name.replace(/[®™]/g, "").trim().toLowerCase();
  const integrations = $derived(new Map(supported.map((game) => [key(game.name), game])));
  const installedByName = $derived(new Map(installed.map((game) => [key(game.name), game])));
  const selectedInstall = $derived(selected ? installedByName.get(key(selected.name)) : undefined);
  const runningKeys = $derived(new Set(running.map(key)));
  const games = $derived(ordered("games", (config?.games ?? []).filter((game) =>
    key(game.name).includes(key(search)) &&
    (filter === "all" || (filter === "running" ? runningKeys.has(key(game.name)) : filter === "installed" ? installedByName.has(key(game.name)) : integrations.get(key(game.name))?.status === "available")))
    , (game) => game.name));
  // The one on show at the top: what is running, else the first of your installed games.
  const featured = $derived(config?.games.find((game) => runningKeys.has(key(game.name)))
    ?? ordered("games", (config?.games ?? []).filter((game) => installedByName.has(key(game.name))), (game) => game.name)[0] ?? null);
  const filters = $derived.by(() => {
    const list = config?.games ?? [];
    const count = (test: (name: string) => boolean) => list.filter((game) => test(key(game.name))).length;
    return [
      ["installed", "Installed", count((name) => installedByName.has(name))],
      ["all", "All games", list.length],
      ["telemetry", "Telemetry", count((name) => integrations.get(name)?.status === "available")],
      ["running", "Running", count((name) => runningKeys.has(name))],
    ] as const;
  });
  const selectedIntegration = $derived(selected ? integrations.get(key(selected.name)) : undefined);
  const active = $derived(telemetry?.active_game?.trim());
  const units = loadTelemetryUnits();
  const previewSpeed = $derived(convertTelemetryReading("Vehicle speed", telemetry?.speed_kmh ?? null, "km/h", usesMiles(units, active)));
  const activeIntegration = $derived(active ? integrations.get(key(active)) : undefined);

  onMount(() => {
    void invoke<GameConfig>("get_game_config").then((data) => config = data).catch((reason) => configError = String(reason));
    void invoke<{ supported_games: Integration[] }>("get_telemetry_status")
      .then((data) => supported = data.supported_games).catch((reason) => statusError = String(reason));
    void refreshRunning();
    void refreshTelemetry();
    void scanInstalled();
    const runningTimer = every(1500, refreshRunning);
    const telemetryTimer = every(50, refreshTelemetry);
    return () => { runningTimer(); telemetryTimer(); };
  });

  async function refreshRunning() {
    try {
      const next = await invoke<string[]>("get_running_games");
      const changed = next.join("\n") !== running.join("\n");
      running = next;
      if (changed && next.some((game) => !installedByName.has(key(game)))) void scanInstalled();
    } catch (reason) {
      statusError = String(reason);
    }
  }

  async function refreshTelemetry() {
    if (reading || document.hidden) return;
    reading = true;
    try {
      telemetry = await invoke<Telemetry>("get_live_game_telemetry");
      statusError = "";
    } catch (reason) {
      statusError = String(reason);
    } finally {
      reading = false;
    }
  }

  async function scanInstalled() {
    if (scanning) return;
    scanning = true;
    scanError = "";
    try {
      installed = await invoke<Installed[]>("scan_installed_games");
    } catch (reason) {
      scanError = String(reason);
    } finally {
      scanning = false;
    }
  }

  async function editPath(game: Game, clear = false) {
    if (editingPath) return;
    editingPath = true;
    launchError = "";
    launchStatus = "";
    try {
      const updated = clear
        ? (await invoke("clear_game_path", { game: game.name }), true)
        : await invoke<boolean>("pick_game_path", { game: game.name });
      if (updated) await scanInstalled();
    } catch (reason) {
      launchError = String(reason);
    } finally {
      editingPath = false;
    }
  }

  async function launch(game: Game) {
    if (launching) return;
    launching = true;
    launchStatus = "";
    launchError = "";
    try {
      await invoke("launch_installed_game", { game: game.name });
      launchStatus = `Launch requested for ${game.name.trim()}.`;
      void refreshRunning();
    } catch (reason) {
      launchError = String(reason);
    } finally {
      launching = false;
    }
  }

  function initials(name: string) {
    return name.replace(/[®™]/g, "").split(/[\s./:-]+/).filter(Boolean)
      .slice(0, 4).map((word) => /^[\dF]+$/.test(word) ? word : word[0]).join("").toUpperCase();
  }

  // Windows' long-path prefix means nothing to a reader.
  const tidy = (path: string) => path.replace(/^\\\\\?\\/, "");

  function fallbackArt(event: Event, image: { file: string; source: string }) {
    const element = event.currentTarget as HTMLImageElement;
    if (element.src !== image.source) element.src = image.source;
    else element.hidden = true;
  }

  async function openDetails(game: Game, focusSetup = false) {
    selected = game;
    gameDirectory = installedByName.get(key(game.name))?.folder || game.path || "";
    launchStatus = "";
    launchError = "";
    installMessage = "";
    installError = "";
    await tick();
    if (!details.open) details.showModal();
    if (focusSetup) setupSection?.focus();
  }

  async function install(event: SubmitEvent) {
    event.preventDefault();
    if (!windows || installing || !selectedIntegration || selectedIntegration.setup_mode !== "automatic") return;
    installing = true;
    installMessage = "";
    installError = "";
    const game = selectedIntegration.id;
    try {
      const destination = await invoke<string>("install_game_telemetry", { game, directory: gameDirectory.trim() || null });
      installMessage = installedMessage(game, destination);
      forwards?.reload();
    } catch (reason) {
      installError = String(reason);
    } finally {
      installing = false;
    }
  }
</script>

<div class="page">
  <header class="page-header">
    <div>
      <h1>Games</h1>
      <p>Game detection, preset switching and live telemetry.</p>
    </div>
    {#if config}<span class="total">{installed.length} installed · {config.games.length} supported</span>{/if}
  </header>

  {#if statusError}
    <p class="error" role="alert">{privacy.text(statusError)}</p>
  {/if}

  {#if featured}
    {@const name = featured.name.trim()}
    {@const image = images[name]}
    {@const isRunning = runningKeys.has(key(name))}
    {@const installation = installedByName.get(key(name))}
    <section class="spotlight" class:running={isRunning} aria-label="Featured game">
      {#if image}{#key image.file}<img src={cdn + image.file} class:logo={!image.file.startsWith("steam-")} alt="" referrerpolicy="no-referrer" onerror={(event) => fallbackArt(event, image)} />{/key}{/if}
      <div class="spot-text">
        <p class="eyebrow">
          {#if isRunning}<span class="state-dot connected"></span>{telemetry?.connected ? "Telemetry live" : "Running now"}{:else}Ready to drive{/if}
        </p>
        <h2>{name}</h2>
        {#if isRunning && telemetry}<p>{privacy.text(telemetry.note)}</p>{/if}
        <div class="spot-actions">
          {#if installation?.can_launch}
            <button class="primary" disabled={launching || isRunning} onclick={() => { selected = null; void launch(featured); }}>
              {isRunning ? "Running" : launching ? "Launching…" : "▶ Launch"}
            </button>
          {/if}
          <button class="control" onclick={() => openDetails(featured)}>Details</button>
          <button class="control" onclick={onTelemetry}>Game Telemetry</button>
        </div>
      </div>
      {#if telemetry?.connected}
        <dl aria-label="Live telemetry">
          <div><dt>RPM</dt><dd>{telemetry.rpm == null ? "—" : Math.round(telemetry.rpm).toLocaleString()}</dd></div>
          <div><dt>{previewSpeed.unit}</dt><dd>{previewSpeed.value == null ? "—" : Math.round(previewSpeed.value)}</dd></div>
          <div><dt>Gear</dt><dd>{telemetry.gear === -1 ? "R" : telemetry.gear === 0 ? "N" : telemetry.gear ?? "—"}</dd></div>
        </dl>
      {/if}
    </section>
  {/if}

  <div class="toolbar">
    <div class="chips" role="group" aria-label="Which games to show">
      {#each filters as [value, label, count] (value)}
        <button type="button" aria-pressed={filter === value} onclick={() => filter = value}>{label}<b>{count}</b></button>
      {/each}
    </div>
    <input class="search" type="search" placeholder="Search games" aria-label="Search games" bind:value={search} />
    <button class="control" disabled={scanning} aria-busy={scanning} onclick={scanInstalled}>{scanning ? "Scanning…" : "Scan for games"}</button>
  </div>
  {#if launchStatus && !selected}<p role="status">{launchStatus}</p>{/if}
  {#if launchError && !selected}<p class="error" role="alert">{privacy.text(launchError)}</p>{/if}
  {#if scanError}<p class="error" role="alert">{privacy.text(scanError)}</p>{/if}

  {#if configError}
    <p class="error" role="alert">{privacy.text(configError)}</p>
  {:else if !config}
    <Spinner label="Loading games…" />
  {:else if !games.length}
    <p>{scanning ? "Looking for installed games…" : filter === "running" && !search ? "No configured games are running." : filter === "installed" && !search ? "No installed games found." : "No games match your search."}</p>
  {:else}
    <ul class="game-grid" aria-label="Configured games">
      {#each games as game}
        {@const name = game.name.trim()}
        {@const gameKey = key(name)}
        {@const integration = integrations.get(gameKey)}
        {@const isRunning = runningKeys.has(gameKey)}
        {@const installation = installedByName.get(gameKey)}
        {@const image = images[name]}
        <li>
          <div class="tile" class:running={isRunning} class:away={!installation}>
          <span class="tile-star"><Star list="games" {name} /></span>
          <button class="tile-main" onclick={() => openDetails(game)}>
            <span class="cover">
              <span class="initials" aria-hidden="true">{initials(name)}</span>
              {#if image}<img src={cdn + image.file} class:logo={!image.file.startsWith("steam-")} loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={(event) => fallbackArt(event, image)} alt="" />{/if}
              {#if isRunning}<span class="flag">Running</span>{/if}
            </span>
            <span class="tile-body">
              <strong>{name}</strong>
              <span class="facts">
                <span class:good={!!installation}>{installation ? (installation.custom_path ? "Custom path" : "Installed") : "Not installed"}</span>
                {#if integration?.status === "available"}<span class="telemetry">Telemetry</span>{/if}
              </span>
            </span>
          </button>
          <div class="quick-actions">
            {#if installation?.can_launch}<button class="primary" disabled={launching || isRunning} onclick={() => { selected = null; void launch(game); }}>▶ Launch</button>{/if}
            {#if integration?.status === "available"}<button class="control" onclick={() => openDetails(game, true)}>Configure</button>{/if}
            {#if !installation}<button class="control" disabled={editingPath} onclick={() => { selected = null; void editPath(game); }}>Set path</button>{/if}
          </div>
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  {#if config}<footer>Game list · {privacy.path(config.path)}</footer>{/if}
</div>

<dialog bind:this={details} aria-labelledby="game-title" oncancel={(event) => { if (installing) event.preventDefault(); }}>
  {#if selected}
    {@const game = selected}
    {@const name = game.name.trim()}
    {@const image = images[name]}
    {@const isRunning = runningKeys.has(key(game.name))}
    <header class="hero">
      <span class="initials" aria-hidden="true">{initials(name)}</span>
      {#if image}
        {#key image.file}<img src={cdn + image.file} class:logo={!image.file.startsWith("steam-")} decoding="async" referrerpolicy="no-referrer" onerror={(event) => fallbackArt(event, image)} alt="" />{/key}
      {/if}
      <button class="close" aria-label="Close game details" disabled={installing} onclick={() => details.close()}>✕</button>
      <div class="hero-text">
        <h2 id="game-title">{name}</h2>
        <span class="badges">
          {#if isRunning}<span class="pill live-pill">Running</span>{/if}
          {#if selectedInstall}<span class="pill installed-pill">{selectedInstall.custom_path ? "Custom Path" : "Installed"}</span>{:else}<span class="pill">Not found</span>{/if}
          {#if selectedIntegration?.status === "available"}<span class="pill telemetry-pill">Telemetry Available</span>{:else}<span class="pill">Preset Ready</span>{/if}
        </span>
      </div>
    </header>

    <div class="body">
      <div class="detail-actions">
        {#if selectedInstall?.can_launch}
          <button class="primary" aria-busy={launching} onclick={() => launch(game)} disabled={launching || isRunning}>
            {isRunning ? "Already running" : launching ? "Launching…" : "▶ Launch game"}
          </button>
        {/if}
        <button class="control" disabled={editingPath} onclick={() => editPath(game)}>{selectedInstall ? "Change path" : "Custom Path"}</button>
        {#if selectedInstall?.custom_path}<button class="control" disabled={editingPath} onclick={() => editPath(game, true)}>Clear custom path</button>{/if}
      </div>
      {#if !selectedInstall}<p>KimDog hasn’t found an executable for this game.</p>{/if}
      {#if launchStatus}<p role="status">{launchStatus}</p>{/if}
      {#if launchError}<p class="error" role="alert">{privacy.text(launchError)}</p>{/if}

      <dl class="game-details">
        <div><dt>Executable</dt><dd>{tidy((selectedInstall ? privacy.path(selectedInstall.executable) : (privacy.enabled ? game.program.split(/[\\/]/).at(-1) : game.program)) || "—")}</dd></div>
        <div><dt>Install folder</dt><dd>{tidy(privacy.path(game.path || selectedInstall?.folder || "") || "—")}</dd></div>
      </dl>

      <section class="card" bind:this={setupSection} tabindex="-1" aria-labelledby="telemetry-setup">
        <h3 id="telemetry-setup">Telemetry setup</h3>
        <p>{selectedIntegration?.notes ?? "This game supports preset switching. A live telemetry reader is unavailable."}</p>
        {#if selectedIntegration?.status === "available"}
          {#if selectedIntegration.setup_mode === "automatic" && windows}
            <form onsubmit={install}>
              {#if selectedIntegration.id.startsWith("dirt-")}
                <p>Close the game first. This enables its built-in UDP feed in existing desktop and VR settings.</p>
              {:else if selectedIntegration.id === "ea-sports-wrc"}
                <p>Close the game first. This adds KimDog’s target to the existing UDP configuration.</p>
              {:else if !selectedIntegration.id.startsWith("fs")}
                <label class="folder">Game installation folder <input type={privacy.enabled ? "password" : "text"} autocomplete="off" bind:value={gameDirectory} required /></label>
              {/if}
              <button class="primary" aria-busy={installing} disabled={installing || isRunning}>
                {installing ? "Configuring…" : selectedIntegration.id === "beamng-drive" ? "Install telemetry add-on" : "Set up automatically"}
              </button>
              {#if isRunning}<p>Close the game to change its telemetry setup.</p>{/if}
            </form>
          {/if}
          {#if selectedIntegration.setup_mode !== "automatic" || !selectedIntegration.id.startsWith("dirt-")}
            <ol class="setup-steps">{#each selectedIntegration.setup_steps as step}<li>{step}</li>{/each}</ol>
          {/if}
        {/if}
        {#if installMessage}<p class="done" role="status">✓ {privacy.text(installMessage)}</p>{/if}
        {#if installError}<p class="error" role="alert">{privacy.text(installError)}</p>{/if}
      </section>

      {#if selectedIntegration && sendsUdp(selectedIntegration.id)}
        <section class="card"><TelemetryForward bind:this={forwards} game={selected.name} /></section>
      {/if}
    </div>
  {/if}
</dialog>

<style>
  .page { max-width: 1560px; container-type: inline-size; }
  .page-header { display: flex; justify-content: space-between; align-items: center; gap: 14px; margin-bottom: 18px; }
  p, .total, footer { color: var(--kmd-muted); }
  .page-header p { margin-top: 7px; }
  .total { font-size: 13px; white-space: nowrap; }
  .spotlight { position: relative; display: flex; align-items: flex-end; justify-content: space-between; flex-wrap: wrap; gap: 20px; min-height: 250px; padding: 26px 28px; overflow: hidden; border: 1px solid var(--kmd-stroke); border-radius: 18px; background: linear-gradient(128deg, var(--kmd-navigation), var(--kmd-raised)); }
  .spotlight.running { border-color: var(--kmd-live); }
  .spotlight img { position: absolute; top: 0; right: 0; width: 68%; height: 100%; object-fit: cover; -webkit-mask-image: linear-gradient(90deg, transparent, #000 45%); mask-image: linear-gradient(90deg, transparent, #000 45%); }
  .spotlight img.logo { object-fit: contain; padding: 24px; }
  .spotlight::after { content: ""; position: absolute; inset: 0; background: radial-gradient(90% 130% at 0% 100%, color-mix(in srgb, var(--kmd-glow) 34%, transparent), transparent 60%); pointer-events: none; }
  .spot-text, .spotlight dl { position: relative; z-index: 1; }
  .spot-text { display: grid; gap: 8px; max-width: min(520px, 100%); }
  .spot-text h2 { margin: 0; font-size: 30px; line-height: 1.15; text-shadow: 0 2px 12px var(--kmd-canvas); }
  .spot-text p { margin: 0; font-size: 12.5px; }
  .spot-text .eyebrow { display: flex; align-items: center; gap: 8px; font-size: 11px; font-weight: 700; letter-spacing: 0.14em; text-transform: uppercase; color: var(--kmd-accent); }
  .spot-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 6px; }
  .spotlight dl { display: flex; gap: 8px; margin: 0; }
  .spotlight dl div { min-width: 82px; padding: 10px 14px; border: 1px solid var(--kmd-stroke-hover); border-radius: 12px; background: color-mix(in srgb, var(--kmd-canvas) 80%, transparent); text-align: center; }
  .spotlight dd { font-size: 24px; font-family: var(--font-numeric); font-variant-numeric: tabular-nums; }
  .toolbar { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; margin: 18px 0 14px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chips button { display: flex; align-items: center; gap: 8px; padding: 7px 14px; border-radius: 999px; font-size: 12.5px; }
  .chips b { min-width: 1.6em; padding: 0 6px; border-radius: 999px; background: color-mix(in srgb, var(--kmd-ink) 9%, transparent); font-size: 11px; text-align: center; }
  .chips button[aria-pressed="true"] { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 20%, transparent); }
  .chips button[aria-pressed="true"] b { background: var(--kmd-accent); color: #fff; }
  .search { flex: 1; min-width: 180px; margin-left: auto; max-width: 320px; }
  .game-grid { list-style: none; padding: 0; margin: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 230px), 1fr)); gap: 16px; }
  .game-grid li { min-width: 0; }
  .tile { position: relative; height: 100%; width: 100%; display: grid; overflow: hidden; text-align: start; border: 1px solid var(--kmd-stroke); border-radius: 14px; background: var(--panel); color: var(--kmd-text); transition: transform 0.16s ease-out, border-color 0.16s, box-shadow 0.16s; }
  .tile:hover, .tile:focus-within { transform: translateY(-3px); border-color: var(--kmd-accent); box-shadow: 0 12px 28px rgba(0, 0, 0, 0.45), 0 0 22px color-mix(in srgb, var(--kmd-glow) 30%, transparent); }
  .tile.running { border-color: var(--kmd-live); }
  .tile-main { display: grid; grid-template-rows: auto 1fr; text-align: start; width: 100%; padding: 0; border: 0; border-radius: 0; background: none; box-shadow: none; }
  .tile-main:hover:not(:disabled) { background: none; }
  .tile-star { position: absolute; z-index: 3; top: 8px; right: 8px; border-radius: 99px; background: color-mix(in srgb, var(--kmd-canvas) 75%, transparent); }
  .cover { display: grid; place-items: center; aspect-ratio: 460 / 215; position: relative; overflow: hidden; background: linear-gradient(128deg, var(--kmd-navigation), var(--kmd-raised)); }
  .cover img { width: 100%; height: 100%; object-fit: cover; position: absolute; inset: 0; transition: transform 0.25s ease-out, filter 0.2s; }
  .cover img.logo { object-fit: contain; padding: 7px; background: var(--kmd-navigation); }
  .tile:hover .cover img { transform: scale(1.05); }
  .tile.away:not(:hover):not(:focus-within) .cover img { filter: grayscale(0.85) brightness(0.65); }
  .flag { position: absolute; left: 8px; top: 8px; padding: 3px 10px; border-radius: 99px; background: var(--kmd-live); color: #06150f; font-size: 10.5px; font-weight: 700; }
  .initials { font-size: clamp(16px, 3vw, 34px); font-weight: 750; letter-spacing: -.025em; opacity: .55; }
  .tile-body { display: flex; flex-direction: column; gap: 9px; justify-content: space-between; padding: 12px 14px; }
  .tile-body strong { font-size: 13.5px; line-height: 1.3; overflow-wrap: anywhere; }
  .facts { display: flex; flex-wrap: wrap; gap: 12px; font-size: 11px; color: var(--kmd-muted); }
  .facts span { display: flex; align-items: center; gap: 5px; }
  .facts span::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: var(--kmd-stroke-hover); }
  .facts .good::before { background: var(--kmd-live); }
  .facts .telemetry::before { background: var(--kmd-accent); }
  /* Over the lower part of the cover, so the name stays readable. */
  .quick-actions { position: absolute; z-index: 2; left: 0; right: 0; top: 0; aspect-ratio: 460 / 215; padding: 10px; display: flex; align-items: flex-end; justify-content: center; flex-wrap: wrap; gap: 6px; opacity: 0; pointer-events: none; background: linear-gradient(transparent 35%, rgba(0, 0, 0, 0.82)); transition: opacity 0.16s; }
  .tile:hover .quick-actions, .tile:focus-within .quick-actions { opacity: 1; }
  .quick-actions button { pointer-events: none; padding: 5px 12px; font-size: 11.5px; }
  .tile:hover .quick-actions button, .tile:focus-within .quick-actions button { pointer-events: auto; }
  .badges, .detail-actions { display: flex; flex-wrap: wrap; gap: 5px; }
  .detail-actions { gap: 8px; }
  .pill { background: var(--kmd-raised); color: var(--kmd-text); border-radius: 99px; padding: 3px 7px; font-size: 10px; }
  .installed-pill { background: #233b59; color: #c0dbff; }
  .telemetry-pill { background: #333459; color: #d8d7ff; }
  .live-pill { color: var(--kmd-live); }
  h2 { margin: 3px 0; }
  dt { color: var(--kmd-muted); font-size: 12px; }
  dd { margin: 4px 0 0; overflow-wrap: anywhere; }
  footer { margin-top: 18px; font-size: 12px; overflow-wrap: anywhere; }
  dialog { color: var(--kmd-text); background: var(--kmd-surface); padding: 0; border: 1px solid var(--kmd-stroke); border-radius: 16px; width: min(44rem, calc(100vw - 32px)); max-height: 90vh; margin: auto; }
  dialog::backdrop { background: #000a; }
  .hero { position: relative; display: grid; place-items: center; aspect-ratio: 460 / 170; overflow: hidden; background: linear-gradient(128deg, var(--kmd-navigation), var(--kmd-raised)); }
  .hero img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .hero img.logo { object-fit: contain; padding: 18px 18px 64px; }
  .hero-text { position: absolute; left: 0; right: 0; bottom: 0; display: grid; gap: 6px; padding: 30px 20px 14px; background: linear-gradient(transparent, rgba(5, 6, 10, 0.92)); }
  .hero-text h2 { margin: 0; font-size: 22px; color: #fff; }
  .close { position: absolute; z-index: 1; top: 10px; right: 10px; width: 32px; height: 32px; min-width: 0; min-height: 0; padding: 0; border-radius: 99px; background: color-mix(in srgb, var(--kmd-canvas) 75%, transparent); color: #fff; }
  .body { display: grid; gap: 12px; padding: 16px 20px 20px; }
  .game-details { display: grid; gap: 8px; margin: 0; }
  .game-details div { display: grid; grid-template-columns: 110px minmax(0, 1fr); gap: 10px; align-items: baseline; }
  .game-details dd { margin: 0; font-size: 12px; }
  .card { display: grid; gap: 8px; border: 1px solid var(--kmd-stroke); border-radius: 12px; background: color-mix(in srgb, var(--kmd-ink) 1.8%, transparent); padding: 14px 16px; }
  .folder { display: grid; gap: 4px; justify-self: stretch; }
  .done { color: var(--kmd-live); }
  .setup-steps { padding-inline-start: 1.35rem; margin: 10px 0; color: var(--kmd-muted); }
  .setup-steps li + li { margin-top: 4px; }
  form { display: grid; justify-items: start; gap: 9px; }
  .error { color: var(--kmd-warning); }
  @container (max-width: 640px) { .spotlight img { width: 100%; opacity: 0.35; } }
</style>

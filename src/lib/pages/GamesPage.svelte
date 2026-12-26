<script lang="ts">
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
  const cdn = "https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/games/";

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
      <h1>Games Supported</h1>
      <p>Game detection, preset switching and live telemetry.</p>
    </div>
    {#if config}<span class="total">{installed.length} installed · {config.games.length} games</span>{/if}
  </header>

  {#if statusError}
    <p class="error" role="alert">{privacy.text(statusError)}</p>
  {/if}
  <section class="live" aria-label="Active game telemetry">
    <div class="live-info">
      <p class="live-state" class:connected={telemetry?.connected ?? false}><span class="state-dot" class:connected={telemetry?.connected ?? false}></span>{telemetry?.connected ? "Telemetry live" : !active ? "Standby" : activeIntegration?.status === "available" ? telemetry?.feed_state : "Game detected"}</p>
      <h2>{active ?? "Telemetry preview"}</h2>
      <p>{active && telemetry ? privacy.text(telemetry.note) : "Start a supported game to see live values."}</p>
    </div>
    <button class="control" onclick={onTelemetry}>Game Telemetry</button>
    <dl aria-label="Telemetry preview">
      <div><dt>RPM</dt><dd>{telemetry?.rpm?.toLocaleString() ?? "—"}</dd></div>
      <div><dt>Speed</dt><dd>{previewSpeed.value == null ? "—" : Math.round(previewSpeed.value)} <small>{previewSpeed.unit}</small></dd></div>
      <div><dt>Gear</dt><dd>{telemetry?.gear === -1 ? "R" : telemetry?.gear === 0 ? "N" : telemetry?.gear ?? "—"}</dd></div>
    </dl>
  </section>

  <div class="toolbar">
    <label>Find a game <input type="search" placeholder="Search games" bind:value={search} /></label>
    <label>Show <select bind:value={filter}>
      <option value="all">All games</option>
      <option value="running">Running</option>
      <option value="installed">Installed</option>
      <option value="telemetry">Telemetry available</option>
    </select></label>
    <button class="control" disabled={scanning} aria-busy={scanning} onclick={scanInstalled}>{scanning ? "Scanning…" : "Scan installed games"}</button>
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
          <div class="tile" class:running={isRunning}>
          <span class="tile-star"><Star list="games" {name} /></span>
          <button class="tile-main" onclick={() => openDetails(game)}>
            <span class="cover">
              <span class="initials" aria-hidden="true">{initials(name)}</span>
              {#if image}<img src={cdn + image.file} class:logo={!image.file.startsWith("steam-")} loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={(event) => fallbackArt(event, image)} alt="" />{/if}
            </span>
            <span class="tile-body">
              <strong>{name}</strong>
              <span class="badges">
                {#if isRunning}<span class="pill live-pill">Running</span>{/if}
                {#if installation?.custom_path}<span class="pill custom-pill">Custom Path</span>
                {:else if installation}<span class="pill installed-pill">Installed</span>{/if}
                {#if integration?.status === "available"}<span class="pill telemetry-pill">Telemetry Available</span>
                {:else}<span class="pill">Preset Ready</span>{/if}
              </span>
            </span>
          </button>
          <div class="quick-actions">
            {#if installation?.can_launch}<button class="control" disabled={launching || isRunning} onclick={() => { selected = null; void launch(game); }}>Launch</button>{/if}
            {#if integration?.status === "available"}<button class="control" onclick={() => openDetails(game, true)}>Configure</button>{/if}
            {#if !installation}<button class="control" disabled={editingPath} onclick={() => { selected = null; void editPath(game); }}>Custom Path</button>{/if}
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
  .page-header, .toolbar { display: flex; justify-content: space-between; align-items: center; gap: 14px; }
  .page-header { margin-bottom: 22px; }
  p, .total, footer { color: var(--kmd-muted); }
  .page-header p { margin-top: 7px; }
  .total { font-size: 13px; white-space: nowrap; }
  .toolbar { justify-content: flex-start; flex-wrap: wrap; margin: 18px 0 14px; }
  label { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .game-grid { list-style: none; padding: 0; margin: 0; display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 13px; }
  .game-grid li { min-width: 0; }
  .tile { position: relative; height: 100%; width: 100%; display: grid; overflow: hidden; text-align: start; border: 1px solid var(--kmd-stroke); border-radius: 10px; background: var(--panel); color: var(--kmd-text); }
  .tile-main { display: grid; grid-template-rows: auto 1fr; text-align: start; width: 100%; padding: 0; border: 0; border-radius: 0; background: none; }
  .tile-main:hover:not(:disabled) { background: none; }
  .tile-star { position: absolute; z-index: 2; top: 6px; right: 6px; border-radius: 99px; background: color-mix(in srgb, var(--kmd-canvas) 75%, transparent); }
  .tile:hover, .tile:focus-within { border-color: var(--kmd-accent); }
  .tile.running { border-color: var(--kmd-live); }
  .cover { display: grid; place-items: center; aspect-ratio: 460 / 215; position: relative; overflow: hidden; background: linear-gradient(128deg, var(--kmd-navigation), var(--kmd-raised)); }
  .cover img { width: 100%; height: 100%; object-fit: cover; position: absolute; inset: 0; }
  .cover img.logo { object-fit: contain; padding: 7px; background: var(--kmd-navigation); }
  .initials { font-size: clamp(16px, 3vw, 34px); font-weight: 750; letter-spacing: -.025em; opacity: .55; }
  .tile-body { display: flex; flex-direction: column; gap: 10px; justify-content: space-between; padding: 10px; }
  .tile-body strong { font-size: 13px; line-height: 1.3; overflow-wrap: anywhere; }
  .badges, .detail-actions { display: flex; flex-wrap: wrap; gap: 5px; }
  .detail-actions { gap: 8px; }
  .pill { background: var(--kmd-raised); color: var(--kmd-text); border-radius: 99px; padding: 3px 7px; font-size: 10px; }
  .installed-pill { background: #233b59; color: #c0dbff; }
  .telemetry-pill { background: #333459; color: #d8d7ff; }
  .custom-pill { background: #33224d; color: #dcc8ff; }
  .live-pill, .live-state.connected { color: var(--kmd-live); }
  .live-state span { height: 7px; width: 7px; }
  .quick-actions { position: absolute; left: 0; right: 0; top: 0; padding: 7px; display: flex; flex-wrap: wrap; gap: 4px; opacity: 0; pointer-events: none; background: #0009; }
  .tile:hover .quick-actions, .tile:focus-within .quick-actions { opacity: 1; pointer-events: auto; }
  .quick-actions .control { padding: 5px 7px; font-size: 10px; }
  .live { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 20px; border: 1px solid var(--kmd-stroke); border-radius: 10px; background: var(--panel); padding: 15px 18px; }
  .live-state { display: flex; align-items: center; gap: 7px; font-size: 11px; text-transform: capitalize; }
  h2 { margin: 3px 0; }
  .live dl { display: flex; gap: clamp(14px, 4vw, 38px); }
  dt { color: var(--kmd-muted); font-size: 12px; }
  dd { margin: 4px 0 0; overflow-wrap: anywhere; }
  .live dd { font-size: 22px; font-variant-numeric: tabular-nums; }
  small { font-size: 11px; color: var(--kmd-muted); }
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
  @container (max-width: 820px) { .game-grid { grid-template-columns: repeat(4, minmax(0, 1fr)); } }
  @container (max-width: 635px) { .game-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  @container (max-width: 440px) { .game-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>

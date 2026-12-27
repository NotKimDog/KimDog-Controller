<script lang="ts">
  import { GAME_ART as cdn } from "../cdn";
  import Spinner from "../components/Spinner.svelte";
  import { every } from "../ui.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { images } from "../artwork";
  import TelemetryForward from "../components/TelemetryForward.svelte";
  import { convertTelemetryReading, loadTelemetryUnits, usesMiles } from "../telemetry-units";
  import { privacy } from "../privacy.svelte";
  import Star from "../components/Star.svelte";
  import { ordered } from "../favourites.svelte";
  import { installedMessage } from "../telemetry-setup";
  import DeviceGlyph from "../components/DeviceGlyph.svelte";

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

  let { windows, onTelemetry, onNavigate }: { windows: boolean; onTelemetry: () => void; onNavigate: (page: string) => void } = $props();
  type Device = { name: string; kind: string; connected: boolean };
  let devices = $state<Device[]>([]);
  let followGame = $state(false);
  let tab = $state<"devices" | "guide" | "telemetry">("devices");
  const SLOTS = [
    { kind: "wheelbase", label: "Wheel base", page: "wheelbase" },
    { kind: "wheel", label: "Wheel", page: "steering-wheel" },
    { kind: "pedals", label: "Pedals", page: "pedals" },
  ];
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
  let filter = $state("all");
  let editingPath = $state(false);
  let configError = $state("");
  let statusError = $state("");
  // The game picked from the list; until then the featured one is on show.
  let chosen = $state<Game | null>(null);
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
  const runningKeys = $derived(new Set(running.map(key)));
  const games = $derived(ordered("games", (config?.games ?? []).filter((game) =>
    key(game.name).includes(key(search)) &&
    (filter === "all" || (filter === "running" ? runningKeys.has(key(game.name)) : integrations.get(key(game.name))?.status === "available")))
    , (game) => game.name));
  // The one on show at the top: what is running, else the first of your installed games.
  const featured = $derived(config?.games.find((game) => runningKeys.has(key(game.name)))
    ?? ordered("games", (config?.games ?? []).filter((game) => installedByName.has(key(game.name))), (game) => game.name)[0] ?? null);
  const selected = $derived(chosen ?? featured ?? config?.games[0] ?? null);
  const selectedInstall = $derived(selected ? installedByName.get(key(selected.name)) : undefined);
  const groups = $derived([
    { title: "Installed games", list: games.filter((game) => installedByName.has(key(game.name))) },
    { title: "Supported games", list: games.filter((game) => !installedByName.has(key(game.name))) },
  ]);
  const filters = [["all", "Supported games"], ["telemetry", "With telemetry"], ["running", "Running"]] as const;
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
    void invoke<{ follow_game: boolean }>("get_presets").then((data) => followGame = data.follow_game).catch(() => {});
    const readDevices = () => invoke<Device[]>("list_devices").then((found) => devices = found).catch(() => {});
    void readDevices();
    const deviceTimer = every(2000, readDevices);
    const runningTimer = every(1500, refreshRunning);
    const telemetryTimer = every(50, refreshTelemetry);
    return () => { runningTimer(); telemetryTimer(); deviceTimer(); };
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

  function choose(game: Game) {
    if (installing) return;
    chosen = game;
    launchStatus = "";
    launchError = "";
    installMessage = "";
    installError = "";
  }

  // The install folder box follows the game on show.
  const folder = $derived(selected ? selectedInstall?.folder || selected.path || "" : "");
  $effect(() => { gameDirectory = folder; });

  async function follow(enabled: boolean) {
    try {
      await invoke("set_follow_game", { enabled });
      followGame = enabled;
    } catch (reason) { launchError = String(reason); }
  }

  /** Banner art first, then the ordinary cover. */
  function banner(event: Event, image: { file: string; source: string }) {
    const element = event.currentTarget as HTMLImageElement;
    const tried = Number(element.dataset.tried ?? 0);
    const next = [cdn + image.file, image.source][tried];
    if (next) {
      element.dataset.tried = String(tried + 1);
      element.src = next;
    } else element.hidden = true;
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

<div class="games">
  <header class="bar">
    <div class="tabs" role="group" aria-label="Which games to show">
      {#each filters as [value, label] (value)}
        <button type="button" aria-pressed={filter === value} onclick={() => filter = value}>{label}</button>
      {/each}
    </div>
    <input class="search" type="search" placeholder="Game name" aria-label="Search games" bind:value={search} />
    <button class="primary" disabled={scanning} aria-busy={scanning} onclick={scanInstalled}>{scanning ? "Scanning…" : "Refresh"}</button>
  </header>

  {#if statusError}<p class="error" role="alert">{privacy.text(statusError)}</p>{/if}
  {#if scanError}<p class="error" role="alert">{privacy.text(scanError)}</p>{/if}
  {#if configError}<p class="error" role="alert">{privacy.text(configError)}</p>{/if}

  {#if !config}
    {#if !configError}<Spinner label="Loading games…" />{/if}
  {:else}
    <div class="split">
      <aside aria-label="Game list">
        {#each groups as group (group.title)}
          {#if group.list.length}
            <h2>{group.title}<span>{group.list.length}</span></h2>
            <ul>
              {#each group.list as game (game.name)}
                {@const name = game.name.trim()}
                {@const image = images[name]}
                {@const isRunning = runningKeys.has(key(name))}
                <li class:on={selected?.name === game.name} class:running={isRunning}>
                  <button title={name} aria-current={selected?.name === game.name ? "true" : undefined} onclick={() => choose(game)}>
                    <span class="title">{name}</span>
                    {#if image}{#key image.file}<img src={cdn + image.file} class:logo={!image.file.startsWith("steam-")} alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={(event) => fallbackArt(event, image)} />{/key}{/if}
                    {#if isRunning}<span class="flag live">Running</span>{:else if integrations.get(key(name))?.status === "available"}<span class="flag">Telemetry</span>{/if}
                  </button>
                  <span class="star"><Star list="games" {name} /></span>
                </li>
              {/each}
            </ul>
          {/if}
        {/each}
        {#if !games.length}<p class="none">{filter === "running" && !search ? "No games are running." : "No games match your search."}</p>{/if}
      </aside>

      {#if selected}
        {@const game = selected}
        {@const name = game.name.trim()}
        {@const image = images[name]}
        {@const isRunning = runningKeys.has(key(name))}
        <section class="detail" aria-label={name}>
          <header class="hero">
            {#if image}{#key image.file}<img src={`${cdn}hero/${image.file}`} alt="" referrerpolicy="no-referrer" onerror={(event) => banner(event, image)} />{/key}{/if}
            <div>
              <h1>{name}</h1>
              <p>{isRunning ? "Running now" : selectedInstall ? "Installed" : "Not installed"}</p>
            </div>
            {#if selectedInstall?.can_launch}
              <button class="primary play" aria-busy={launching} onclick={() => launch(game)} disabled={launching || isRunning}>{isRunning ? "Running" : launching ? "Launching…" : "▶ Play"}</button>
            {:else}
              <button class="primary play" disabled={editingPath} onclick={() => editPath(game)}>Set path</button>
            {/if}
          </header>
          {#if launchStatus}<p role="status">{launchStatus}</p>{/if}
          {#if launchError}<p class="error" role="alert">{privacy.text(launchError)}</p>{/if}

          <div class="tabs sub" role="group" aria-label="About this game">
            <button type="button" aria-pressed={tab === "devices"} onclick={() => tab = "devices"}>Devices config</button>
            <button type="button" aria-pressed={tab === "guide"} onclick={() => tab = "guide"}>Game guide</button>
            <button type="button" aria-pressed={tab === "telemetry"} onclick={() => tab = "telemetry"}>Telemetry support</button>
          </div>

          {#if tab === "devices"}
            <label class="follow"><input type="checkbox" checked={followGame} onchange={(event) => follow(event.currentTarget.checked)} /> Switch preset when a game starts</label>
            <div class="gear">
              {#each SLOTS as slot (slot.kind)}
                {@const device = devices.find((item) => item.connected && item.kind === slot.kind)}
                <button class:away={!device} onclick={() => onNavigate(slot.page)}>
                  <DeviceGlyph kind={slot.kind} size={72} />
                  <span><strong>{slot.label}</strong><small>{device?.name ?? `${slot.label} not connected`}</small></span>
                </button>
              {/each}
            </div>
          {:else if tab === "guide"}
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

            <h3>Game files</h3>
            <dl class="facts">
              <div><dt>Executable</dt><dd>{tidy((selectedInstall ? privacy.path(selectedInstall.executable) : (privacy.enabled ? game.program.split(/[\\/]/).at(-1) : game.program)) || "—")}</dd></div>
              <div><dt>Install folder</dt><dd>{tidy(privacy.path(game.path || selectedInstall?.folder || "") || "—")}</dd></div>
            </dl>
            <div class="row">
              <button disabled={editingPath} onclick={() => editPath(game)}>{selectedInstall ? "Change path" : "Custom path"}</button>
              {#if selectedInstall?.custom_path}<button disabled={editingPath} onclick={() => editPath(game, true)}>Clear custom path</button>{/if}
            </div>
          {:else}
            <p>{selectedIntegration?.status === "available" ? "KimDog reads this game’s live telemetry." : "A live telemetry reader is unavailable for this game."}</p>
            {#if isRunning && telemetry}
              <p>{privacy.text(telemetry.note)}</p>
              {#if telemetry.connected}
                <dl class="readings" aria-label="Live telemetry">
                  <div><dt>RPM</dt><dd>{telemetry.rpm == null ? "—" : Math.round(telemetry.rpm).toLocaleString()}</dd></div>
                  <div><dt>{previewSpeed.unit}</dt><dd>{previewSpeed.value == null ? "—" : Math.round(previewSpeed.value)}</dd></div>
                  <div><dt>Gear</dt><dd>{telemetry.gear === -1 ? "R" : telemetry.gear === 0 ? "N" : telemetry.gear ?? "—"}</dd></div>
                </dl>
              {/if}
            {/if}
            <div class="row"><button onclick={onTelemetry}>Open Game Telemetry</button></div>
            {#if selectedIntegration && sendsUdp(selectedIntegration.id)}
              {#key game.name}<TelemetryForward bind:this={forwards} game={game.name} />{/key}
            {/if}
          {/if}
        </section>
      {/if}
    </div>
  {/if}
</div>

<style>
  /* Fills the page under the section tabs; the list and the game scroll by themselves. */
  .games { display: flex; flex-direction: column; gap: 10px; height: calc(100% - 54px); min-height: 440px; padding: 12px 24px 14px; }
  p { margin: 0; color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); }
  .bar { display: flex; align-items: center; gap: 12px; }
  .search { width: 240px; margin-left: auto; }
  .tabs { display: flex; gap: 22px; }
  .tabs button { padding: 6px 0 9px; border: 0; border-bottom: 3px solid transparent; border-radius: 0; background: none; box-shadow: none; color: var(--kmd-muted); font-weight: 700; }
  .tabs button:hover:not(:disabled) { background: none; color: var(--kmd-text); }
  .tabs button[aria-pressed="true"] { border-bottom-color: var(--kmd-accent-1); color: var(--kmd-text); }
  .split { flex: 1; display: grid; grid-template-columns: minmax(240px, 30%) minmax(0, 1fr); gap: 14px; min-height: 0; }
  aside, .detail { min-height: 0; overflow-y: auto; scrollbar-width: thin; border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 3.5%, transparent); }
  aside { padding: 4px 12px 12px; }
  aside h2 { display: flex; justify-content: space-between; margin: 12px 0 8px; font-size: 14px; }
  aside h2 span { color: var(--kmd-muted); font-weight: 400; }
  aside ul { display: grid; gap: 10px; margin: 0; padding: 0; list-style: none; }
  aside li { position: relative; }
  aside li button { position: relative; display: grid; place-items: center; width: 100%; aspect-ratio: 460 / 160; padding: 0; overflow: hidden; border: 2px solid transparent; border-radius: 6px; background: var(--kmd-raised); box-shadow: none; }
  aside li button:hover:not(:disabled) { border-color: color-mix(in srgb, var(--kmd-accent) 55%, transparent); }
  aside li.on button { border-color: var(--kmd-accent); box-shadow: 0 0 16px -4px var(--kmd-glow); }
  aside img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  aside img.logo { object-fit: contain; background: var(--kmd-navigation); }
  .title { padding: 0 10px; font-size: 13px; text-align: center; }
  .flag { position: absolute; top: 6px; right: 6px; padding: 2px 8px; border-radius: 4px; background: var(--kmd-accent-1); color: #fff; font-size: 10px; font-weight: 700; }
  .flag.live { background: var(--kmd-live); color: #06150f; }
  .star { position: absolute; left: 6px; top: 6px; border-radius: 99px; background: rgba(0, 0, 0, 0.6); }
  .none { padding-top: 14px; }
  .detail { display: flex; flex-direction: column; gap: 12px; padding-bottom: 16px; }
  .detail > :not(.hero) { margin-inline: 16px; }
  .hero { position: relative; display: flex; flex: none; align-items: flex-end; justify-content: space-between; gap: 16px; height: clamp(150px, 24vh, 270px); padding: 16px 18px; overflow: hidden; background: var(--kmd-raised); }
  .hero img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: center 30%; }
  .hero::after { content: ""; position: absolute; inset: 0; background: linear-gradient(0deg, rgba(0, 0, 0, 0.88), transparent 70%); }
  .hero > div, .play { position: relative; z-index: 1; }
  .hero h1 { margin: 0; color: #fff; font-size: 26px; }
  .hero p { color: #d8d8e0; font-size: 12.5px; }
  .play { flex: none; padding-inline: 26px; }
  .sub { flex: none; }
  .follow { display: flex; align-items: center; gap: 10px; font-size: 13px; }
  .gear { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr)); gap: 12px; }
  .gear button { display: flex; align-items: center; gap: 22px; min-height: 120px; padding: 14px 24px; border: 0; border-radius: 6px; background: color-mix(in srgb, var(--kmd-ink) 7%, transparent); box-shadow: none; text-align: start; }
  .gear button:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-glow) 20%, transparent); }
  .gear span { display: grid; gap: 4px; min-width: 0; }
  .gear small { color: var(--kmd-muted); }
  .gear .away { color: var(--kmd-muted); }
  h3 { margin-block: 8px 0; font-size: 14px; }
  form { display: grid; justify-items: start; gap: 9px; }
  .folder { display: grid; gap: 4px; justify-self: stretch; }
  .done { color: var(--kmd-live); }
  .setup-steps { padding-inline-start: 1.35rem; margin-block: 0; color: var(--kmd-muted); }
  .setup-steps li + li { margin-top: 4px; }
  .facts { display: grid; gap: 8px; margin-block: 0; }
  .facts div { display: grid; grid-template-columns: 110px minmax(0, 1fr); gap: 10px; }
  .facts dd { margin: 0; font-size: 12px; overflow-wrap: anywhere; }
  dt { color: var(--kmd-muted); font-size: 12px; }
  .row { display: flex; flex-wrap: wrap; gap: 8px; }
  .readings { display: flex; gap: 8px; margin-block: 0; }
  .readings div { min-width: 96px; padding: 10px 14px; border-radius: 6px; background: color-mix(in srgb, var(--kmd-ink) 7%, transparent); text-align: center; }
  .readings dd { margin: 4px 0 0; font-size: 24px; font-family: var(--font-numeric); }
</style>

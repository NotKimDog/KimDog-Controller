<script lang="ts">
  import { GAME_ART as cdn } from "../cdn";
  import Spinner from "../components/Spinner.svelte";
  import { every } from "../ui.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { images } from "../artwork";
  import StoreLogo from "../components/StoreLogo.svelte";
  import TelemetryForward from "../components/TelemetryForward.svelte";
  import TelemetryData from "../components/TelemetryData.svelte";
  import { privacy } from "../privacy.svelte";
  import Star from "../components/Star.svelte";
  import { ordered } from "../favourites.svelte";
  import TelemetryGuide from "../components/TelemetryGuide.svelte";
  import DeviceGlyph from "../components/DeviceGlyph.svelte";
  import DeviceArt from "../components/DeviceArt.svelte";
  import { branded, told, TITLES } from "../device-labels";

  type Integration = {
    id: string; name: string; status: string; notes: string;
    setup_mode: "automatic" | "built_in" | "guided"; setup_steps: string[];
  };
  type Game = { name: string; rank: number; path: string; program: string };
  type Installed = { name: string; executable: string; folder: string; can_launch: boolean; custom_path: boolean; store: string | null };
  type GameConfig = { path: string; games: Game[] };

  let { windows, onNavigate }: { windows: boolean; onNavigate: (page: string) => void } = $props();
  type Device = { name: string; kind: string; connected: boolean };
  let devices = $state<Device[]>([]);
  let followGame = $state(false);
  let tab = $state<"devices" | "guide" | "telemetry">("devices");
  // Wheel base presets, to pick one for the game on show.
  type Preset = { id: string; name: string; category: string };
  let presets = $state<Preset[]>([]);
  let bound = $state<Record<string, string>>({});
  let binding = $state(false);
  let scanned = $state(false);
  const PAGES: Record<string, string> = {
    wheelbase: "wheelbase", wheel: "steering-wheel", pedals: "pedals", shifter: "shifter", handbrake: "handbrake", stalks: "stalks",
  };
  const ORDER = Object.keys(PAGES);
  // Everything plugged in, in the order of the cards along the bottom.
  const gear = $derived(devices.filter((device) => device.connected && (branded(device.name) || told(device.name)))
    .map((device) => ({ ...device, kind: branded(device.name) ? device.kind : told(device.name)! }))
    .filter((device) => device.kind in PAGES)
    .sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind)));
  // The lighting effects KimDog can drive, and which games send each one.
  let effects = $state<{ rule: { effect: string }; played: string[] }[]>([]);
  let config = $state<GameConfig | null>(null);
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
  // The game picked from the list; until then the featured one is on show.
  let chosen = $state<Game | null>(null);
  let forwards = $state<TelemetryForward>();
  // The games whose telemetry arrives over UDP, so it can be passed on.
  const sendsUdp = (id: string) => /^(dirt-|f1-|forza-)|^(beamng-drive|carx-drift-racing-online|lfs|ea-sports-wrc)$/.test(id);

  const key = (name: string) => name.replace(/[®™]/g, "").trim().toLowerCase();
  const integrations = $derived(new Map(supported.map((game) => [key(game.name), game])));
  const installedByName = $derived(new Map(installed.map((game) => [key(game.name), game])));
  const runningKeys = $derived(new Set(running.map(key)));
  // Searching looks through every game, so one that is not installed can still be found.
  function shows(game: Game, which: string) {
    if (which === "installed") return !!search.trim() || installedByName.has(key(game.name));
    if (which === "running") return runningKeys.has(key(game.name));
    return which === "all" || integrations.get(key(game.name))?.status === "available";
  }
  const games = $derived(ordered("games", (config?.games ?? []).filter((game) =>
    key(game.name).includes(key(search)) && shows(game, filter)), (game) => game.name));
  const counts = $derived(Object.fromEntries(["installed", "telemetry", "running", "all"].map((which) =>
    [which, (config?.games ?? []).filter((game) =>
      which === "installed" ? installedByName.has(key(game.name)) : shows(game, which)).length])));
  // The one on show at the top: what is running, else the first of your installed games.
  const featured = $derived(config?.games.find((game) => runningKeys.has(key(game.name)))
    ?? ordered("games", (config?.games ?? []).filter((game) => installedByName.has(key(game.name))), (game) => game.name)[0] ?? null);
  const selected = $derived(chosen ?? featured ?? config?.games[0] ?? null);
  const selectedInstall = $derived(selected ? installedByName.get(key(selected.name)) : undefined);
  const groups = $derived([
    { title: "Installed Games", list: games.filter((game) => installedByName.has(key(game.name))) },
    { title: "Supported Games", list: games.filter((game) => !installedByName.has(key(game.name))) },
  ]);
  const filters = [["installed", "Installed"], ["telemetry", "With Telemetry"], ["running", "Running"], ["all", "All Supported"]] as const;
  const selectedIntegration = $derived(selected ? integrations.get(key(selected.name)) : undefined);
  const supportedHere = $derived(selectedIntegration?.status === "available");
  const driven = $derived(effects.filter((entry) => selectedIntegration && entry.played.includes(selectedIntegration.name)).map((entry) => entry.rule.effect));
  // Every installed game KimDog can set up without help.
  const automatic = $derived(supported.filter((game) =>
    game.status === "available" && game.setup_mode === "automatic" && installedByName.has(key(game.name)))
    .map((game) => ({ game, folder: installedByName.get(key(game.name))!.folder, running: runningKeys.has(key(game.name)) })));

  async function readPresets() {
    const data = await invoke<{ follow_game: boolean; profiles: Preset[]; assignments_by_category: Record<string, Record<string, string>> }>("get_presets");
    followGame = data.follow_game;
    presets = data.profiles.filter((profile) => profile.category === "wheelbase" && !["default", "race", "night", "off"].includes(profile.id));
    bound = data.assignments_by_category.wheelbase ?? {};
  }

  // A preset keeps a list of its games, so picking one edits that list.
  async function bind(game: string, id: string) {
    const previous = bound[game];
    const gamesOf = (preset: string) => Object.keys(bound).filter((name) => bound[name] === preset && name !== game);
    binding = true;
    launchError = "";
    try {
      if (id) await invoke("set_preset_games", { id, games: [...gamesOf(id), game] });
      else if (previous) await invoke("set_preset_games", { id: previous, games: gamesOf(previous) });
      await readPresets();
    } catch (reason) {
      launchError = String(reason);
    } finally {
      binding = false;
    }
  }

  onMount(() => {
    void invoke<GameConfig>("get_game_config").then((data) => config = data).catch((reason) => configError = String(reason));
    void invoke<{ supported_games: Integration[] }>("get_telemetry_status")
      .then((data) => supported = data.supported_games).catch((reason) => statusError = String(reason));
    void refreshRunning();
    void scanInstalled();
    void invoke<{ effects: typeof effects }>("get_rgb_options").then((data) => effects = data.effects).catch(() => {});
    void readPresets().catch(() => {});
    const readDevices = () => invoke<Device[]>("list_devices").then((found) => devices = found).catch(() => {});
    void readDevices();
    const deviceTimer = every(2000, readDevices);
    const runningTimer = every(1500, refreshRunning);
    return () => { runningTimer(); deviceTimer(); };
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

  async function scanInstalled() {
    if (scanning) return;
    scanning = true;
    scanError = "";
    try {
      installed = await invoke<Installed[]>("scan_installed_games");
    } catch (reason) {
      scanError = String(reason);
    } finally {
      scanned = true;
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
    chosen = game;
    launchStatus = "";
    launchError = "";
  }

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

</script>

<div class="games">
  <header class="bar">
    <div class="tabs" role="group" aria-label="Which games to show">
      {#each filters as [value, label] (value)}
        <button type="button" aria-pressed={filter === value} onclick={() => filter = value}>{label}{#if config && scanned}<span>{counts[value]}</span>{/if}</button>
      {/each}
    </div>
    <input class="search" type="search" placeholder="Search All Games" aria-label="Search Games" bind:value={search} />
    <button class="primary" disabled={scanning} aria-busy={scanning} onclick={scanInstalled}>{scanning ? "Scanning…" : "Refresh"}</button>
  </header>

  {#if statusError}<p class="error" role="alert">{privacy.text(statusError)}</p>{/if}
  {#if scanError}<p class="error" role="alert">{privacy.text(scanError)}</p>{/if}
  {#if configError}<p class="error" role="alert">{privacy.text(configError)}</p>{/if}

  {#if !config}
    {#if !configError}<Spinner label="Loading games…" />{/if}
  {:else}
    <div class="split">
      <aside aria-label="Game List">
        {#each groups as group (group.title)}
          {#if group.list.length}
            <h2>{group.title}<span>{group.list.length}</span></h2>
            <ul>
              {#each group.list as game (game.name)}
                {@const name = game.name.trim()}
                {@const image = images[name]}
                {@const isRunning = runningKeys.has(key(name))}
                <li class:on={selected?.name === game.name} class:running={isRunning}>
                  <button class="entry" title={name} aria-current={selected?.name === game.name ? "true" : undefined} onclick={() => choose(game)}>
                    <span class="art">
                      <span class="initials">{initials(name)}</span>
                      {#if image}{#key image.file}<img src={cdn + image.file} class:logo={!image.file.startsWith("steam-")} alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={(event) => fallbackArt(event, image)} />{/key}{/if}
                    </span>
                    <span class="text">
                      <strong>{name}</strong>
                      <span class="tags">
                        {#if isRunning}<span class="tag live">Running</span>{:else if installedByName.has(key(name))}<span class="tag">Installed</span>{/if}
                        {#if installedByName.get(key(name))?.store}<span class="tag"><StoreLogo store={installedByName.get(key(name))?.store} size={12} /></span>{/if}
                        {#if integrations.get(key(name))?.status === "available"}<span class="tag accent">Telemetry</span>{/if}
                      </span>
                    </span>
                  </button>
                  <span class="star"><Star list="games" {name} /></span>
                </li>
              {/each}
            </ul>
          {/if}
        {/each}
        {#if !games.length}
          {#if filter === "installed" && !search && !scanned}
            <Spinner label="Looking for your games…" />
          {:else if filter === "installed" && !search}
            <div class="none"><p>No installed games were found.</p><button onclick={() => filter = "all"}>Show All Supported Games</button></div>
          {:else}
            <p class="none">{filter === "running" && !search ? "No games are running." : "No games match your search."}</p>
          {/if}
        {/if}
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
              <p class="tags">
                <span class="tag" class:live={isRunning}>{isRunning ? "Running Now" : selectedInstall ? "Installed" : "Not Installed"}</span>
                {#if selectedInstall?.store}<span class="tag"><StoreLogo store={selectedInstall.store} size={15} /></span>{/if}
                <span class="tag">{supportedHere ? "Telemetry Supported" : "No Telemetry"}</span>
              </p>
            </div>
            {#if selectedInstall?.can_launch}
              <button class="primary play" aria-busy={launching} onclick={() => launch(game)} disabled={launching || isRunning}>{isRunning ? "Running" : launching ? "Launching…" : "▶ Play"}</button>
            {:else}
              <button class="primary play" disabled={editingPath} onclick={() => editPath(game)}>Set Path</button>
            {/if}
          </header>
          {#if launchStatus}<p role="status">{launchStatus}</p>{/if}
          {#if launchError}<p class="error" role="alert">{privacy.text(launchError)}</p>{/if}

          <div class="tabs sub" role="group" aria-label="About This Game">
            <button type="button" aria-pressed={tab === "devices"} onclick={() => tab = "devices"}>Devices Config</button>
            <button type="button" aria-pressed={tab === "guide"} onclick={() => tab = "guide"}>Telemetry Guide</button>
            <button type="button" aria-pressed={tab === "telemetry"} onclick={() => tab = "telemetry"}>Telemetry Support</button>
          </div>

          {#if tab === "devices"}
            <div class="columns">
              <div class="card">
                <h3>Preset for This Game</h3>
                <label class="preset">Wheel Base Preset
                  <select disabled={binding || !presets.length} value={bound[name] ?? ""} onchange={(event) => bind(name, event.currentTarget.value)}>
                    <option value="">Keep My Current Preset</option>
                    {#each presets as preset (preset.id)}<option value={preset.id}>{preset.name}</option>{/each}
                  </select>
                </label>
                {#if !presets.length}<p>Save a preset on the Base page to choose it here.</p>{/if}
                <label class="follow"><input type="checkbox" checked={followGame} onchange={(event) => follow(event.currentTarget.checked)} /> Switch Preset When a Game Starts</label>
                {#if bound[name] && !followGame}<p>Turn the switch on for this preset to be used.</p>{/if}
              </div>
              <div class="card">
                <h3>Game Files</h3>
                <dl class="facts">
                  <div><dt>Executable</dt><dd>{tidy((selectedInstall ? privacy.path(selectedInstall.executable) : (privacy.enabled ? game.program.split(/[\\/]/).at(-1) : game.program)) || "—")}</dd></div>
                  <div><dt>Install Folder</dt><dd>{tidy(privacy.path(game.path || selectedInstall?.folder || "") || "—")}</dd></div>
                </dl>
                <div class="row">
                  <button disabled={editingPath} onclick={() => editPath(game)}>{selectedInstall ? "Change Path" : "Custom Path"}</button>
                  {#if selectedInstall?.custom_path}<button disabled={editingPath} onclick={() => editPath(game, true)}>Clear Custom Path</button>{/if}
                </div>
              </div>
            </div>
            <h3>Your Controls</h3>
            <div class="gear">
              {#each gear as device (device.kind + device.name)}
                <button onclick={() => onNavigate(PAGES[device.kind])}>
                  <span class="picture">
                    <DeviceArt kind={device.kind} name={device.name}>
                      {#snippet fallback()}<DeviceGlyph kind={device.kind} size={34} />{/snippet}
                    </DeviceArt>
                  </span>
                  <span class="text"><strong>{TITLES[device.kind]}</strong><small>{device.name}</small></span>
                </button>
              {/each}
            </div>
            {#if !gear.length}<p>Plug in your wheel base and controls to see them here.</p>{/if}
          {:else if !supportedHere || !selectedIntegration}
            <p>KimDog Controller has no telemetry reader for this game, so there is nothing to set up, no live readings and no game-driven lights.</p>
          {:else if tab === "guide"}
            {#key game.name}
              <TelemetryGuide game={selectedIntegration} folder={selectedInstall?.folder || game.path || ""} others={automatic}
                {windows} {isRunning} onDone={() => forwards?.reload()} onCheck={() => tab = "telemetry"} />
            {/key}
          {:else}
            {#if driven.length}
              <h3>Lighting Effects This Game Drives</h3>
              <ul class="chips">{#each driven as effect (effect)}<li>{effect}</li>{/each}</ul>
            {/if}
            {#key name}<TelemetryData game={name} running={isRunning} />{/key}
            {#if sendsUdp(selectedIntegration.id)}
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
  :global(main.content:has(> .games)) { display: flex; flex-direction: column; }
  .games { display: flex; flex: 1 1 0; flex-direction: column; gap: 10px; min-height: 440px; padding: 12px 24px 14px; }
  p { margin: 0; color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; }
  .search { width: 260px; margin-left: auto; }
  .tabs { display: flex; gap: 22px; }
  .tabs button { padding: 6px 0 9px; border: 0; border-bottom: 3px solid transparent; border-radius: 0; background: none; box-shadow: none; color: var(--kmd-muted); font-weight: 700; }
  .tabs button:hover:not(:disabled) { background: none; color: var(--kmd-text); }
  .tabs button[aria-pressed="true"] { border-bottom-color: var(--kmd-accent-1); color: var(--kmd-text); }
  .tabs button span { margin-left: 7px; padding: 1px 7px; border-radius: 99px; background: color-mix(in srgb, var(--kmd-ink) 9%, transparent); font-size: 11px; }
  .split { flex: 1; display: grid; grid-template-columns: minmax(270px, 380px) minmax(0, 1fr); gap: 14px; min-height: 0; }
  aside, .detail { min-height: 0; overflow-y: auto; scrollbar-width: thin; border: 1px solid var(--kmd-stroke); border-radius: 12px; background: color-mix(in srgb, var(--kmd-ink) 2.5%, transparent); }
  aside { padding: 2px 10px 10px; }
  aside h2 { display: flex; justify-content: space-between; margin: 12px 4px 8px; color: var(--kmd-muted); font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; }
  aside ul { display: grid; gap: 6px; margin: 0; padding: 0; list-style: none; }
  aside li { position: relative; }
  .entry { display: flex; align-items: center; gap: 12px; width: 100%; padding: 7px 34px 7px 7px; border: 1px solid transparent; border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); box-shadow: none; text-align: left; }
  .entry:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-ink) 9%, transparent); border-color: color-mix(in srgb, var(--kmd-accent) 40%, transparent); }
  li.on .entry { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); box-shadow: 0 0 16px -6px var(--kmd-glow); }
  .art { position: relative; display: grid; flex: none; place-items: center; width: 128px; aspect-ratio: 460 / 215; overflow: hidden; border-radius: 6px; background: var(--kmd-raised); }
  .art img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .art img.logo { object-fit: contain; background: var(--kmd-navigation); }
  .initials { color: var(--kmd-muted); font-size: 13px; font-weight: 700; }
  .text { display: grid; gap: 5px; min-width: 0; }
  .entry strong { display: -webkit-box; overflow: hidden; font-size: 13px; line-height: 1.3; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  .tags { display: flex; flex-wrap: wrap; gap: 5px; }
  .tag { padding: 1px 8px; border-radius: 4px; background: color-mix(in srgb, var(--kmd-ink) 10%, transparent); color: var(--kmd-muted); font-size: 10.5px; font-weight: 700; }
  .tag.accent { background: color-mix(in srgb, var(--kmd-accent-1) 30%, transparent); color: var(--kmd-text); }
  .tag.live { background: var(--kmd-live); color: #06150f; }
  .star { position: absolute; top: 50%; right: 6px; transform: translateY(-50%); }
  .none { display: grid; justify-items: start; gap: 10px; padding: 14px 4px; }
  .detail { display: flex; flex-direction: column; gap: 12px; padding-bottom: 16px; }
  .detail > :global(:not(.hero)) { margin-inline: 18px; }
  .hero { position: relative; display: flex; flex: none; align-items: flex-end; gap: 16px; height: clamp(160px, 26vh, 300px); padding: 18px 20px; overflow: hidden; background: var(--kmd-raised); }
  .hero img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: center 30%; }
  .hero::after { content: ""; position: absolute; inset: 0; background: linear-gradient(0deg, rgba(0, 0, 0, 0.9), transparent 75%); }
  .hero > div, .play { position: relative; z-index: 1; }
  .hero h1 { margin: 0 0 7px; color: #fff; font-size: 30px; text-shadow: 0 2px 10px rgba(0, 0, 0, 0.7); }
  .hero .tag { background: rgba(0, 0, 0, 0.65); color: #e8e8f0; font-size: 11.5px; }
  .hero .tag.live { background: var(--kmd-live); color: #06150f; }
  .play { flex: none; margin-left: auto; padding: 11px 34px; font-size: 15px; }
  .sub { flex: none; border-bottom: 1px solid var(--kmd-stroke); }
  .columns { display: grid; flex: none; grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr)); gap: 10px; }
  .card { display: flex; flex-direction: column; align-items: flex-start; gap: 11px; padding: 14px 16px; border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); }
  h3 { margin: 4px 0 0; font-size: 14px; }
  .card h3 { margin: 0; }
  .preset { display: grid; align-self: stretch; gap: 5px; font-size: 12px; color: var(--kmd-muted); }
  .follow { display: flex; align-items: center; gap: 10px; font-size: 13px; }
  .gear { display: grid; flex: none; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 8px; }
  .gear button { display: flex; align-items: center; gap: 12px; min-width: 0; padding: 8px 12px; border: 1px solid transparent; border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); box-shadow: none; text-align: left; }
  .gear button:hover:not(:disabled) { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); }
  .picture { position: relative; display: block; flex: none; width: 64px; height: 56px; overflow: hidden; }
  .picture > :global(*) { position: absolute; inset: 0; }
  .gear small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--kmd-muted); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-block: 0; padding: 0; list-style: none; }
  .chips li { padding: 4px 11px; border: 1px solid var(--kmd-stroke); border-radius: 99px; font-size: 12px; }
  .facts { display: grid; align-self: stretch; gap: 8px; margin: 0; }
  .facts div { display: grid; grid-template-columns: 100px minmax(0, 1fr); gap: 10px; }
  .facts dd { margin: 0; font-size: 12px; overflow-wrap: anywhere; }
  dt { color: var(--kmd-muted); font-size: 12px; }
  .row { display: flex; flex-wrap: wrap; gap: 8px; }
</style>

<script lang="ts">
  import { briefly } from "../briefly.svelte";
  import { autosave } from "../autosave.svelte";
  import { repeat } from "../ui.svelte";
  import { ordered } from "../favourites.svelte";
  import { privacy } from "../privacy.svelte";
  import ButtonGrid from "../components/ButtonGrid.svelte";
  import GameSetup from "../components/GameSetup.svelte";
  import { GAME_ACTIONS, keyName, truckAction, TRUCKS, type GameKeys } from "../keys";
  import ProfilePicker from "../components/ProfilePicker.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen as heard } from "@tauri-apps/api/event";

  type Binding = { id: string; device: string; label: string; button: number; key: string; mode: string; milliseconds: number; virtual_button: number | null; name: string; game: string; action: string };
  type Settings = { enabled: boolean; game_only: boolean; games: string; bindings: Binding[]; virtual_buttons_enabled: boolean };
  type Press = { sequence: number; device: string; label: string; button: number };
  type View = { settings: Settings; devices: {id:string;name:string;button_count:number}[]; last_press: Press | null; note: string; virtual_status: string; virtual_button_capacity: number | null; required_virtual_buttons: number; keyboard_status: string };
  type Output = "keyboard" | "controller" | "both";
  let { platform }: { platform: string | undefined } = $props();
  const windows = $derived(platform === "Windows");
  const linux = $derived(platform === "Linux");
  const supported = $derived(windows || linux);
  const outputName = $derived(linux ? "Virtual Controller" : "vJoy");
  const outputButtons = $derived(linux ? 56 : 128);

  /** The ways a key can be sent, in everyday words. */
  const MODES: [string, string, string][] = [
    ["Pulse", "Tap Once", "One quick key press each time you press the button."],
    ["Hold", "Hold While Pressed", "The key stays down for as long as the button does."],
    ["Toggle", "On, Then Off", "One press holds the key down, the next lets it go."],
    ["PulseBoth", "Tap on Press and Release", "One tap when you press and another when you let go."],
    ["Press", "Tap Once, Ignore Bounce", "For buttons that sometimes register twice."],
    ["Switch", "Flip Switch", "For switches that stay put: one tap each time it is flipped."],
    ["Selector 1 Sync", "Selector 1, Follows the Truck", "Keeps a switch in step with the game (ATS and ETS2)."],
    ["Selector 2 Sync", "Selector 2, Follows the Truck", "Keeps a switch in step with the game (ATS and ETS2)."],
  ];
  /** The same, short enough to sit beside the key on a card. */
  const SHORT: Record<string, string> = {
    Pulse: "Tap", Hold: "Hold", Toggle: "On / Off", PulseBoth: "Press and Release", Press: "Tap", Switch: "Flip",
    "Selector 1 Sync": "Selector 1", "Selector 2 Sync": "Selector 2",
  };
  const modes = $derived(MODES.filter(([mode]) => windows || !mode.startsWith("Selector")));

  let settings = $state<Settings | null>(null);
  let view = $state<View | null>(null);
  let draft = $state<Binding | null>(null);
  let pristine = $state("");
  let output = $state<Output>("keyboard");
  /** What a game-style bind is waiting for. No button yet means it wants one pressed. */
  type Listening = { button: { device: string; label: string; button: number } | null; since: number };
  let listening = $state<Listening | null>(null);
  let controllerId = $state("");
  let query = $state("");
  let status = $state("");
  briefly(() => status, () => status = "");
  let error = $state("");
  let removed = $state<Binding | null>(null);
  let mirrorSource = $state("");
  let mirroring = $state(false);
  let seen: number | null = null;
  let settingUp = $state(false);
  let everything = $state(false);
  /** Which game's buttons are showing: "" for every game, "trucks" for ATS and ETS2. */
  let map = $state("");
  /** Games given a map here that has nothing in it yet. */
  let added = $state<string[]>([]);
  let games = $state<string[]>([]);
  /** Buttons pressed while here that do nothing yet, so they can be added. */
  let pressed = $state<Press[]>([]);
  /** The button pressed just now, so its card lights up. */
  let lit = $state("");
  let fade: number | undefined;

  const SUGGESTED = ["Horn", "Lights", "High Beam", "Wipers", "Left Indicator", "Right Indicator", "Hazard Lights",
    "Handbrake", "Engine Start and Stop", "Cruise Control", "Change Camera", "Look Back", "Pit Limiter", "Interact"];

  const useKeyboard = $derived(output !== "controller");
  const useController = $derived(output !== "keyboard");
  const usable = $derived(ordered("devices",
    (view?.devices ?? []).filter((item) => item.button_count > 0 && !/vjoy/i.test(item.name)), (item) => item.name));
  /** The connected controller a saved button is on. Its id can change, so its name counts too. */
  const deviceOf = (item: { device: string; label: string }) =>
    (usable.find((device) => device.id === item.device) ?? usable.find((device) => device.name.toLowerCase() === item.label.toLowerCase()))?.id ?? item.device;
  const mapsOn = (device: string) => settings?.bindings.filter((item) => deviceOf(item) === device).length ?? 0;
  // The one chosen, otherwise the one with the most maps, then the most buttons.
  const current = $derived(usable.find((item) => item.id === controllerId)
    ?? [...usable].sort((a, b) => mapsOn(b.id) - mapsOn(a.id) || b.button_count - a.button_count)[0]);
  const saved = $derived(!!draft && !!settings?.bindings.some((item) => item.id === draft!.id));
  const changed = $derived(!!draft && JSON.stringify([draft, output]) !== pristine);
  const mapOf = (game: string) => game.includes("Truck Simulator") ? "trucks" : game;
  const mapName = (id: string) => id === "" ? "Every Game" : id === "trucks" ? "ATS & ETS2" : id;
  const maps = $derived([...new Set(["", "trucks", ...(settings?.bindings.map((item) => item.game) ?? []), ...added])]);
  const onButton = (item: { device: string; label: string; button: number }, device: string, button: number) =>
    item.button === button && deviceOf(item) === device;
  const inMap = (id: string, device: string, button: number) =>
    settings?.bindings.find((item) => item.game === id && onButton(item, device, button));
  /** What a button does on this tab: the game's own, or else the every-game one. */
  const boundTo = (at: { device: string; button: number }) => inMap(map, at.device, at.button) ?? inMap("", at.device, at.button);
  const own = $derived((settings?.bindings ?? []).filter((item) => item.game === map));
  const inForce = $derived([...own, ...(map ? (settings?.bindings ?? []).filter((item) => !item.game
    && !own.some((mine) => onButton(mine, deviceOf(item), item.button))) : [])]);
  const listed = $derived(ordered("mappings", inForce.filter((binding) =>
    !query || (binding.name + " " + binding.label + " " + keyName(keyOf(binding)) + " button " + binding.button).toLowerCase().includes(query.trim().toLowerCase())
  ), (binding) => `${binding.name || binding.label} · Button ${binding.button}`));
  // Under a heading for the controller each is on.
  const groups = $derived([...new Set(listed.map((item) => item.label))].sort().map((label) => ({
    label, items: listed.filter((item) => item.label === label).sort((a, b) => a.button - b.button),
  })));
  const unused = $derived(pressed.filter((press) => !boundTo(press)));
  const everywhere = $derived((settings?.bindings ?? []).filter((item) => !item.game));
  // Buttons set up before there were game tabs are usually for one kind of game.
  const movable = $derived(everywhere.length && !settings?.bindings.some((item) => item.game === "trucks") && (map === "" || map === "trucks"));
  const inherited = $derived(!!draft && draft.game !== map && saved);
  const title = (item: Binding) => item.name || (keyOf(item) ? keyName(keyOf(item)) : `${outputName} ${item.virtual_button}`);

  async function moveToTrucks() {
    if (!settings) return;
    draft = null;
    if (await save({ ...settings, bindings: settings.bindings.map((item) => item.game ? item : { ...item, game: "trucks" }) })) map = "trucks";
  }

  function addGame(name: string) {
    if (!name) return;
    added = [...added, mapOf(name)];
    map = mapOf(name);
    draft = null;
  }

  /** A button doing something else in this game than in the others. */
  function differ() {
    if (draft) draft = { ...draft, id: crypto.randomUUID(), game: map };
  }
  /** The keys each truck game is set to, read from the game's own files. */
  let gameKeys = $state<GameKeys[]>([]);
  let running = $state<string | null>(null);
  const readable = $derived(gameKeys.filter((game) => game.file));
  // The running game's keys, or else the one saved most recently.
  const followed = $derived(readable.find((game) => running?.includes(game.name.split(" ")[0]))
    ?? [...readable].sort((a, b) => (b.saved ?? 0) - (a.saved ?? 0))[0]);
  /** Games with profiles where theirs has not been said yet. */
  const unasked = $derived(gameKeys.filter((game) => game.profiles.length && !game.profile));
  const shortName = (game: GameKeys) => game.id === "ets2" ? "ETS2" : "ATS";
  const profileName = (game: GameKeys) => game.profiles.find((item) => item.id === game.profile)?.name ?? "";
  const actions = $derived(GAME_ACTIONS.filter(([action]) => followed?.keys[action]));
  /** The key a button sends now: the game's, when it follows the game. */
  const keyOf = (item: { key: string; action: string }) => item.action && followed ? followed.keys[item.action] ?? "" : item.key;
  const same = (a: string | undefined, b: string) => !!a && keyName(a) === keyName(b);
  /** The action every game found has on this key, so following it changes nothing today. */
  function actionFor(item: Binding) {
    const matches = actions.filter(([action]) => readable.every((game) => same(game.keys[action], item.key)));
    return (matches.find(([, name]) => name === item.name) ?? matches[0])?.[0];
  }
  const followable = $derived(map === "trucks" ? own.filter((item) => !item.action && item.key && actionFor(item)) : []);
  /** The keys under the walkthrough's control names. */
  const setupKeys = $derived(Object.fromEntries(TRUCKS.flatMap(([name]) => {
    const key = followed?.keys[GAME_ACTIONS.find((item) => item[1] === name)?.[0] ?? ""];
    return key ? [[name, key]] : [];
  })));

  async function followAll() {
    if (!settings) return;
    const found = new Map(followable.map((item) => [item.id, actionFor(item)!]));
    draft = null;
    await save({ ...settings, bindings: settings.bindings.map((item) => found.has(item.id) ? { ...item, action: found.get(item.id)! } : item) });
  }

  function follow(action: string) {
    if (!draft) return;
    const chosen = GAME_ACTIONS.find((item) => item[0] === action);
    draft = chosen
      ? { ...draft, action, key: followed?.keys[action] ?? draft.key, mode: chosen[2], name: draft.name || chosen[1] }
      : { ...draft, action: "" };
  }

  async function readGames() {
    try {
      gameKeys = await invoke<GameKeys[]>("get_game_keys");
      running = (await invoke<{ active_game: string | null }>("get_telemetry_status")).active_game;
    } catch (reason) { error = String(reason); }
  }

  /** The game whose profiles are in the pop-up. */
  let picking = $state("");
  const shown = $derived(gameKeys.find((game) => game.id === picking));
  const ASKED = "asked-game-profiles";

  // Asked once, by itself. After that the buttons beside the tabs open it.
  $effect(() => {
    if (map !== "trucks" || picking || settingUp || listening || !unasked.length || localStorage.getItem(ASKED)) return;
    picking = unasked[0].id;
  });

  function closePicker() {
    localStorage.setItem(ASKED, "1");
    picking = "";
  }

  async function chooseProfile(game: string, profile: string) {
    try {
      error = "";
      await invoke("choose_game_profile", { game, profile });
      await readGames();
      // On to the other game if it has not been asked about yet; the walkthrough asks for itself.
      if (picking) {
        const next = localStorage.getItem(ASKED) ? undefined : unasked[0];
        if (next) picking = next.id;
        else closePicker();
      }
    } catch (reason) { error = String(reason); }
  }

  async function folder(command: "choose_game_folder" | "forget_game_folder", game: string) {
    try {
      error = "";
      await invoke(command, { game });
      await readGames();
    } catch (reason) { error = String(reason); }
  }

  // Mappings whose output is switched off do nothing, so say so.
  const keyboardOff = $derived(!!settings && !settings.enabled && settings.bindings.some((item) => item.key));
  // vJoy as installed has eight buttons, so a fuller map needs Device 1 made bigger.
  const deviceShort = $derived(!!view && (
    (view.virtual_button_capacity != null && view.required_virtual_buttons > view.virtual_button_capacity)
    || /does not exist|turned off/.test(view.virtual_status)));
  let makingDevice = $state(false);
  async function setUpDevice() {
    makingDevice = true; error = "";
    const stop = await heard<string>("app-step", (event) => (status = event.payload));
    try {
      await invoke("set_up_vjoy_device");
      status = "vJoy Device 1 is set up. Restart any game that is already running.";
    } catch (reason) { error = String(reason); }
    finally { stop(); makingDevice = false; }
  }

  const controllerOff = $derived(!!settings && !settings.virtual_buttons_enabled && settings.bindings.some((item) => item.virtual_button));

  const outputsOf = (item: Binding) => [keyOf(item) && `Key ${keyName(keyOf(item))}`, item.virtual_button && `${outputName} button ${item.virtual_button}`].filter(Boolean) as string[];
  // Two physical buttons sending the same thing is usually a slip.
  const clashes = $derived.by(() => {
    const times = new Map<string, number>();
    for (const item of settings?.bindings ?? []) for (const sent of outputsOf(item)) times.set(sent, (times.get(sent) ?? 0) + 1);
    return new Set([...times].filter(([, count]) => count > 1).map(([sent]) => sent));
  });

  function describe(item: Binding) {
    const how = keyOf(item) ? MODES.find(([mode]) => mode === item.mode)?.[1] ?? item.mode : "";
    return outputsOf(item).join(" and ") + (how ? ` · ${how.toLowerCase()}` : "");
  }

  function nextFree() {
    const used = new Set(settings?.bindings.map((item) => item.virtual_button));
    return Array.from({ length: outputButtons }, (_, index) => index + 1).find((number) => !used.has(number)) ?? 1;
  }

  /** Shows what one button does, ready to change. */
  function open(device: string, label: string, button: number) {
    const existing = boundTo({ device, button });
    draft = existing ? { ...existing } : { id: crypto.randomUUID(), device, label, button, key: "", mode: "Pulse", milliseconds: 90, virtual_button: null, name: "", game: map, action: "" };
    output = existing?.virtual_button ? (existing.key ? "both" : "controller") : "keyboard";
    pristine = JSON.stringify([draft, output]);
    controllerId = device;
    listening = null;
    status = "";
    error = "";
  }

  function choose(next: Output) {
    output = next;
    if (draft && next !== "keyboard") draft.virtual_button ??= nextFree();
  }

  async function refresh() {
    try {
      view = await invoke<View>("get_input");
      settings ??= view.settings;
      const press = view.last_press;
      if (seen !== null && press && press.sequence !== seen && !/vjoy/i.test(press.label)) {
        lit = `${press.device} ${press.button}`;
        window.clearTimeout(fade);
        fade = window.setTimeout(() => lit = "", 1200);
        const known = !!boundTo(press);
        if (!known) pressed = [press, ...pressed.filter((item) => item.device !== press.device || item.button !== press.button)].slice(0, 6);
        // The walkthrough takes its own presses. While binding, the press is the answer.
        // Otherwise a free button asks for its key, so binding is two presses.
        if (settingUp) { /* Handled there. */ }
        else if (listening) {
          if (!listening.button || document.hasFocus()) wantKey(press.device, press.label, press.button);
        } else if (!changed) {
          if (!known && document.hasFocus()) wantKey(press.device, press.label, press.button);
          else open(press.device, press.label, press.button);
        }
      }
      seen = press?.sequence ?? 0;
    } catch (reason) { error = String(reason); }
  }

  onMount(() => {
    // Opens on the running game's buttons, or the truck ones when that is all there is.
    void invoke<{ active_game: string | null; supported_games: { name: string }[] }>("get_telemetry_status").then(async (now) => {
      games = now.supported_games.map((game) => game.name).filter((name) => mapOf(name) !== "trucks");
      await refresh();
      if (now.active_game) {
        map = mapOf(now.active_game);
        added = [map];
      } else if (settings?.bindings.some((item) => item.game === "trucks")) map = "trucks";
    }).catch(() => {});
    void refresh();
    void readGames();
    const timer = repeat(refresh, 175);
    const games_timer = repeat(readGames, 2000);
    return () => { timer?.(); games_timer?.(); };
  });

  async function save(next: Settings) {
    try {
      error = "";
      await invoke("save_input", { settings: next });
      settings = next;
      removed = null;
      return true;
    } catch (reason) {
      error = String(reason);
      // Puts the boxes back to what is really saved.
      settings = view ? { ...view.settings } : settings;
      return false;
    }
  }

  /** What the editor would save, once it has enough to be a mapping. */
  function edited(): Binding | null {
    if (!supported || !settings || !draft || !changed || listening) return null;
    const binding = {
      ...draft,
      name: draft.name.trim(),
      key: useKeyboard ? keyOf(draft) || draft.key : "",
      action: useKeyboard && draft.game === "trucks" ? draft.action : "",
      virtual_button: useController ? draft.virtual_button : null,
    };
    if (useKeyboard && !draft.key && !draft.action) return null;
    if (useController && !binding.virtual_button) return null;
    if (!(draft.milliseconds >= 25 && draft.milliseconds <= 1000)) return null;
    return binding;
  }

  /** Mappings removed while a change to them was still waiting to save. */
  const dropped = new Set<string>();
  autosave(edited, () => "", async (binding) => {
    if (!settings || dropped.has(binding.id)) return;
    const current = JSON.stringify(edited()) === JSON.stringify(binding);
    // Saving a mapping turns on the output it needs.
    const enabled = settings.enabled || !!binding.key || !!binding.action;
    const virtual_buttons_enabled = settings.virtual_buttons_enabled || !!binding.virtual_button;
    if (await save({ ...settings, bindings: placed(binding), enabled, virtual_buttons_enabled }) && draft?.id === binding.id) {
      map = binding.game || map;
      // Left as typed, so a name can still be finished.
      if (current) pristine = JSON.stringify([draft, output]);
      status = "Saved";
    }
  // Sent on moving to another button, not when this one is put back as it was.
  }, (binding) => draft?.id !== binding.id);

  /** Every button with this one put in its place. */
  const placed = (binding: Binding) => [
    ...settings!.bindings.filter((item) => item.id !== binding.id
      && !(item.game === binding.game && onButton(item, deviceOf(binding), binding.button))),
    binding,
  ];

  function listen() {
    (document.activeElement as HTMLElement | null)?.blur();
    status = "";
    error = "";
    listening = { button: null, since: Date.now() };
  }

  function wantKey(device: string, label: string, button: number) {
    if (!draft || !onButton(draft, device, button)) open(device, label, button);
    (document.activeElement as HTMLElement | null)?.blur();
    listening = { button: { device, label, button }, since: Date.now() };
  }

  /** A grid click: an empty button starts binding, a bound one opens. */
  function pick(button: number) {
    if (!current) return;
    open(current.id, current.name, button);
    if (!saved) wantKey(current.id, current.name, button);
  }

  /** Saves what was just chosen for the button being bound, straight away. */
  async function bind(chosen: { key: string } | { virtual: true }) {
    if (!settings || !draft || !listening?.button) return;
    const toKey = "key" in chosen;
    const binding = {
      ...draft,
      name: draft.name.trim(),
      key: toKey ? chosen.key : draft.key,
      // A key chosen by hand stops following the game.
      action: toKey ? "" : draft.action,
      virtual_button: toKey ? (output === "keyboard" ? null : draft.virtual_button) : draft.virtual_button ?? nextFree(),
    };
    listening = null;
    const bindings = placed(binding);
    const enabled = settings.enabled || !!binding.key;
    const virtual_buttons_enabled = settings.virtual_buttons_enabled || !!binding.virtual_button;
    if (await save({ ...settings, bindings, enabled, virtual_buttons_enabled })) {
      open(binding.device, binding.label, binding.button);
      status = "Bound";
    }
  }

  async function remove(binding: Binding) {
    dropped.add(binding.id);
    if (!settings) return;
    if (await save({ ...settings, bindings: settings.bindings.filter((item) => item.id !== binding.id) })) {
      if (draft?.id === binding.id) draft = null;
      removed = binding;
    }
  }

  async function undo() {
    if (!settings || !removed) return;
    await save({ ...settings, bindings: [...settings.bindings, removed] });
  }

  async function mirrorController() {
    if (!settings || !mirrorSource || mirroring) return;
    mirroring = true;
    error = "";
    status = "";
    try {
      const added = await invoke<number>("mirror_controller_buttons", { deviceId: mirrorSource });
      view = await invoke<View>("get_input");
      settings = view.settings;
      draft = null;
      status = added ? `${added} ${outputName} buttons assigned.` : "Every button on this controller already has one.";
    } catch (reason) {
      error = String(reason);
    } finally {
      mirroring = false;
    }
  }

  /** What the game walkthrough chose for a button, replacing what it did before. */
  async function assign(press: Press, key: string, name: string, mode: string) {
    if (!settings) return false;
    const old = inMap(map, press.device, press.button);
    const action = map === "trucks" ? GAME_ACTIONS.find((item) => item[1] === name)?.[0] : undefined;
    const binding = {
      id: old?.id ?? crypto.randomUUID(), device: press.device, label: press.label, button: press.button,
      action: action && same(followed?.keys[action], key) ? action : "",
      key, mode, name, milliseconds: old?.milliseconds ?? 90, virtual_button: null, game: map,
    };
    return save({ ...settings, bindings: placed(binding), enabled: true });
  }

  /** Names a saved button, straight away. */
  async function rename(name: string) {
    if (!settings || !draft) return;
    const id = draft.id;
    draft.name = name;
    if (!saved) return;
    const binding = settings.bindings.find((item) => item.id === id)!;
    if (await save({ ...settings, bindings: settings.bindings.map((item) => item.id === id ? { ...binding, name } : item) })) {
      open(binding.device, binding.label, binding.button);
      status = "Saved";
    }
  }

  // Buttons with no name yet whose key the truck games come set to.
  const nameable = $derived(map === "" || map === "trucks" ? inForce.filter((item) => !item.name && !item.action && truckAction(item.key)) : []);

  async function nameFromTrucks() {
    if (!settings) return;
    const ids = new Set(nameable.map((item) => item.id));
    await save({ ...settings, bindings: settings.bindings.map((item) => ids.has(item.id) ? { ...item, name: truckAction(item.key)! } : item) });
  }

  function capture(event: KeyboardEvent) {
    if (!listening) return;
    event.preventDefault();
    if (event.code === "Escape") { listening = null; return; }
    // A button that already sends a key would otherwise answer for you.
    if (!listening.button || event.repeat || Date.now() - listening.since < 400) return;
    void bind({ key: event.code });
  }
</script>

<svelte:window onkeydown={capture} />

<div class="page wide">
  <header>
    <div>
      <h1>Controls</h1>
      <p>Press any button on your rig to add or change it.</p>
    </div>
    <div class="do">
      <button type="button" onclick={listen} disabled={!settings || !supported}>Add a Button</button>
      <button type="button" class="primary" onclick={() => { draft = null; listening = null; settingUp = true; }} disabled={!settings || !supported}>Set Up a Game</button>
    </div>
  </header>
  {#if !supported && platform}<p>Button mapping is available on Windows and Linux.</p>{/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if removed}<p role="status">Removed {removed.name || `button ${removed.button}`}. <button onclick={undo}>Undo</button></p>{/if}
  {#if keyboardOff || controllerOff}
    <p class="banner" role="status">
      {keyboardOff ? "Keyboard" : outputName} output is off, so those mappings do nothing.
      <button onclick={() => settings && save({ ...settings, enabled: settings.enabled || keyboardOff, virtual_buttons_enabled: settings.virtual_buttons_enabled || controllerOff })}>Turn It On</button>
    </p>
  {/if}

  {#if settings}
    <div class="bar">
      <div class="filters" role="group" aria-label="Game">
        {#each maps as id (id)}
          <button type="button" aria-pressed={map === id} onclick={() => { map = id; draft = null; }}>
            {mapName(id)}<span>{settings.bindings.filter((item) => item.game === id).length}</span>
          </button>
        {/each}
        <select aria-label="Add a Game" value="" onchange={(event) => { addGame(event.currentTarget.value); event.currentTarget.value = ""; }}>
          <option value="">+ Add a Game</option>
          {#each games.filter((name) => !maps.includes(name)) as name (name)}<option value={name}>{name}</option>{/each}
        </select>
      </div>
      {#if map === "trucks" && gameKeys.length}
        <div class="filters profile-chips" role="group" aria-label="Game Profiles">
          <!-- Someone with one of the games needs no button for the other. -->
          {#each gameKeys.filter((item) => item.profiles.length || gameKeys.every((other) => !other.profiles.length)) as game (game.id)}
            <button type="button" class:unset={!game.profile} title="The profile KimDog Controller reads your {shortName(game)} keys from" onclick={() => picking = game.id}>
              <small>{shortName(game)}</small> {game.profile ? privacy.text(profileName(game)) : game.profiles.length ? "Choose Profile" : "Not Found"}
            </button>
          {/each}
        </div>
      {/if}
      {#if inForce.length > 8}<input type="search" bind:value={query} placeholder="Search" aria-label="Search Buttons" />{/if}
    </div>

    {#if movable}
      <p class="offer">
        {everywhere.length === 1 ? "1 button works" : `${everywhere.length} buttons work`} in every game. Are these your trucking ones?
        <button type="button" onclick={moveToTrucks}>Move to ATS & ETS2</button>
      </p>
    {/if}
    {#if nameable.length}
      <p class="offer">
        {nameable.length} {nameable.length === 1 ? "button has" : "buttons have"} no name. KimDog Controller can name {nameable.length === 1 ? "it" : "them"} after what the key does in ATS and ETS2.
        <button type="button" onclick={nameFromTrucks}>Name {nameable.length === 1 ? "It" : "Them"}</button>
      </p>
    {/if}

    {#if followable.length}
      <p class="offer">
        {followable.length} {followable.length === 1 ? "button uses a key" : "buttons use keys"} your game has. Follow the game, and changing a key there changes it here.
        <button type="button" onclick={followAll}>Follow the Game</button>
      </p>
    {/if}
    <div class="layout" class:editing={!!draft}>
      <div class="main">
        {#if unused.length}
          <ul class="tiles">
            {#each unused as press (`${press.device} ${press.button}`)}
              <li>
                <button type="button" class="tile new" class:lit={lit === `${press.device} ${press.button}`} onclick={() => wantKey(press.device, press.label, press.button)}>
                  <b>+ Add</b>
                  <span>Button {press.button}</span>
                  <small>{press.label}</small>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
        {#each groups as group (group.label)}
          <h2 class="group">{group.label}</h2>
          <ul class="tiles">
            {#each group.items as binding (binding.id)}
              <li>
                <button type="button" class="tile" class:lit={lit === `${deviceOf(binding)} ${binding.button}`}
                  class:picked={draft?.id === binding.id} onclick={() => open(deviceOf(binding), binding.label, binding.button)}>
                  <b class:unnamed={!binding.name}>{binding.name || "No Name Yet"}</b>
                  <span class="sends">
                    {#if keyOf(binding)}<kbd>{keyName(keyOf(binding))}</kbd><span>{SHORT[binding.mode] ?? binding.mode}</span>{/if}
                    {#if binding.virtual_button}<kbd>{outputName} {binding.virtual_button}</kbd>{/if}
                    <small>Button {binding.button}</small>
                  </span>
                  {#if binding.game !== map}<small>Every Game</small>{/if}
                  {#if binding.action && followed}<small class={keyOf(binding) ? "follows" : "error"}>{keyOf(binding) ? "Follows the Game" : "No Key in the Game"}</small>{/if}
                  {#if binding.game === map && outputsOf(binding).some((sent) => clashes.has(sent))}<small class="error">Another button sends this too</small>{/if}
                </button>
                {#if binding.game === map}<button type="button" class="remove" aria-label="Remove {title(binding)}" onclick={() => remove(binding)}>×</button>{/if}
              </li>
            {/each}
          </ul>
        {/each}
        {#if !listed.length && !unused.length}
          <p class="empty">{query ? "Nothing matches." : `Nothing set up for ${mapName(map)} yet. Press a button on your rig, or set up a game.`}</p>
        {/if}
        {#if current}
          <button type="button" class="all" onclick={() => everything = !everything}>
            {everything ? "Hide the Button Grid" : `Show All ${Math.min(current.button_count, 128)} Buttons`}
          </button>
          {#if everything}
            <ButtonGrid controllers={usable} bindings={inForce.map((item) => ({ ...item, device: deviceOf(item) }))} {current}
              picked={draft && deviceOf(draft) === current?.id ? draft.button : null}
              onController={(id) => { controllerId = id; draft = null; }}
              onPick={pick} />
          {/if}
        {/if}
      </div>

      {#if draft}
        <form class="card editor" onsubmit={(event) => event.preventDefault()}>
          <div class="head">
            <div><h2>{draft.name || `Button ${draft.button}`}</h2><small>Button {draft.button} · {draft.label}</small></div>
            <button type="button" class="remove" aria-label="Close" onclick={() => draft = null}>×</button>
          </div>

          {#if inherited}
            <p class="offer">This works in every game. <button type="button" onclick={differ}>Do Something Else in {mapName(map)}</button></p>
          {/if}
          <label>Used In
            <select bind:value={draft.game}>
              {#each maps as id (id)}<option value={id}>{mapName(id)}</option>{/each}
            </select>
          </label>
          <label>Name <input bind:value={draft.name} maxlength="32" placeholder="Horn" /></label>
          {#if !draft.name}
            <div class="chips">
              {#each SUGGESTED as name (name)}<button type="button" onclick={() => rename(name)}>{name}</button>{/each}
            </div>
          {/if}

          {#if useKeyboard}
            {#if draft.game === "trucks" && actions.length}
              <label>Follow the Game
                <select value={draft.action} onchange={(event) => follow(event.currentTarget.value)}>
                  <option value="">No, Use the Key I Choose</option>
                  {#if draft.action && !actions.some(([action]) => action === draft?.action)}<option value={draft.action}>{GAME_ACTIONS.find((item) => item[0] === draft?.action)?.[1] ?? draft.action}</option>{/if}
                  {#each actions as [action, name] (action)}<option value={action}>{name}</option>{/each}
                </select>
              </label>
            {/if}
            <button type="button" class="key" onclick={() => draft && wantKey(draft.device, draft.label, draft.button)}>
              {keyOf(draft) ? keyName(keyOf(draft)) : draft.action ? "No Key in the Game" : "Click to Bind a Key"}
            </button>
            {#if draft.action && readable.length > 1 && !readable.every((game) => same(game.keys[draft!.action], keyOf(draft!)))}
              <small>{readable.map((game) => `${game.name.startsWith("Euro") ? "ETS2" : "ATS"}: ${game.keys[draft!.action] ? keyName(game.keys[draft!.action]) : "no key"}`).join(", ")}</small>
            {/if}
            <label>How It Presses
              <select bind:value={draft.mode}>
                {#if !modes.some(([mode]) => mode === draft?.mode)}<option value={draft.mode}>{draft.mode}</option>{/if}
                {#each modes as [mode, title] (mode)}<option value={mode}>{title}</option>{/each}
              </select>
              <small>{MODES.find(([mode]) => mode === draft?.mode)?.[2] ?? ""}</small>
            </label>
          {/if}

          <details>
            <summary>More Choices</summary>
            <div class="more">
              <div class="choices" role="group" aria-label="What This Button Sends">
                <button type="button" aria-pressed={output === "keyboard"} onclick={() => choose("keyboard")}>Keyboard Key</button>
                <button type="button" aria-pressed={output === "controller"} onclick={() => choose("controller")}>{outputName} button</button>
                <button type="button" aria-pressed={output === "both"} onclick={() => choose("both")}>Both</button>
              </div>
              {#if useKeyboard}
                <label>Press Length in Milliseconds <input type="number" min="25" max="1000" required bind:value={draft.milliseconds} /></label>
              {/if}
            </div>
          </details>
          {#if useController}
            <label>{outputName} button number
              <input type="number" min="1" max={outputButtons} required bind:value={draft.virtual_button} />
            </label>
          {/if}

          <div class="actions">
            {#if saved}<button type="button" onclick={() => draft && remove(draft)}>Remove</button>{/if}
            <span role="status">{status}</span>
          </div>
        </form>
      {/if}
    </div>

    {#if windows && deviceShort}
      <div class="card">
        <p class="error">vJoy Device 1 needs setting up for these buttons to reach your games.</p>
        <button type="button" class="primary" disabled={makingDevice} onclick={setUpDevice}>{makingDevice ? "Setting Up…" : "Set Up vJoy for Me"}</button>
      </div>
    {/if}

    <details class="card">
      <summary>Options and Setup</summary>
      <fieldset class="options" disabled={!supported}>
        <label><input type="checkbox" checked={settings.enabled} onchange={(event) => settings && save({ ...settings, enabled: event.currentTarget.checked })} /> Send Keyboard Keys</label>
        <label><input type="checkbox" checked={settings.virtual_buttons_enabled} onchange={(event) => settings && save({ ...settings, virtual_buttons_enabled: event.currentTarget.checked })} /> Send {outputName} buttons</label>
        <label><input type="checkbox" checked={settings.game_only} onchange={(event) => settings && save({ ...settings, game_only: event.currentTarget.checked })} /> Only send keys while a game is in front</label>
        <label>Game Programs <input value={settings.games} placeholder="amtrucks, eurotrucks2" onchange={(event) => settings && save({ ...settings, games: event.currentTarget.value })} /></label>
        {#if settings.virtual_buttons_enabled && view?.virtual_status}<p role="status">{view.virtual_status}</p>{/if}
        {#if linux && settings.enabled}<p role="status">{view?.keyboard_status}</p>{/if}
      </fieldset>
      {#if windows}
        <h3>vJoy Device 1</h3>
        <p>Gives it every axis and 128 buttons, replacing how Device 1 is set up now. Windows asks permission.</p>
        <div class="actions start">
          <button type="button" disabled={makingDevice} onclick={setUpDevice}>{makingDevice ? "Setting Up…" : "Set Up vJoy Device 1"}</button>
        </div>
      {/if}
      <h3>Copy a Whole Controller</h3>
      <p>Gives every button on it its own {outputName} button. Keyboard mappings are kept.</p>
      <div class="actions start">
        <select bind:value={mirrorSource} aria-label="Controller to Copy">
          <option value="">Choose a Controller</option>
          {#each usable as device (device.id)}<option value={device.id}>{device.name} · {device.button_count} buttons</option>{/each}
        </select>
        <button type="button" onclick={mirrorController} disabled={!supported || !mirrorSource || mirroring || changed}>{mirroring ? "Copying…" : "Copy Buttons"}</button>
      </div>
    </details>
  {/if}
</div>

{#if shown}
  <div class="listen" role="dialog" aria-modal="true" aria-label="{shown.name} Profile">
    <div class="panel profile-panel">
      <h2>{shown.profiles.length ? `Which profile are you playing in ${shown.name}?` : `${shown.name} Was Not Found`}</h2>
      <p>{shown.profiles.length ? "Each profile has its own keys. KimDog Controller follows the one you pick." : "Choose the game's folder, or its profiles folder."}</p>
      <ProfilePicker game={shown} onChoose={chooseProfile} />
      {#if shown.file}<small>{privacy.text(shown.file)}</small>{/if}
      <div class="do">
        <button type="button" onclick={() => shown && folder("choose_game_folder", shown.id)}>Choose Folder</button>
        {#if shown.chosen_folder}<button type="button" onclick={() => shown && folder("forget_game_folder", shown.id)}>Find It Automatically</button>{/if}
      </div>
      {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
      <button type="button" class="cancel" onclick={closePicker}>{shown.profile ? "Close" : "Not Now"}</button>
    </div>
  </div>
{/if}

{#if settingUp && settings}
  <GameSetup press={view?.last_press ?? null} bindings={own.map((item) => ({ ...item, device: deviceOf(item), key: keyOf(item) }))} keys={setupKeys} {unasked} onProfile={chooseProfile} onBind={assign}
    other={map && map !== "trucks" ? map : ""} onStart={(trucks) => { map = trucks ? "trucks" : map === "trucks" ? "" : map; }}
    onClose={() => settingUp = false} />
{/if}

{#if listening}
  <div class="listen" role="dialog" aria-modal="true" aria-label="Binding">
    <div class="panel">
      <i class="pulse" aria-hidden="true"></i>
      {#if !listening.button}
        <h2>Press a Button on Your Rig</h2>
        <p>Wheel, stalks, shifter or anything else with a button.</p>
      {:else}
        {@const old = boundTo(listening.button)}
        <h2>Press a Key</h2>
        <p>Button {listening.button.button} · {listening.button.label}</p>
        {#if old}<p class="error">Replaces: {describe(old)}</p>{/if}
        <button type="button" onclick={() => bind({ virtual: true })}>Use A {outputName} button instead</button>
      {/if}
      <button type="button" class="cancel" onclick={() => listening = null}>Cancel (Esc)</button>
    </div>
  </div>
{/if}

<style>
  .listen { position: fixed; z-index: 40; inset: 0; display: grid; place-items: center; background: rgba(5, 6, 10, 0.82); }
  .listen .panel { display: grid; justify-items: center; gap: 10px; width: min(440px, 90vw); padding: 34px; text-align: center; border: 1px solid var(--kmd-accent); border-radius: var(--radius); background: var(--kmd-surface); box-shadow: 0 0 60px color-mix(in srgb, var(--kmd-glow) 35%, transparent); }
  .listen h2 { font-size: 24px; }
  .cancel { margin-top: 8px; font-size: 12px; }
  .pulse { width: 46px; height: 46px; border-radius: 50%; background: var(--kmd-accent); animation: pulse 1.1s ease-out infinite; }
  @keyframes pulse { from { box-shadow: 0 0 0 0 color-mix(in srgb, var(--kmd-glow) 70%, transparent); } to { box-shadow: 0 0 0 26px color-mix(in srgb, var(--kmd-glow) 0%, transparent); } }
  header { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; margin-bottom: 14px; }
  h1 { margin: 0; }
  h2 { margin: 0; font-size: 17px; }
  h3 { margin: 16px 0 0; font-size: 14px; }
  p, small { color: var(--kmd-muted); }
  p { margin: 4px 0; }
  .do { display: flex; gap: 8px; }
  .offer { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; margin: 0 0 14px; padding: 10px 14px; border: 1px solid var(--kmd-stroke); border-radius: 12px; font-size: 13px; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 14px; }
  .filters { display: flex; flex-wrap: wrap; gap: 6px; }
  .filters button { display: inline-flex; align-items: center; gap: 8px; font-size: 12.5px; }
  .filters button[aria-pressed="true"] { border-color: var(--kmd-accent); color: var(--kmd-accent); }
  .filters span { min-width: 18px; padding: 0 5px; border-radius: 99px; background: color-mix(in srgb, var(--kmd-ink) 10%, transparent); color: var(--kmd-text); font-size: 11px; }
  .layout { display: grid; grid-template-columns: minmax(0, 1fr); gap: 14px; align-items: start; margin-bottom: 14px; }
  .layout.editing { grid-template-columns: minmax(0, 1fr) 340px; }
  @media (max-width: 1000px) { .layout.editing { grid-template-columns: minmax(0, 1fr); } }
  .main { display: grid; gap: 12px; min-width: 0; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: 10px; margin: 0; }
  .tiles li { position: relative; display: grid; }
  .tile { display: grid; align-content: start; justify-items: start; gap: 4px; min-width: 0; min-height: 92px; padding: 14px 16px; border: 1px solid var(--kmd-stroke); border-radius: 14px; background: color-mix(in srgb, var(--kmd-ink) 3%, transparent); text-align: start; }
  .tile b { max-width: 100%; padding-inline-end: 18px; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; font-size: 18px; line-height: 1.2; }
  .group { margin: 8px 0 -2px; color: var(--kmd-muted); font-size: 11px; letter-spacing: 0.1em; text-transform: uppercase; }
  .tile b.unnamed { color: var(--kmd-muted); font-weight: 600; }
  .sends { display: flex; align-items: center; gap: 10px; width: 100%; margin-top: auto; font-size: 12.5px; }
  .sends small { margin-inline-start: auto; flex: none; }
  kbd { min-width: 28px; padding: 3px 8px; border: 1px solid var(--kmd-stroke-hover); border-bottom-width: 3px; border-radius: 7px; background: var(--kmd-raised); font-family: inherit; font-size: 12.5px; font-weight: 700; text-align: center; white-space: nowrap; }
  .tile small { max-width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--kmd-muted); font-size: 11.5px; }
  .tile.new { border-style: dashed; }
  .tile.picked { border-color: var(--kmd-accent); }
  .tile.lit { border-color: var(--kmd-accent); box-shadow: 0 0 18px -2px var(--kmd-accent); }
  .remove { width: 26px; height: 26px; padding: 0; border: 0; border-radius: 50%; background: none; box-shadow: none; color: var(--kmd-muted); font-size: 18px; line-height: 1; }
  .tiles .remove { position: absolute; top: 8px; right: 8px; }
  .all { justify-self: start; font-size: 12.5px; }
  .empty { padding: 40px 0; text-align: center; }
  .card { margin: 0 0 14px; }
  .profile-chips { margin-inline-start: auto; }
  .profile-chips small { font-weight: 700; }
  .profile-chips .unset { border-color: var(--kmd-accent); }
  .listen .profile-panel { width: min(760px, 92vw); max-height: 86vh; overflow-y: auto; }
  .profile-panel small { overflow-wrap: anywhere; }
  .tile small.follows { color: var(--kmd-live); }
  .layout .card { margin: 0; }
  .editor { display: grid; gap: 14px; position: sticky; top: 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; margin-top: -6px; }
  .chips button { padding: 3px 9px; border-radius: 99px; font-size: 11.5px; }
  .more { display: grid; gap: 12px; margin-top: 10px; }
  label { display: grid; gap: 6px; font-size: 13px; }
  .choices { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .choices button { font-size: 12.5px; padding-inline: 4px; }
  .choices button[aria-pressed="true"] { border-color: var(--kmd-accent); color: var(--kmd-accent); }
  .key { height: 62px; font-size: 18px; font-weight: 700; border-style: dashed; }
  .actions, .head { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .actions span { margin-inline: auto; color: var(--kmd-live); font-size: 12.5px; }
  .actions.start { justify-content: flex-start; margin-top: 8px; }
  ul { list-style: none; padding: 0; }
  .options { display: grid; gap: 10px; justify-items: start; border: 0; padding: 0; margin: 12px 0 0; }
  .options label { display: flex; align-items: center; gap: 8px; }
  summary { cursor: pointer; }
  .banner { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border: 1px solid var(--kmd-warning); border-radius: var(--radius-sm); margin-bottom: 14px; }
  .error { color: var(--kmd-warning); }
</style>

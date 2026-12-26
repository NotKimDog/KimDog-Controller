<script lang="ts">
  import { repeat } from "../ui.svelte";
  import { ordered } from "../favourites.svelte";
  import { privacy } from "../privacy.svelte";
  import ButtonGrid from "../components/ButtonGrid.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Binding = { id: string; device: string; label: string; button: number; key: string; mode: string; milliseconds: number; virtual_button: number | null; name: string };
  type Settings = { enabled: boolean; game_only: boolean; games: string; bindings: Binding[]; virtual_buttons_enabled: boolean };
  type Press = { sequence: number; device: string; label: string; button: number };
  type View = { settings: Settings; devices: {id:string;name:string;button_count:number}[]; last_press: Press | null; note: string; virtual_status: string; virtual_button_capacity: number | null; required_virtual_buttons: number; keyboard_status: string };
  type Output = "keyboard" | "controller" | "both";
  let { platform }: { platform: string | undefined } = $props();
  const windows = $derived(platform === "Windows");
  const linux = $derived(platform === "Linux");
  const supported = $derived(windows || linux);
  const outputName = $derived(linux ? "Virtual controller" : "vJoy");
  const outputButtons = $derived(linux ? 56 : 128);

  /** The ways a key can be sent, in everyday words. */
  const MODES: [string, string, string][] = [
    ["Pulse", "Tap once", "One quick key press each time you press the button."],
    ["Hold", "Hold while pressed", "The key stays down for as long as the button does."],
    ["Toggle", "On, then off", "One press holds the key down, the next lets it go."],
    ["PulseBoth", "Tap on press and release", "One tap when you press and another when you let go."],
    ["Press", "Tap once, ignore bounce", "For buttons that sometimes register twice."],
    ["Switch", "Flip switch", "For switches that stay put: one tap each time it is flipped."],
    ["Selector 1 sync", "Selector 1, follows the truck", "Keeps a switch in step with the game (ATS and ETS2)."],
    ["Selector 2 sync", "Selector 2, follows the truck", "Keeps a switch in step with the game (ATS and ETS2)."],
  ];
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
  let error = $state("");
  let removed = $state<Binding | null>(null);
  let mirrorSource = $state("");
  let mirroring = $state(false);
  let seen: number | null = null;

  const useKeyboard = $derived(output !== "controller");
  const useController = $derived(output !== "keyboard");
  const usable = $derived(ordered("devices",
    (view?.devices ?? []).filter((item) => item.button_count > 0 && !/vjoy/i.test(item.name)), (item) => item.name));
  const mapsOn = (device: string) => settings?.bindings.filter((item) => item.device === device).length ?? 0;
  // The one chosen, otherwise the one with the most maps, then the most buttons.
  const current = $derived(usable.find((item) => item.id === controllerId)
    ?? [...usable].sort((a, b) => mapsOn(b.id) - mapsOn(a.id) || b.button_count - a.button_count)[0]);
  const saved = $derived(!!draft && !!settings?.bindings.some((item) => item.id === draft!.id));
  const changed = $derived(!!draft && JSON.stringify([draft, output]) !== pristine);
  const listed = $derived(ordered("mappings", (settings?.bindings ?? []).filter((binding) =>
    !query || (binding.name + " " + binding.label + " " + binding.key + " button " + binding.button).toLowerCase().includes(query.trim().toLowerCase())
  ), (binding) => `${binding.name || binding.label} · Button ${binding.button}`));
  // Mappings whose output is switched off do nothing, so say so.
  const keyboardOff = $derived(!!settings && !settings.enabled && settings.bindings.some((item) => item.key));
  const controllerOff = $derived(!!settings && !settings.virtual_buttons_enabled && settings.bindings.some((item) => item.virtual_button));

  const keyName = (code: string) => code.replace(/^(Key|Digit)/, "").replace(/([a-z])([A-Z0-9])/g, "$1 $2");
  const outputsOf = (item: Binding) => [item.key && `Key ${keyName(item.key)}`, item.virtual_button && `${outputName} button ${item.virtual_button}`].filter(Boolean) as string[];
  // Two physical buttons sending the same thing is usually a slip.
  const clashes = $derived.by(() => {
    const times = new Map<string, number>();
    for (const item of settings?.bindings ?? []) for (const sent of outputsOf(item)) times.set(sent, (times.get(sent) ?? 0) + 1);
    return new Set([...times].filter(([, count]) => count > 1).map(([sent]) => sent));
  });

  function describe(item: Binding) {
    const how = item.key ? MODES.find(([mode]) => mode === item.mode)?.[1] ?? item.mode : "";
    return outputsOf(item).join(" and ") + (how ? ` · ${how.toLowerCase()}` : "");
  }

  function nextFree() {
    const used = new Set(settings?.bindings.map((item) => item.virtual_button));
    return Array.from({ length: outputButtons }, (_, index) => index + 1).find((number) => !used.has(number)) ?? 1;
  }

  /** Shows what one button does, ready to change. */
  function open(device: string, label: string, button: number) {
    const existing = settings?.bindings.find((item) => item.device === device && item.button === button);
    draft = existing ? { ...existing } : { id: crypto.randomUUID(), device, label, button, key: "", mode: "Pulse", milliseconds: 90, virtual_button: null, name: "" };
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
        // While binding, the press is the answer. Otherwise it opens that
        // button, unless there are unsaved changes.
        if (listening) {
          if (!listening.button) wantKey(press.device, press.label, press.button);
        } else if (!changed) {
          open(press.device, press.label, press.button);
        }
      }
      seen = press?.sequence ?? 0;
    } catch (reason) { error = String(reason); }
  }

  onMount(() => {
    void refresh();
    const timer = repeat(refresh, 175);
    return () => timer?.();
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

  async function saveDraft(event: SubmitEvent) {
    event.preventDefault();
    if (!settings || !draft) return;
    const binding = {
      ...draft,
      name: draft.name.trim(),
      key: useKeyboard ? draft.key : "",
      virtual_button: useController ? draft.virtual_button : null,
    };
    if (useController && !binding.virtual_button) return;
    const bindings = saved
      ? settings.bindings.map((item) => item.id === binding.id ? binding : item)
      : [...settings.bindings, binding];
    // Saving a mapping turns on the output it needs.
    const enabled = settings.enabled || useKeyboard;
    const virtual_buttons_enabled = settings.virtual_buttons_enabled || useController;
    if (await save({ ...settings, bindings, enabled, virtual_buttons_enabled })) {
      open(binding.device, binding.label, binding.button);
      status = "Saved";
    }
  }

  function listen() {
    (document.activeElement as HTMLElement | null)?.blur();
    status = "";
    error = "";
    listening = { button: null, since: Date.now() };
  }

  function wantKey(device: string, label: string, button: number) {
    if (!draft || draft.device !== device || draft.button !== button) open(device, label, button);
    (document.activeElement as HTMLElement | null)?.blur();
    listening = { button: { device, label, button }, since: Date.now() };
  }

  /** A grid click: an empty button starts binding, a bound one opens. */
  function pick(button: number) {
    if (!current) return;
    open(current.id, current.name, button);
    if (!saved) wantKey(current.id, current.name, button);
  }

  const boundTo = (at: { device: string; button: number }) =>
    settings?.bindings.find((item) => item.device === at.device && item.button === at.button);

  /** Saves what was just chosen for the button being bound, straight away. */
  async function bind(chosen: { key: string } | { virtual: true }) {
    if (!settings || !draft || !listening?.button) return;
    const toKey = "key" in chosen;
    const binding = {
      ...draft,
      name: draft.name.trim(),
      key: toKey ? chosen.key : draft.key,
      virtual_button: toKey ? (output === "keyboard" ? null : draft.virtual_button) : draft.virtual_button ?? nextFree(),
    };
    listening = null;
    const exists = settings.bindings.some((item) => item.id === binding.id);
    const bindings = exists
      ? settings.bindings.map((item) => item.id === binding.id ? binding : item)
      : [...settings.bindings, binding];
    const enabled = settings.enabled || !!binding.key;
    const virtual_buttons_enabled = settings.virtual_buttons_enabled || !!binding.virtual_button;
    if (await save({ ...settings, bindings, enabled, virtual_buttons_enabled })) {
      open(binding.device, binding.label, binding.button);
      status = "Bound";
    }
  }

  async function remove(binding: Binding) {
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
      <h1>Button mapping</h1>
      <p>Press a button on your rig, then choose what it does.</p>
    </div>
    <button type="button" class="primary" onclick={listen} disabled={!settings || !supported}>Bind a button</button>
  </header>
  {#if !supported && platform}<p>Button mapping is available on Windows and Linux.</p>{/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if removed}<p role="status">Removed {removed.name || `button ${removed.button}`}. <button onclick={undo}>Undo</button></p>{/if}
  {#if keyboardOff || controllerOff}
    <p class="banner" role="status">
      {keyboardOff ? "Keyboard" : outputName} output is off, so those mappings do nothing.
      <button onclick={() => settings && save({ ...settings, enabled: settings.enabled || keyboardOff, virtual_buttons_enabled: settings.virtual_buttons_enabled || controllerOff })}>Turn it on</button>
    </p>
  {/if}

  {#if settings}
    <div class="layout">
      <ButtonGrid controllers={usable} bindings={settings.bindings} {current}
        picked={draft && draft.device === current?.id ? draft.button : null}
        onController={(id) => { controllerId = id; draft = null; }}
        onPick={pick} />

      {#if draft}
        <form class="card editor" onsubmit={saveDraft}>
          <div><h2>Button {draft.button}</h2><small>{draft.label}</small></div>

          <div class="choices" role="group" aria-label="What this button sends">
            <button type="button" aria-pressed={output === "keyboard"} onclick={() => choose("keyboard")}>Keyboard key</button>
            <button type="button" aria-pressed={output === "controller"} onclick={() => choose("controller")}>{outputName} button</button>
            <button type="button" aria-pressed={output === "both"} onclick={() => choose("both")}>Both</button>
          </div>

          {#if useKeyboard}
            <button type="button" class="key" onclick={() => draft && wantKey(draft.device, draft.label, draft.button)}>
              {draft.key ? keyName(draft.key) : "Click to bind a key"}
            </button>
            <label>How it presses
              <select bind:value={draft.mode}>
                {#if !modes.some(([mode]) => mode === draft?.mode)}<option value={draft.mode}>{draft.mode}</option>{/if}
                {#each modes as [mode, title] (mode)}<option value={mode}>{title}</option>{/each}
              </select>
              <small>{MODES.find(([mode]) => mode === draft?.mode)?.[2] ?? ""}</small>
            </label>
          {/if}

          {#if useController}
            <label>{outputName} button number
              <input type="number" min="1" max={outputButtons} required bind:value={draft.virtual_button} />
            </label>
          {/if}

          <label>Name, optional <input bind:value={draft.name} maxlength="32" placeholder="Horn" /></label>

          {#if useKeyboard}
            <details>
              <summary>Fine tuning</summary>
              <label>Press length in milliseconds <input type="number" min="25" max="1000" required bind:value={draft.milliseconds} /></label>
            </details>
          {/if}

          <div class="actions">
            {#if saved}<button type="button" onclick={() => draft && remove(draft)}>Remove</button>{/if}
            <span role="status">{status}</span>
            <button class="primary" disabled={!supported || !changed || (useKeyboard && !draft.key)}>Save</button>
          </div>
        </form>
      {:else}
        <section class="card editor prompt">
          <h2>Press any button</h2>
          <p>Or click one in the grid. It opens here.</p>
          {#if status}<p role="status">{status}</p>{/if}
        </section>
      {/if}
    </div>

    {#if settings.bindings.length}
      <section class="card">
        <div class="head"><h2>Your mappings</h2>
          {#if settings.bindings.length > 8}<input type="search" bind:value={query} placeholder="Search" aria-label="Search mappings" />{/if}
        </div>
        <ul>
          {#each listed as binding (binding.id)}
            <li>
              <button type="button" class="row" onclick={() => open(binding.device, binding.label, binding.button)}>
                <strong>{binding.name || `Button ${binding.button}`}</strong>
                <span>{binding.label}{binding.name ? ` · button ${binding.button}` : ""}</span>
                <span>{describe(binding)}</span>
                {#if outputsOf(binding).some((sent) => clashes.has(sent))}<span class="error">Another button sends this too</span>{/if}
              </button>
              <button type="button" onclick={() => remove(binding)}>Remove</button>
            </li>
          {:else}<li>Nothing matches.</li>{/each}
        </ul>
      </section>
    {/if}

    <details class="card">
      <summary>Options and setup</summary>
      <fieldset class="options" disabled={!supported}>
        <label><input type="checkbox" checked={settings.enabled} onchange={(event) => settings && save({ ...settings, enabled: event.currentTarget.checked })} /> Send keyboard keys</label>
        <label><input type="checkbox" checked={settings.virtual_buttons_enabled} onchange={(event) => settings && save({ ...settings, virtual_buttons_enabled: event.currentTarget.checked })} /> Send {outputName} buttons</label>
        <label><input type="checkbox" checked={settings.game_only} onchange={(event) => settings && save({ ...settings, game_only: event.currentTarget.checked })} /> Only send keys while a game is in front</label>
        <label>Game programs <input value={settings.games} placeholder="amtrucks, eurotrucks2" onchange={(event) => settings && save({ ...settings, games: event.currentTarget.value })} /></label>
        {#if settings.virtual_buttons_enabled && view?.virtual_status}<p role="status">{view.virtual_status}</p>{/if}
        {#if linux && settings.enabled}<p role="status">{view?.keyboard_status}</p>{/if}
      </fieldset>
      <h3>Copy a whole controller</h3>
      <p>Gives every button on it its own {outputName} button. Keyboard mappings are kept.</p>
      <div class="actions start">
        <select bind:value={mirrorSource} aria-label="Controller to copy">
          <option value="">Choose a controller</option>
          {#each usable as device (device.id)}<option value={device.id}>{device.name} · {device.button_count} buttons</option>{/each}
        </select>
        <button type="button" onclick={mirrorController} disabled={!supported || !mirrorSource || mirroring || changed}>{mirroring ? "Copying…" : "Copy buttons"}</button>
      </div>
      {#if windows && view?.virtual_button_capacity != null && view.required_virtual_buttons > view.virtual_button_capacity}
        <p class="error">In Configure vJoy, set Device 1 to at least {view.required_virtual_buttons} buttons, then restart KimDog and the game.</p>
      {/if}
    </details>
  {/if}
</div>

{#if listening}
  <div class="listen" role="dialog" aria-modal="true" aria-label="Binding">
    <div class="panel">
      <i class="pulse" aria-hidden="true"></i>
      {#if !listening.button}
        <h2>Press a button on your rig</h2>
        <p>Wheel, stalks, shifter or anything else with a button.</p>
      {:else}
        {@const old = boundTo(listening.button)}
        <h2>Press a key</h2>
        <p>Button {listening.button.button} · {listening.button.label}</p>
        {#if old}<p class="error">Replaces: {describe(old)}</p>{/if}
        <button type="button" onclick={() => bind({ virtual: true })}>Use a {outputName} button instead</button>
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
  p, small, li span { color: var(--kmd-muted); }
  p { margin: 4px 0; }
  .layout { display: grid; grid-template-columns: minmax(0, 1fr) 340px; gap: 14px; align-items: start; margin-bottom: 14px; }
  @media (max-width: 1000px) { .layout { grid-template-columns: minmax(0, 1fr); } }
  .card { margin: 0 0 14px; }
  .layout .card { margin: 0; }
  .editor { display: grid; gap: 14px; position: sticky; top: 0; }
  .prompt { justify-items: center; text-align: center; padding-block: 48px; }
  label { display: grid; gap: 6px; font-size: 13px; }
  .choices { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .choices button { font-size: 12.5px; padding-inline: 4px; }
  .choices button[aria-pressed="true"] { border-color: var(--kmd-accent); color: var(--kmd-accent); }
  .key { height: 62px; font-size: 18px; font-weight: 700; border-style: dashed; }
  .actions, .head { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .actions span { margin-inline: auto; color: var(--kmd-live); font-size: 12.5px; }
  .actions.start { justify-content: flex-start; margin-top: 8px; }
  ul { list-style: none; margin: 10px 0 0; padding: 0; display: grid; gap: 6px; }
  li { display: flex; align-items: center; gap: 8px; }
  .row { flex: 1; display: grid; grid-template-columns: 1fr 1.4fr 1.6fr auto; gap: 12px; align-items: center; text-align: left; min-width: 0; font-size: 12.5px; }
  .options { display: grid; gap: 10px; justify-items: start; border: 0; padding: 0; margin: 12px 0 0; }
  .options label { display: flex; align-items: center; gap: 8px; }
  summary { cursor: pointer; }
  .banner { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border: 1px solid var(--kmd-warning); border-radius: var(--radius-sm); margin-bottom: 14px; }
  .error { color: var(--kmd-warning); }
</style>

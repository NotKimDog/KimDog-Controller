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
  let { platform }: { platform: string | undefined } = $props();
  const windows = $derived(platform === "Windows");
  const linux = $derived(platform === "Linux");
  const supported = $derived(windows || linux);
  const outputName = $derived(linux ? "Virtual controller" : "vJoy");
  const outputButtons = $derived(linux ? 56 : 128);
  let settings = $state<Settings | null>(null);
  let view = $state<View | null>(null);
  let draft = $state<Binding | null>(null);
  let mirrorSource = $state("");
  let mirroring = $state(false);
  let destination = $state<"keyboard" | "controller" | "both">("keyboard");
  const useKeyboard = $derived(destination !== "controller");
  const useController = $derived(destination !== "keyboard");
  const keyboardModes = $derived(windows
    ? ["Pulse", "Hold", "Toggle", "PulseBoth", "Press", "Switch", "Selector 1 sync", "Selector 2 sync"]
    : ["Pulse", "Hold", "Toggle", "PulseBoth", "Press", "Switch"]);
  let status = $state("");
  let query = $state("");
  let controllerFilter = $state("");
  const filtered = $derived(ordered("mappings", (settings?.bindings ?? []).filter((binding) =>
    (!controllerFilter || controllerFilter === binding.device) &&
    (!query || (binding.name + " " + binding.label + " " + binding.key + " " + binding.mode + " " + binding.button).toLowerCase().includes(query.trim().toLowerCase()))
  ), (binding) => `${binding.name || binding.label} · Button ${binding.button}`));
  const controllers = $derived(Array.from(new Map((settings?.bindings ?? []).map((binding) => [binding.device, binding.label])).entries()));
  let error = $state("");
  let removed = $state<Binding | null>(null);
  // Two physical buttons sending the same thing is usually a slip.
  const clashes = $derived.by(() => {
    const seen = new Map<string, number>();
    const outputs = (item: Binding) => [item.key && `key ${item.key}`, item.virtual_button && `${outputName} button ${item.virtual_button}`].filter(Boolean) as string[];
    for (const item of settings?.bindings ?? []) for (const output of outputs(item)) seen.set(output, (seen.get(output) ?? 0) + 1);
    return new Set([...seen].filter(([, count]) => count > 1).map(([output]) => output));
  });
  const clashOf = (item: Binding) => [item.key && `key ${item.key}`, item.virtual_button && `${outputName} button ${item.virtual_button}`]
    .filter((output): output is string => !!output && clashes.has(output));

  async function remove(binding: Binding) {
    if (!settings) return;
    await save({ ...settings, bindings: settings.bindings.filter((item) => item.id !== binding.id) });
    if (!error) removed = binding;
  }

  async function undo() {
    if (!settings || !removed) return;
    await save({ ...settings, bindings: [...settings.bindings, removed] });
    if (!error) removed = null;
  }

  function reveal(node: HTMLElement) {
    node.scrollIntoView({ behavior: "smooth", block: "nearest" });
  }

  onMount(() => {
    void refresh();
    const timer = repeat(refresh, 175);
    return () => timer?.();
  });

  async function refresh() {
    try {
      view = await invoke<View>("get_input");
      settings ??= view.settings;
    } catch (reason) { error = String(reason); }
  }

  function edit(binding?: Binding) {
    draft = binding ? { ...binding } : { id: crypto.randomUUID(), device: "", label: "", button: 1, key: "", mode: "Pulse", milliseconds: 90, virtual_button: null, name: "" };
    destination = binding?.virtual_button
      ? (binding.key ? "both" : "controller")
      : "keyboard";
    status = "";
  }

  async function mirrorController() {
    if (!settings || !mirrorSource || mirroring) return;
    mirroring = true;
    error = "";
    status = "";
    try {
      const added = await invoke<number>("mirror_controller_buttons", { deviceId: mirrorSource });
      const latest = await invoke<View>("get_input");
      view = latest;
      settings.bindings = latest.settings.bindings;
      status = added ? `${added} virtual button assignments saved.` : "All buttons on this controller already have virtual assignments.";
    } catch (reason) {
      error = String(reason);
    } finally {
      mirroring = false;
    }
  }

  async function save(next: Settings) {
    try {
      error = "";
      await invoke("save_input", { settings: next });
      settings = next;
      status = "Saved.";
      removed = null;
      draft = null;
    } catch (reason) { error = String(reason); }
  }

  // Opens the editor for a button picked on the live grid.
  function pick(controller: { id: string; name: string }, button: number) {
    const existing = settings?.bindings.find((item) => item.device === controller.id && item.button === button);
    if (draft && draft.device === controller.id && draft.button === button) return;
    document.querySelector(".editor")?.scrollIntoView({ behavior: "smooth", block: "nearest" });
    edit(existing);
    if (!existing && draft) Object.assign(draft, { device: controller.id, label: controller.name, button });
  }

  function saveDraft(event: SubmitEvent) {
    event.preventDefault();
    if (!settings || !draft) return;
    const binding = {
      ...draft,
      name: draft.name.trim(),
      key: useKeyboard ? draft.key.trim() : "",
      virtual_button: useController ? draft.virtual_button : null,
    };
    if (useKeyboard && (!binding.key || (linux && !keyboardModes.includes(binding.mode)))) {
      error = "Choose a keyboard key and a supported keyboard mode.";
      return;
    }
    if (useController && !binding.virtual_button) return;
    const bindings = settings.bindings.some((item) => item.id === binding.id)
      ? settings.bindings.map((item) => item.id === binding.id ? binding : item)
      : [...settings.bindings, binding];
    void save({...settings, bindings});
  }

  function useLastPress() {
    const press = view?.last_press;
    if (!draft || !press) return;
    draft.device = press.device;
    draft.label = press.label;
    draft.button = press.button;
  }

  function capture(event: KeyboardEvent) {
    if (!draft || event.code === "Tab" || event.code === "Escape") return;
    event.preventDefault();
    draft.key = event.code;
  }
</script>

<svelte:window onkeydown={(event) => { if (event.key === "Escape" && !document.querySelector("dialog[open]")) draft = null; }} />

<div class="page">
  <header><div><h1>Button map</h1><p>{view?.note ?? "Finding controllers…"}</p></div>
    <button class="primary" onclick={() => edit()} disabled={!settings || !supported}>Add mapping</button>
  </header>
  {#if !supported && platform}<p>Controller mapping is available on Windows and Linux.</p>{/if}
  {#if view?.last_press}<p>Last input: {view.last_press.label} · Button {view.last_press.button}</p>{/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if status}<p role="status">{status}</p>{/if}
  {#if removed}<p role="status">Deleted {removed.name || "button " + removed.button}. <button onclick={undo}>Undo</button></p>{/if}
  {#if settings}
    <ButtonGrid controllers={view?.devices ?? []} bindings={settings.bindings} onPick={pick} />
    <fieldset class="card options" disabled={!supported}>
      <label><input type="checkbox" bind:checked={settings.enabled} /> Enable keyboard output</label>
      <label><input type="checkbox" bind:checked={settings.virtual_buttons_enabled} /> Enable {linux ? "virtual controller" : "vJoy"} buttons</label>
      <label><input type="checkbox" bind:checked={settings.game_only} /> Only send keyboard input to a foreground game</label>
      <label>Game executables <input bind:value={settings.games} placeholder="amtrucks, eurotrucks2" /></label>
      <button onclick={() => settings && save(settings)}>Save settings</button>
      {#if settings.virtual_buttons_enabled}<p role="status">{view?.virtual_status}</p>{/if}
      {#if linux && settings.enabled}<p role="status">{view?.keyboard_status}</p>{/if}
    </fieldset>
    <section class="card mirror">
      <h2>Mirror a controller</h2>
      <p>Assign every reported button to an unused {outputName} button. Existing keyboard bindings are kept.</p>
      <div class="actions">
        <label>Physical controller
          <select bind:value={mirrorSource}>
            <option value="">Choose a controller</option>
            {#each ordered("devices", view?.devices.filter((device) => device.button_count > 0 && !/vjoy/i.test(device.name)) ?? [], (device) => device.name) as device (device.id)}
              <option value={device.id}>{device.name} · {device.button_count} buttons</option>
            {/each}
          </select>
        </label>
        <button onclick={mirrorController} disabled={!mirrorSource || mirroring || !!draft}>{mirroring ? "Mirroring…" : "Mirror buttons"}</button>
      </div>
      {#if view?.required_virtual_buttons}
        <p>This setup needs at least {view.required_virtual_buttons} virtual buttons.</p>
      {/if}
      {#if windows && view?.virtual_button_capacity != null}
        <p>vJoy Device 1 has {view.virtual_button_capacity} buttons configured.</p>
        {#if view.required_virtual_buttons > view.virtual_button_capacity}
          <p class="error">In Configure vJoy, set Device 1 to at least {view.required_virtual_buttons} buttons, then restart KimDog and the game.</p>
        {/if}
      {:else if windows && view?.required_virtual_buttons}
        <p>Enable vJoy buttons above and save to check Device 1’s configured capacity.</p>
      {/if}
    </section>
    {#if draft}
      <form class="card editor" onsubmit={saveDraft} use:reveal>
        <h2>{settings.bindings.some((item) => item.id === draft?.id) ? "Edit mapping" : "New mapping"}</h2>
        <label>Name <input bind:value={draft.name} maxlength="32" placeholder="Horn" /></label>
        <label>Controller
          <select required bind:value={draft.device} onchange={(event) => {
            if (draft) draft.label = view?.devices.find((item) => item.id === event.currentTarget.value)?.name ?? draft.label;
          }}>
            <option value="">Choose a connected controller</option>
            {#if draft.device && !view?.devices.some((device) => device.id === draft?.device)}
              <option value={draft.device}>{draft.label} (disconnected)</option>
            {/if}
            {#each ordered("devices", view?.devices ?? [], (device) => device.name) as device (device.id)}<option value={device.id}>{device.name}</option>{/each}
          </select>
        </label>
        <label>Button <input type="number" min="1" max="128" required bind:value={draft.button} /></label>
        {#if view?.last_press}<button type="button" onclick={useLastPress}>Use last input</button>{/if}
        <label>Output
          <select bind:value={destination}>
            <option value="keyboard">Keyboard key</option>
            <option value="controller">{outputName} button</option>
            <option value="both">Keyboard and controller</option>
          </select>
        </label>
        {#if useKeyboard}
          <label>Keyboard key <input required bind:value={draft.key} onkeydown={capture} placeholder="Press a key, e.g. Q" /></label>
          <label>Mode <select bind:value={draft.mode}>
            {#if !keyboardModes.includes(draft.mode)}<option value={draft.mode}>{draft.mode} · unavailable on this platform</option>{/if}
            <option value="Pulse">Pulse</option><option value="Hold">Hold</option><option value="Toggle">Toggle</option>
            <option value="PulseBoth">Pulse on press and release</option><option value="Press">Press</option><option value="Switch">Switch</option>
            {#if windows}
              <option value="Selector 1 sync">Selector 1 (SCS telemetry)</option><option value="Selector 2 sync">Selector 2 (SCS telemetry)</option>
            {/if}
          </select></label>
          <label>Pulse length <input type="number" min="25" max="1000" required bind:value={draft.milliseconds} /> ms</label>
        {/if}
        {#if useController}
          <label>{outputName} button <input type="number" min="1" max={outputButtons} required bind:value={draft.virtual_button} /></label>
        {/if}
        <div class="actions"><button type="button" onclick={() => { draft = null; }}>Cancel</button>
          <button class="primary">Save mapping</button></div>
      </form>
    {/if}
    <div class="filters">
      <label>Find mappings <input type="search" bind:value={query} /></label>
      <label>Controller <select bind:value={controllerFilter}><option value="">All controllers</option>
        {#each ordered("devices", controllers, ([, name]) => name) as [id, name]}<option value={id}>{name}</option>{/each}
      </select></label>
    </div>
    <div class="cards">
      {#each filtered as binding (binding.id)}
        <section class="card binding">
          <div><strong>{binding.name ? `${binding.name} · ` : ""}{binding.label} · Button {binding.button}</strong><p>{binding.key ? `${binding.key} · ${binding.mode}` : ""}{binding.virtual_button ? `${binding.key ? " · " : ""}${outputName} button ${binding.virtual_button}` : ""}{binding.key && !keyboardModes.includes(binding.mode) ? " (legacy, output pending)" : ""}</p></div>
          {#if clashOf(binding).length}<p class="error">Also sent by another button: {clashOf(binding).join(", ")}</p>{/if}
          <div class="actions"><button onclick={() => edit(binding)}>Edit</button><button onclick={() => remove(binding)}>Delete</button></div>
        </section>
      {:else}<p>{settings.bindings.length ? "No mappings match this filter." : "No mappings saved. Add a mapping and enter its button number."}</p>{/each}
    </div>
  {/if}
</div>
<style>
  header, .binding, .actions { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  h1 { margin: 0; }
  p { color: var(--kmd-muted); margin-top: 4px; }
  .card { margin-top: 10px; }
  .mirror { display: grid; gap: 8px; }
  .mirror .actions { justify-content: flex-start; }
  .filters { display: flex; gap: 12px; flex-wrap: wrap; margin-top: 16px; }
  .options, .editor { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; }
  .editor h2 { width: 100%; }
  .editor .actions { width: 100%; justify-content: end; }
  label { display: flex; align-items: center; gap: 8px; }
  input[type="number"] { width: 80px; }
  .error { color: var(--kmd-warning); }
</style>

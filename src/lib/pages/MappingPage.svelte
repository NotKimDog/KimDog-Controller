<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Binding = { id: string; device: string; label: string; button: number; key: string; mode: string; milliseconds: number };
  type Settings = { enabled: boolean; game_only: boolean; games: string; bindings: Binding[] };
  type Press = { sequence: number; device: string; label: string; button: number };
  type VirtualPedals = { enabled: boolean; axes: { source: string; invert: boolean }[] };
  type Axis = { id: string; device: string; name: string; min: number; max: number };
  type View = { settings: Settings & { virtual_pedals: VirtualPedals }; axes: Axis[]; virtual_status: string; devices: {id:string;name:string}[]; last_press: Press | null; note: string };
  let { windows }: { windows: boolean } = $props();
  let settings = $state<Settings | null>(null);
  let pedals = $state<VirtualPedals | null>(null);
  let savingPedals = $state(false);
  const validAxes = $derived(view?.axes.filter((axis) => axis.max > axis.min) ?? []);
  const pedalLabels = ["Throttle (X)", "Brake (Y)", "Clutch (Z)"];
  let view = $state<View | null>(null);
  let draft = $state<Binding | null>(null);
  let status = $state("");
  let query = $state("");
  let controllerFilter = $state("");
  const filtered = $derived((settings?.bindings ?? []).filter((binding) =>
    (!controllerFilter || controllerFilter === binding.device) &&
    (!query || (binding.label + " " + binding.key + " " + binding.mode + " " + binding.button).toLowerCase().includes(query.trim().toLowerCase()))
  ));
  const controllers = $derived(Array.from(new Map((settings?.bindings ?? []).map((binding) => [binding.device, binding.label])).entries()));
  let error = $state("");

  onMount(() => {
    void refresh();
    const timer = window.setInterval(refresh, 175);
    return () => window.clearInterval(timer);
  });

  async function refresh() {
    try {
      view = await invoke<View>("get_input");
      settings ??= view.settings;
      pedals ??= structuredClone($state.snapshot(view.settings.virtual_pedals));
    } catch (reason) { error = String(reason); }
  }

  async function savePedals(event: SubmitEvent) {
    event.preventDefault();
    if (!pedals || savingPedals) return;
    savingPedals = true;
    error = "";
    status = "";
    try {
      await invoke("save_virtual_pedals", { pedals: $state.snapshot(pedals) });
      status = "vJoy pedal assignments saved.";
    } catch (reason) {
      error = String(reason);
    } finally {
      savingPedals = false;
    }
  }

  function edit(binding?: Binding) {
    draft = binding ? { ...binding } : { id: crypto.randomUUID(), device: "", label: "", button: 1, key: "", mode: "Pulse", milliseconds: 90 };
    status = "";
  }

  async function save(next: Settings) {
    try {
      error = "";
      await invoke("save_input", { settings: next });
      settings = next;
      status = "Saved input-mapping.ini.";
      draft = null;
    } catch (reason) { error = String(reason); }
  }

  function saveDraft(event: SubmitEvent) {
    event.preventDefault();
    if (!settings || !draft) return;
    const bindings = settings.bindings.some((item) => item.id === draft?.id)
      ? settings.bindings.map((item) => item.id === draft?.id ? {...draft!} : item)
      : [...settings.bindings, {...draft}];
    void save({...settings, bindings});
  }

  function capture(event: KeyboardEvent) {
    if (!draft || event.code === "Tab" || event.code === "Escape") return;
    event.preventDefault();
    draft.key = event.code;
  }
</script>

<div class="page">
  <header><div><h1>Button mapping</h1><p>{view?.note ?? "Finding controllers…"}</p></div>
    <button class="primary" onclick={() => edit()} disabled={!settings || !windows}>Add mapping</button>
  </header>
  {#if !windows}<p>Controller detection and mapped keyboard output are available on Windows.</p>{/if}
  {#if view?.last_press}<p>Last input: {view.last_press.label} · Button {view.last_press.button}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if status}<p role="status">{status}</p>{/if}
  {#if windows && pedals}
    <form class="card virtual-pedals" onsubmit={savePedals}>
      <h2>vJoy pedal output</h2>
      <p role="status">{view?.virtual_status}</p>
      <label><input type="checkbox" bind:checked={pedals.enabled} /> Enable vJoy Device 1</label>
      {#each pedals.axes as binding, index}
        <div class="axis-row">
          <label>{pedalLabels[index]}
            <select bind:value={binding.source}>
              <option value="">Unassigned</option>
              {#if binding.source && !validAxes.some((axis) => axis.id === binding.source)}
                <option value={binding.source}>Saved axis · disconnected or unavailable</option>
              {/if}
              {#each validAxes as axis (axis.id)}<option value={axis.id}>{axis.device} · {axis.name}</option>{/each}
            </select>
          </label>
          <label><input type="checkbox" bind:checked={binding.invert} /> Invert</label>
        </div>
      {/each}
      {#if !validAxes.length}<p>No physical axes with a reported range are available.</p>{/if}
      <button class="primary" disabled={savingPedals}>Save pedal output</button>
    </form>
  {/if}
  {#if settings}
    <fieldset class="card options" disabled={!windows}>
      <label><input type="checkbox" bind:checked={settings.enabled} /> Enable keyboard output</label>
      <label><input type="checkbox" bind:checked={settings.game_only} /> Only send keys to a foreground game</label>
      <label>Game executables <input bind:value={settings.games} placeholder="amtrucks, eurotrucks2" /></label>
      <button onclick={() => settings && save(settings)}>Save settings</button>
    </fieldset>
    {#if draft}
      <form class="card editor" onsubmit={saveDraft}>
        <h2>{settings.bindings.some((item) => item.id === draft?.id) ? "Edit mapping" : "New mapping"}</h2>
        <label>Controller
          <select required bind:value={draft.device} onchange={(event) => {
            if (draft) draft.label = view?.devices.find((item) => item.id === event.currentTarget.value)?.name ?? draft.label;
          }}>
            <option value="">Choose a connected controller</option>
            {#if draft.device && !view?.devices.some((device) => device.id === draft?.device)}
              <option value={draft.device}>{draft.label} (disconnected)</option>
            {/if}
            {#each view?.devices ?? [] as device (device.id)}<option value={device.id}>{device.name}</option>{/each}
          </select>
        </label>
        <label>Button <input type="number" min="1" max="128" required bind:value={draft.button} /></label>
        <label>Keyboard key <input required bind:value={draft.key} onkeydown={capture} placeholder="Press a key, e.g. Q" /></label>
        <label>Mode <select bind:value={draft.mode}>
          {#if !["Pulse","Hold","Toggle","PulseBoth","Press","Switch","Selector 1 sync","Selector 2 sync"].includes(draft.mode)}<option value={draft.mode}>{draft.mode} (legacy)</option>{/if}
          <option value="Pulse">Pulse</option><option value="Hold">Hold</option><option value="Toggle">Toggle</option>
          <option value="PulseBoth">Pulse on press and release</option><option value="Press">Press</option><option value="Switch">Switch</option>
          <option value="Selector 1 sync">Selector 1 (SCS telemetry)</option><option value="Selector 2 sync">Selector 2 (SCS telemetry)</option>
        </select></label>
        <label>Pulse length <input type="number" min="25" max="1000" required bind:value={draft.milliseconds} /> ms</label>
        <div class="actions"><button type="button" onclick={() => { draft = null; }}>Cancel</button>
          <button class="primary">Save mapping</button></div>
      </form>
    {/if}
    <div class="filters">
      <label>Find mappings <input type="search" bind:value={query} /></label>
      <label>Controller <select bind:value={controllerFilter}><option value="">All controllers</option>
        {#each controllers as [id, name]}<option value={id}>{name}</option>{/each}
      </select></label>
    </div>
    <div class="cards">
      {#each filtered as binding (binding.id)}
        <section class="card binding">
          <div><strong>{binding.label} · Button {binding.button}</strong><p>{binding.key} · {binding.mode}{!["Pulse","Hold","Toggle","PulseBoth","Press","Switch","Selector 1 sync","Selector 2 sync"].includes(binding.mode) ? " (legacy, output pending)" : ""}</p></div>
          <div class="actions"><button onclick={() => edit(binding)}>Edit</button><button onclick={() => {
            if (settings && window.confirm("Delete this mapping?")) void save({...settings, bindings: settings.bindings.filter((item) => item.id !== binding.id)});
          }}>Delete</button></div>
        </section>
      {:else}<p>{settings.bindings.length ? "No mappings match this filter." : "No mappings saved. Add a mapping and enter its button number."}</p>{/each}
    </div>
  {/if}
</div>
<style>
  .virtual-pedals {display:grid;gap:10px;justify-items:start}
  .axis-row {display:flex;gap:12px;align-items:center;flex-wrap:wrap}
  .axis-row select {max-width:100%}
  .page {padding: 28px 32px 48px;max-width: 1000px}
  header,.binding,.actions {display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap}
  header {margin-bottom:18px} h1 {font-size:26px} h2 {font-size:17px} p {color:var(--kmd-muted);margin-top:4px}
  .card {padding:15px;background:var(--kmd-surface);border:1px solid var(--kmd-stroke);border-radius:var(--radius);margin-top:8px}
  .filters {display:flex;gap:12px;flex-wrap:wrap;margin-top:12px}
  .options,.editor {display:flex;align-items:center;flex-wrap:wrap;gap:12px}
  .editor h2 {width:100%} .editor .actions {width:100%;justify-content:end}
  label {display:flex;align-items:center;gap:6px} input,select,button {accent-color:var(--kmd-accent)}
  input:not([type=checkbox]),select,button {background:var(--kmd-raised);color:var(--kmd-text);border:1px solid var(--kmd-stroke);border-radius:7px;padding:7px 10px}
  input[type=number] {width:70px}.primary {background:var(--kmd-accent);color:var(--kmd-canvas);font-weight:600}
  .error {color:var(--kmd-warning)}
</style>

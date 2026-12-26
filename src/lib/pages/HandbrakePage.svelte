<script lang="ts">
  import { ordered } from "../favourites.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { every } from "../ui.svelte";
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Axis = { id: string; device: string; name: string; min: number; max: number; raw: number };
  type Settings = { enabled: boolean; source: string; invert: boolean; mode: "axis" | "button"; virtual_axis: number; virtual_button: number; threshold: number };
  type View = { settings: Settings; axes: Axis[]; pressed: boolean; status: string };
  import HardwarePanel from "../components/HardwarePanel.svelte";
  let { platform }: { platform: string | undefined } = $props();
  let tab = $state("device");
  const linux = $derived(platform === "Linux");
  const supported = $derived(linux || platform === "Windows");
  const output = $derived(linux ? "Virtual controller" : "vJoy");
  const buttonLimit = $derived(linux ? 56 : 128);
  const outputs = $derived(linux ? ["Rx", "Ry", "Rz", "Throttle", "Rudder"] : ["Rx", "Ry", "Rz", "Slider", "Dial"]);

  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let axes = $derived(view?.axes.filter((axis) => axis.max > axis.min) ?? []);
  let selected = $derived(axes.find((axis) => axis.id === draft?.source));
  let position = $derived(selected ? (draft?.invert ? 1 - fraction(selected) : fraction(selected)) * 100 : null);
  // The lever as the hardware reports it, before any mapping here.
  let lever = $derived(selected ?? axes.find((axis) => /handbrake|\bHBP\b/i.test(`${axis.device} ${axis.name}`)));
  let capture = $state(false);
  let baseline = new Map<string, number>();
  let saving = $state(false);
  let pending = false;
  let message = $state("");
  let error = $state("");

  function fraction(axis: Axis) {
    return Math.max(0, Math.min(1, (axis.raw - axis.min) / (axis.max - axis.min)));
  }

  async function refresh() {
    if (pending) return;
    pending = true;
    try {
      view = await invoke<View>("get_handbrake");
      draft ??= { ...view.settings };
      if (capture) {
        const candidates = axes.flatMap((axis) => {
          const start = baseline.get(axis.id);
          if (start === undefined) return [];
          const delta = fraction(axis) - start;
          return Math.abs(delta) >= .18 ? [{ axis, delta }] : [];
        });
        if (candidates.length === 1) {
          const { axis, delta } = candidates[0];
          draft.source = axis.id;
          draft.invert = delta < 0;
          capture = false;
        }
      }
    } catch (reason) {
      error = String(reason);
    } finally {
      pending = false;
    }
  }

  function toggleCapture() {
    capture = !capture;
    if (capture) baseline = new Map(axes.map((axis) => [axis.id, fraction(axis)]));
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!draft || saving) return;
    saving = true;
    error = "";
    message = "";
    try {
      await invoke("save_handbrake", { settings: $state.snapshot(draft) });
      capture = false;
      message = "Handbrake settings saved.";
      await refresh();
    } catch (reason) {
      error = String(reason);
    } finally {
      saving = false;
    }
  }

  onMount(() => {
    if (!supported) return;
    void refresh();
    const timer = every(33, refresh);
    return () => timer();
  });
</script>

{#if saving}<Spinner floating label="Saving…" />{/if}

<div class="page wide">
  <header><h1>Handbrake</h1><p>Monitor handbrake travel and set its {linux ? "virtual controller" : "vJoy"} output.</p></header>
  <div class="tabs" role="tablist">
    <button type="button" role="tab" aria-selected={tab === "device"} class:active={tab === "device"} onclick={() => tab = "device"}>Device</button>
    <button type="button" role="tab" aria-selected={tab === "output"} class:active={tab === "output"} onclick={() => tab = "output"}>{linux ? "Virtual output" : "vJoy output"}</button>
  </div>
  {#if tab === "device"}
    <HardwarePanel kind="handbrake" live={[lever ? fraction(lever) * 100 : null]} />
  {:else if !supported}
    <p>Live handbrake input and vJoy output are available on Windows and Linux.</p>
  {:else if draft}
    <form onsubmit={save}>
      <section class="card">
        <div class="reading"><h2>Live pull</h2><output>{position === null ? "—" : `${position.toFixed(1)}%`}</output></div>
        <div class="track">
          <meter aria-label="Handbrake travel" min="0" max="100" value={position ?? 0} aria-valuetext={position === null ? "No live reading" : undefined}></meter>
          {#if draft.mode === "button"}<span class="threshold" style:left={`${draft.threshold}%`} aria-hidden="true"></span>{/if}
        </div>
        <div class="row">
          <label>Physical axis
            <select bind:value={draft.source} onchange={() => capture = false}>
              <option value="">Choose an axis</option>
              {#if draft.source && !selected}<option value={draft.source}>Saved axis unavailable</option>{/if}
              {#each ordered("devices", axes, (axis) => `${axis.device} · ${axis.name}`) as axis (axis.id)}<option value={axis.id}>{axis.device} · {axis.name}</option>{/each}
            </select>
          </label>
          <label><input type="checkbox" bind:checked={draft.invert} /> Invert</label>
          <button type="button" onclick={toggleCapture} disabled={!axes.length}>{capture ? "Cancel capture" : "Assign by pulling"}</button>
        </div>
        {#if capture}
          <p role="status">Pull the handbrake and leave the other controls still.</p>
        {:else if linux && draft.source && !selected && axes.length}
          <p>Use Assign by pulling to replace the saved axis with the Linux device.</p>
        {/if}
        {#if !axes.length}<p>No physical axes with a valid range are available.</p>{/if}
      </section>

      <section class="card">
        <h2>{linux ? "KimDog Virtual Controller" : "vJoy Device 1"}</h2>
        <label><input type="checkbox" bind:checked={draft.enabled} /> Enable handbrake output</label>
        <div class="row">
          <label>Output mode
            <select bind:value={draft.mode}>
              <option value="axis">Axis</option>
              <option value="button">Button from axis</option>
            </select>
          </label>
          {#if draft.mode === "axis"}
            <label>{output} axis
              <select bind:value={draft.virtual_axis}>
                {#each outputs as output, index}<option value={index}>{output}</option>{/each}
              </select>
            </label>
          {:else}
            <label>{output} button <input type="number" min="1" max={buttonLimit} required bind:value={draft.virtual_button} /></label>
            <label>Press threshold <input type="number" min="1" max="100" required bind:value={draft.threshold} />%</label>
          {/if}
        </div>
        {#if draft.mode === "button"}
          <p>The selected button is reserved for the handbrake. Choose a button outside your shifter’s assigned range.</p>
          {#if view?.settings.enabled && view?.settings.mode === "button"}<p>Saved button output: {view.pressed ? "Pressed" : "Released"}</p>{/if}
        {:else}
          <p>Axis mode maps the full physical travel to the selected output axis.</p>
        {/if}
        {#if view?.settings.enabled}<p role="status">{view.status}</p>{/if}
      </section>
      <button class="primary" disabled={saving}>Save handbrake settings</button>
    </form>
  {:else if !error}
    <Spinner label="Looking for handbrake input…" />
  {/if}
  {#if message}<p role="status">{privacy.text(message)}</p>{/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
</div>

<style>
  p { color: var(--kmd-muted); margin-top: 4px; }
  .error { color: var(--kmd-warning); }
  form, .card { display: grid; gap: 12px; }
  form { justify-items: start; }
  .card { width: 100%; }
  .row, .reading, label { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .reading { justify-content: space-between; }
  output { font-variant-numeric: tabular-nums; font-size: 20px; font-weight: 650; }
  .track { position: relative; }
  meter { display: block; width: 100%; height: 14px; }
  .threshold { position: absolute; inset-block: 0; border-left: 2px solid var(--kmd-warning); pointer-events: none; }
  input[type="number"] { width: 5.5rem; }
</style>

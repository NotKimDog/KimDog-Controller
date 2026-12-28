<script lang="ts">
  import { hasMoza, plugged } from "../maker.svelte";
  import { briefly } from "../briefly.svelte";
  import DeviceHeader from "../components/DeviceHeader.svelte";
  import { ordered } from "../favourites.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { every } from "../ui.svelte";
  import { autosave } from "../autosave.svelte";
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Axis = { id: string; device: string; name: string; min: number; max: number; raw: number };
  type Settings = { enabled: boolean; source: string; invert: boolean; mode: "axis" | "button"; virtual_axis: number; virtual_button: number; threshold: number };
  type View = { settings: Settings; axes: Axis[]; pressed: boolean; status: string };
  import HardwarePanel from "../components/HardwarePanel.svelte";
  let { platform }: { platform: string | undefined } = $props();
  const devices = plugged();
  // Another make has nothing stored on it to show, only what KimDog sends on.
  const moza = $derived(hasMoza(devices(), "handbrake"));
  let chosen = $state("device");
  const tab = $derived(moza ? chosen : "output");
  const linux = $derived(platform === "Linux");
  const supported = $derived(linux || platform === "Windows");
  const output = $derived(linux ? "Virtual Controller" : "vJoy");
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
  let pending = false;
  let message = $state("");
  briefly(() => message, () => message = "");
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

  autosave(() => draft, () => view?.settings, async (settings) => {
    error = "";
    try {
      await invoke("save_handbrake", { settings });
      message = "Saved.";
      await refresh();
    } catch (reason) {
      message = "";
      error = String(reason);
    }
  });

  onMount(() => {
    if (!supported) return;
    void refresh();
    const timer = every(16, refresh);
    return () => timer();
  });
</script>

<div class="page wide device-page">
  <DeviceHeader title="Handbrake" kind="handbrake" />
  {#if moza}
    <div class="tabs" role="tablist">
      <button type="button" role="tab" aria-selected={tab === "device"} class:active={tab === "device"} onclick={() => chosen = "device"}>Device</button>
      <button type="button" role="tab" aria-selected={tab === "output"} class:active={tab === "output"} onclick={() => chosen = "output"}>{linux ? "Virtual Output" : "vJoy output"}</button>
    </div>
  {/if}
  {#if tab === "device"}
    <HardwarePanel kind="handbrake" live={[lever ? fraction(lever) * 100 : null]} />
  {:else if !supported}
    <p>Live handbrake input and vJoy output are available on Windows and Linux.</p>
  {:else if draft}
    <form class="vjoy" onsubmit={(event) => event.preventDefault()}>
      <div class="vjoy-cols two">
        <section class="card">
          <div class="head"><h2>Live Pull</h2></div>
          <output class="vjoy-big">{position === null ? "—" : `${position.toFixed(1)}%`}</output>
          <div class="vjoy-bar tall">
            <span style:width={`${position ?? 0}%`}></span>
            {#if draft.mode === "button"}<em style:left={`${draft.threshold}%`} aria-hidden="true"></em>{/if}
          </div>
          <label class="vjoy-field">Physical Axis
            <select bind:value={draft.source} onchange={() => capture = false}>
              <option value="">Choose an Axis</option>
              {#if draft.source && !selected}<option value={draft.source}>Saved Axis Unavailable</option>{/if}
              {#each ordered("devices", axes, (axis) => `${axis.device} · ${axis.name}`) as axis (axis.id)}<option value={axis.id}>{axis.device} · {axis.name}</option>{/each}
            </select>
          </label>
          <div class="vjoy-row">
            <button type="button" onclick={toggleCapture} disabled={!axes.length}>{capture ? "Cancel Capture" : "Assign by Pulling"}</button>
            <label class="vjoy-toggle"><input type="checkbox" bind:checked={draft.invert} /> Invert</label>
          </div>
          {#if capture}
            <p role="status">Pull the handbrake and leave the other controls still.</p>
          {:else if linux && draft.source && !selected && axes.length}
            <p>Use Assign by pulling to replace the saved axis with the Linux device.</p>
          {/if}
          {#if !axes.length}<p>No physical axes with a valid range are available.</p>{/if}
        </section>

        <section class="card">
          <div class="head"><h2>{linux ? "KimDog Virtual Controller" : "vJoy Device 1"}</h2></div>
          <label class="vjoy-field">Output Mode
            <select bind:value={draft.mode}>
              <option value="axis">Axis</option>
              <option value="button">Button from Axis</option>
            </select>
          </label>
          {#if draft.mode === "axis"}
            <label class="vjoy-field">{output} axis
              <select bind:value={draft.virtual_axis}>
                {#each outputs as output, index}<option value={index}>{output}</option>{/each}
              </select>
            </label>
            <p>Axis mode maps the full physical travel to the selected output axis.</p>
          {:else}
            <label class="vjoy-field">{output} button <input type="number" min="1" max={buttonLimit} required bind:value={draft.virtual_button} /></label>
            <label class="vjoy-field">Press Threshold, Percent <input type="number" min="1" max="100" required bind:value={draft.threshold} /></label>
            <p>The selected button is reserved for the handbrake. Choose a button outside your shifter’s assigned range.</p>
            {#if view?.settings.enabled && view?.settings.mode === "button"}<p>Saved button output: {view.pressed ? "Pressed" : "Released"}</p>{/if}
          {/if}
        </section>
      </div>
      <div class="vjoy-foot">
        <label class="vjoy-toggle"><input type="checkbox" bind:checked={draft.enabled} /> Enable Handbrake Output</label>
        <div class="state">
          {#if view?.settings.enabled}<p role="status">{view.status}</p>{/if}
          {#if message}<p role="status">{privacy.text(message)}</p>{/if}
          {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
        </div>
        <small class="auto">Changes save as you make them.</small>
      </div>
    </form>
  {:else if !error}
    <Spinner label="Looking for handbrake input…" />
  {:else}
    <p class="error" role="alert">{privacy.text(error)}</p>
  {/if}
</div>

<style>
  p { margin: 0; color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); }
</style>

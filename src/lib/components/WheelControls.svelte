<script lang="ts">
  import { typed } from "../typed-value";
  // Range, strength, self-centring and rev lights on Logitech and Thrustmaster wheels.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";

  type Controls = {
    min_range: number; max_range: number; strength: boolean; rev_lights: boolean;
    values: { range: number | null; strength: number | null; centring: number | null; rev_lights: boolean };
  };
  let { id, maker }: { id: string; maker: string } = $props();

  let controls = $state<Controls | null>(null);
  let error = $state("");
  let sent = $state("");
  let testing = $state(false);
  // Where the sliders sit. Nothing is sent until one is moved.
  let range = $state(900);
  let strength = $state(100);
  let centring = $state(0);
  let revLights = $state(false);

  const fill = (value: number, min: number, max: number) => `${(value - min) / (max - min) * 100}%`;

  async function send(control: string, value: number, label: string) {
    error = ""; sent = "";
    try {
      await invoke("set_wheel_control", { id, control, value });
      sent = `${label} sent to the wheel.`;
    } catch (reason) { error = String(reason); }
  }

  async function test() {
    error = ""; sent = ""; testing = true;
    try { await invoke("test_rev_lights", { id }); }
    catch (reason) { error = String(reason); }
    finally { testing = false; }
  }

  onMount(async () => {
    try {
      controls = await invoke<Controls | null>("get_wheel_controls", { id });
      if (!controls) return;
      range = controls.values.range ?? controls.max_range;
      strength = controls.values.strength ?? 100;
      centring = controls.values.centring ?? 0;
      revLights = controls.values.rev_lights;
    } catch (reason) { error = String(reason); }
  });
</script>

{#if controls}
  <section class="panel">
    <div class="head"><h2>Wheel Settings</h2><span>Untested</span></div>
    <p>Nobody has tried these on a real {maker} wheel with KimDog yet. The wheel cannot be read back and forgets
      them when unplugged, so move a slider to send it again. {maker}'s own software can override them.</p>
    {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
    {#if sent}<p role="status">{sent}</p>{/if}

    <label><span>Steering Range<output use:typed>{range}°</output></span>
      <input type="range" min={controls.min_range} max={controls.max_range} step="10" bind:value={range}
        style="--fill:{fill(range, controls.min_range, controls.max_range)}" onchange={() => send("range", range, "Steering Range")} /></label>
    {#if controls.strength}
      <label><span>Force Feedback Strength<output use:typed>{strength}%</output></span>
        <input type="range" min="0" max="100" bind:value={strength} style="--fill:{strength}%"
          onchange={() => send("strength", strength, "Strength")} /></label>
    {/if}
    <label><span>Self-centring<output use:typed>{centring}%</output></span>
      <input type="range" min="0" max="100" bind:value={centring} style="--fill:{centring}%"
        onchange={() => send("centring", centring, "Self-centring")} /></label>
    {#if controls.rev_lights}
      <div class="lights">
        <label class="check"><input type="checkbox" bind:checked={revLights}
          onchange={() => send("rev_lights", revLights ? 1 : 0, "Rev Light Setting")} /> Light the Rev LEDs from the Game</label>
        <button onclick={test} disabled={testing}>Test Lights</button>
      </div>
    {/if}
  </section>
{/if}

<style>
  .panel { display: grid; gap: 12px; padding: 18px 20px; border: 1px solid var(--kmd-stroke); border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 1.8%, transparent); margin-bottom: 14px; }
  .head, .lights { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  .head span { font-size: 11px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--kmd-warning); }
  h2 { font-size: 15px; }
  p { color: var(--kmd-muted); font-size: 13px; margin: 0; }
  .error { color: var(--kmd-warning); }
  label { display: grid; gap: 6px; font-size: 13px; }
  label span { display: flex; justify-content: space-between; }
  .check { display: flex; align-items: center; gap: 10px; }
  output { font-family: var(--font-numeric); }
</style>

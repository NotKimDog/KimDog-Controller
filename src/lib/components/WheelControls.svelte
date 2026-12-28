<script lang="ts">
  import { briefly } from "../briefly.svelte";
  import { typed } from "../typed-value";
  // Range, strength, self-centring and rev lights on Logitech and Thrustmaster wheels.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";
  import LiveWheel from "./LiveWheel.svelte";

  type Controls = {
    min_range: number; max_range: number; strength: boolean; rev_lights: boolean;
    values: { range: number | null; strength: number | null; centring: number | null; rev_lights: boolean };
  };
  // `live` adds the wheel's angle, for the Base page.
  let { id, maker, live = false }: { id: string; maker: string; live?: boolean } = $props();
  const ANGLES = [270, 360, 540, 720, 900, 1080];

  let controls = $state<Controls | null>(null);
  let looked = $state(false);
  // Only a range that was really sent turns the wheel's picture into degrees.
  let known = $state<number | null>(null);
  let error = $state("");
  let sent = $state("");
  briefly(() => sent, () => sent = "");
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
      if (control === "range") known = value;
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
      known = controls.values.range;
      range = controls.values.range ?? controls.max_range;
      strength = controls.values.strength ?? 100;
      centring = controls.values.centring ?? 0;
      revLights = controls.values.rev_lights;
    } catch (reason) { error = String(reason); }
    finally { looked = true; }
  });
</script>

{#if controls || (live && looked)}
  {#if controls}
    <p class="note"><b>Untested</b> Nobody has tried these on a real {maker} wheel with KimDog Controller yet. The wheel cannot be read back and forgets them when unplugged, so move a slider to send it again. {maker}'s own software can override them.</p>
  {:else}
    <p class="note">KimDog Controller cannot change this base's settings, so set them in {maker}'s own software. Games, button maps, pedals and shifters still work here.</p>
  {/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if sent}<p class="saved" role="status">{sent}</p>{/if}
  <div class="panels">
    {#if controls || live}
      <section class="panel">
        <h2>Steer Settings</h2>
        {#if live}<LiveWheel baseId={id} range={known} numberOnly />{/if}
        {#if controls}
          <label><span>Steering Range<output use:typed>{range}°</output></span>
            <input type="range" min={controls.min_range} max={controls.max_range} step="10" bind:value={range}
              style="--fill:{fill(range, controls.min_range, controls.max_range)}" onchange={() => send("range", range, "Steering Range")} /></label>
          <div class="quick">
            {#each ANGLES.filter((angle) => angle >= controls!.min_range && angle <= controls!.max_range) as angle (angle)}
              <button aria-pressed={known === angle} onclick={() => { range = angle; void send("range", angle, "Steering Range"); }}>{angle}°</button>
            {/each}
          </div>
        {/if}
      </section>
    {/if}
    {#if controls}
      <section class="panel">
        <h2>Force Feedback</h2>
        {#if controls.strength}
          <label><span>Force Feedback Strength<output use:typed>{strength}%</output></span>
            <input type="range" min="0" max="100" bind:value={strength} style="--fill:{strength}%"
              onchange={() => send("strength", strength, "Strength")} /></label>
        {/if}
        <label><span>Self-centring<output use:typed>{centring}%</output></span>
          <input type="range" min="0" max="100" bind:value={centring} style="--fill:{centring}%"
            onchange={() => send("centring", centring, "Self-centring")} /></label>
      </section>
      {#if controls.rev_lights}
        <section class="panel">
          <h2>Rev Lights</h2>
          <label class="check"><span>Light the Rev LEDs from the Game</span><input type="checkbox" bind:checked={revLights}
            onchange={() => send("rev_lights", revLights ? 1 : 0, "Rev Light Setting")} /></label>
          <button onclick={test} disabled={testing}>Test Lights</button>
        </section>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .panels { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr)); gap: 10px; align-items: start; margin-bottom: 14px; }
  .panel { display: grid; gap: 14px; align-content: start; padding: 18px 20px; border: 1px solid var(--kmd-stroke); border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 1.8%, transparent); }
  h2 { margin: 0; font-size: 15px; }
  p { color: var(--kmd-muted); font-size: 13px; margin: 0 0 10px; }
  .note b { margin-right: 8px; font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--kmd-warning); }
  .error { color: var(--kmd-warning); }
  .saved { color: var(--kmd-live); }
  label { display: grid; gap: 6px; font-size: 13px; }
  label span { display: flex; justify-content: space-between; }
  .quick { display: flex; flex-wrap: wrap; gap: 6px; }
  .quick button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .check { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  output { font-family: var(--font-numeric); }
</style>

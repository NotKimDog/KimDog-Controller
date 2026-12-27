<script lang="ts">
  import { typed } from "../typed-value";
  // Engine, ABS and gear shift vibration played through a MOZA base.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";

  type Channel = { on: boolean; strength: number };
  type Key = "engine" | "abs" | "gear";
  type Settings = { enabled: boolean } & Record<Key, Channel>;
  const EFFECTS: [Key, string, string][] = [
    ["engine", "Engine", "A hum that rises with the revs."],
    ["abs", "ABS", "A buzz while ABS is cutting in, in games that report it."],
    ["gear", "Gear Shift", "A short knock on each change."],
  ];

  let settings = $state<Settings | null>(null);
  let error = $state("");

  async function run(command: string, args: Record<string, unknown>) {
    error = "";
    try { await invoke(command, args); }
    catch (reason) { error = String(reason); }
  }

  const save = () => run("set_haptics", { settings: $state.snapshot(settings) });

  onMount(async () => {
    try { settings = await invoke<Settings>("get_haptics"); }
    catch (reason) { error = String(reason); }
  });
</script>

<section class="panel">
  <h2>Vibration</h2>
  <p>Played by the base on top of the game's force feedback. It needs base firmware 1.2.10.10 or newer; older firmware ignores it. Hold the wheel when you press Test.</p>
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}

  {#if settings}
    <label class="master"><input type="checkbox" bind:checked={settings.enabled} onchange={save} /> Vibrate While Driving</label>
    <ul>
      {#each EFFECTS as [key, name, about] (key)}
        <li>
          <label class="name"><input type="checkbox" bind:checked={settings[key].on} onchange={save} />
            <span>{name}<small>{about}</small></span></label>
          <label class="strength"><span>Strength<output use:typed>{settings[key].strength}%</output></span>
            <input type="range" min="0" max="100" step="1" aria-label="{name} strength" bind:value={settings[key].strength}
              style="--fill:{settings[key].strength}%" onchange={save} /></label>
          <button onclick={() => run("test_haptic", { effect: key })}>Test</button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .panel { padding: 18px 20px; border: 1px solid var(--kmd-stroke); border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 1.8%, transparent); margin-bottom: 14px; }
  h2 { font-size: 15px; }
  p, small { color: var(--kmd-muted); font-size: 13px; }
  p { margin: 8px 0; }
  small { display: block; font-size: 12px; }
  .error { color: var(--kmd-warning); }
  .master, .name { display: flex; align-items: center; gap: 10px; font-size: 13px; }
  ul { list-style: none; margin: 12px 0 0; padding: 0; display: grid; gap: 12px; }
  li { display: grid; grid-template-columns: minmax(160px, 1fr) minmax(120px, 1fr) auto; align-items: center; gap: 16px; }
  .strength { display: grid; gap: 6px; font-size: 13px; }
  .strength span { display: flex; justify-content: space-between; }
  output { font-family: var(--font-numeric); }
</style>

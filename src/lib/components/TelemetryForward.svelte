<script lang="ts">
  // Other programs that should get a copy of this game's UDP telemetry.
  import { briefly } from "../briefly.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";

  type Program = { name: string; port: number; hint: string };

  let { game }: { game: string } = $props();
  let programs = $state<Program[]>([]);
  let entries = $state<string[]>([]);
  let text = $state("");
  let message = $state("");
  briefly(() => message, () => message = "");
  let error = $state("");

  // Set up can add a port itself, so this is read again each time the game changes.
  export function reload() {
    invoke<{ entries: string[]; programs: Program[] }>("get_telemetry_forwards", { game })
      .then((found) => { programs = found.programs; show(found.entries); }, (reason) => error = String(reason));
  }

  // The box holds only what the ticks do not cover.
  function show(saved: string[]) {
    entries = saved;
    text = saved.filter((entry) => !programs.some((program) => String(program.port) === entry)).join(", ");
  }

  async function store(next: string[]) {
    message = ""; error = "";
    try {
      show(await invoke<string[]>("set_telemetry_forwards", { game, entries: next }));
      message = entries.length ? "Saved. Copies are sent while KimDog Controller is running." : "Saved. Nothing else gets a copy.";
    } catch (reason) { error = String(reason); }
  }

  const ticked = () => entries.filter((entry) => programs.some((program) => String(program.port) === entry));

  function tick(port: number, on: boolean) {
    const others = entries.filter((entry) => entry !== String(port));
    void store(on ? [...others, String(port)] : others);
  }

  $effect(() => {
    message = ""; error = "";
    reload();
  });

  function save(event: SubmitEvent) {
    event.preventDefault();
    void store([...ticked(), ...text.split(",")]);
  }
</script>

<form onsubmit={save}>
  <h3>Also Send This Game's Telemetry To</h3>
  {#each programs as program (program.port)}
    <label class="program">
      <input type="checkbox" checked={entries.includes(String(program.port))} onchange={(event) => tick(program.port, event.currentTarget.checked)} />
      <span><b>{program.name}</b><small>Port {program.port}. {program.hint}</small></span>
    </label>
  {/each}
  <label>Other Ports or Devices
    <input type={privacy.enabled ? "password" : "text"} autocomplete="off" placeholder="192.168.1.20:4000" bind:value={text} onchange={() => store([...ticked(), ...text.split(",")])} />
  </label>
  <small>Separated by commas. A number is a port on this PC.</small>
  {#if message}<p role="status">{message}</p>{/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
</form>

<style>
  form { display: grid; justify-items: start; gap: 8px; }
  label { display: grid; gap: 4px; justify-self: stretch; }
  h3 { font-size: 14px; }
  .program { display: flex; align-items: center; gap: 12px; padding: 9px 12px; border: 1px solid var(--kmd-stroke); border-radius: 10px; cursor: pointer; }
  .program:has(input:checked) { border-color: var(--kmd-accent); }
  .program input { flex-shrink: 0; }
  .program span { display: grid; }
  small { color: var(--kmd-muted); font-size: 12px; }
  .error { color: var(--kmd-warning); }
</style>

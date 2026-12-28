<script lang="ts">
  import { briefly } from "../briefly.svelte";
  import { typed } from "../typed-value";
  import { repeat } from "../ui.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Settings, Options } from "../lighting";
  import { privacy } from "../privacy.svelte";
  import EffectPicker from "./EffectPicker.svelte";
  import { BUTTONS } from "../effect-info";

  export type Buttons = { model: string; colours: string[]; brightness: number | null };
  let { buttons, onSaved, options, apply: send, draft = $bindable() }: {
    buttons: Buttons; onSaved: (buttons: Buttons) => void; options: Options; draft: Settings;
    apply: (change: Partial<Settings>) => void;
  } = $props();
  // Live colours of the chosen animation, drawn over the caps.
  let moving = $state<number[][] | null>(null);
  const animated = $derived(draft.button_effect !== options.buttons[0]);

  onMount(() => {
    const started = performance.now();
    let pending = false;
    const timer = repeat(async () => {
      if (!animated || pending) { if (!animated) moving = null; return; }
      pending = true;
      try {
        moving = await invoke<number[][]>("preview_buttons", { settings: $state.snapshot(draft),
          seconds: (performance.now() - started) / 1000, colours: $state.snapshot(colours) });
      } catch { moving = null; }
      finally { pending = false; }
    }, 50);
    return () => timer?.();
  });

  const swatches = ["#742FA6", "#FFFFFF", "#FF3344", "#FF7A00", "#FFD400", "#22D060", "#00D4E6", "#2F6BFF", "#FF2FB0", "#000000"];
  // The editor keeps its own copy until the wheel confirms an apply.
  // svelte-ignore state_referenced_locally
  let colours = $state([...buttons.colours]);
  // svelte-ignore state_referenced_locally
  let brightness = $state(buttons.brightness ?? 100);
  let selected = $state<number[]>([0]);
  let busy = $state(false);
  let message = $state("");
  briefly(() => failed ? "" : message, () => message = "");
  let failed = $state(false);

  const dirty = $derived(brightness !== (buttons.brightness ?? 100) || colours.join() !== buttons.colours.join());
  const current = $derived(colours[selected[0]] ?? "#000000");

  function pick(index: number, add: boolean) {
    if (!add) selected = [index];
    else if (!selected.includes(index)) selected = [...selected, index];
    else if (selected.length > 1) selected = selected.filter((item) => item !== index);
  }

  function paint(colour: string) {
    for (const index of selected) colours[index] = colour.toUpperCase();
  }

  function revert() {
    colours = [...buttons.colours];
    brightness = buttons.brightness ?? 100;
    message = "";
  }

  async function apply() {
    busy = true;
    message = "";
    failed = false;
    try {
      const saved = await invoke<Buttons>("save_wheel_buttons", { colours: $state.snapshot(colours), brightness });
      colours = [...saved.colours];
      brightness = saved.brightness ?? brightness;
      onSaved(saved);
      message = "Saved on the wheel.";
    } catch (reason) {
      failed = true;
      message = String(reason);
    } finally {
      busy = false;
    }
  }
</script>

{#snippet colourChoice(choice: string)}
  {#if choice !== options.buttons[0] && !choice.startsWith("Rainbow")}
    {@const random = options.random_buttons.includes(choice)}
    {@const mode = draft.button_two_colours ? "two" : random && draft.button_random ? "random" : "own"}
    <div class="modes" role="group" aria-label="Animation Colours">
      <span>Colours</span>
      <button class:on={mode === "two"} aria-pressed={mode === "two"} onclick={() => send({ button_two_colours: true })}>Two colours</button>
      <button class:on={mode === "own"} aria-pressed={mode === "own"} onclick={() => send({ button_two_colours: false, button_random: false })}>{choice === "Fire" || choice === "Police Lights" ? "Effect's Own" : "Wheel colours"}</button>
      {#if random}
        <button class:on={mode === "random"} aria-pressed={mode === "random"} onclick={() => send({ button_two_colours: false, button_random: true })}>Random Each Cycle</button>
      {/if}
    </div>
    {#if mode === "two"}
      <div class="modes">
        <label>First <input type="color" value={draft.button_primary} onchange={(event) => send({ button_primary: event.currentTarget.value.toUpperCase() })} /></label>
        <label>Second <input type="color" value={draft.button_secondary} onchange={(event) => send({ button_secondary: event.currentTarget.value.toUpperCase() })} /></label>
        <button onclick={() => send({ button_primary: draft.primary, button_secondary: draft.secondary })}>Match the Rim Lights</button>
        <button onclick={() => send({ button_primary: "#00DDFF", button_secondary: "#FF2FB0" })}>Blue and Pink</button>
      </div>
    {/if}
  {/if}
{/snippet}

{#snippet buttonSettings(choice: string | number)}
  {@render colourChoice(String(choice))}
  {#if choice !== options.buttons[0] && choice !== "RPM fill"}
    <label>Speed <input type="range" min="0.1" max="5" step="0.1" bind:value={draft.button_speed} style="--fill:{(draft.button_speed - 0.1) / 4.9 * 100}%" onchange={() => send({ button_speed: draft.button_speed })} /></label>
  {/if}
  {#if choice !== options.buttons[0]}
    <label>Reverse Direction <input type="checkbox" bind:checked={draft.button_reverse} onchange={() => send({ button_reverse: draft.button_reverse })} /></label>
  {/if}
{/snippet}

<section class="card buttons-card">
  <div class="head">
    <div>
      <h2>Button Colours</h2>
      <p>Stored on your MOZA {buttons.model}. Ctrl+click to change several at once.</p>
    </div>
    <div class="actions">
      <button onclick={() => (selected = colours.map((_, index) => index))}>Select All</button>
      <button onclick={revert} disabled={!dirty || busy}>Revert</button>
      <button class="primary" onclick={apply} disabled={!dirty || busy}>{busy ? "Writing…" : "Apply to Wheel"}</button>
    </div>
  </div>

  <div class="caps">
    {#each colours as colour, index}
      <button class="cap" class:selected={selected.includes(index)} aria-pressed={selected.includes(index)}
        aria-label={`Button ${index + 1}, ${colour}`} style:--cap={animated && moving?.[index] ? `rgb(${moving[index].join(",")})` : colour}
        onclick={(event) => pick(index, event.ctrlKey || event.shiftKey)}>
        <i></i><span>{index + 1}</span>
      </button>
    {/each}
  </div>

  <div class="tools">
    <div class="swatches" aria-label="Quick Colours">
      {#each swatches as colour}
        <button style:background={colour} aria-label={`Use ${colour}`} title={colour} onclick={() => paint(colour)}></button>
      {/each}
      <label class="custom">Custom <input type="color" value={current} oninput={(event) => paint(event.currentTarget.value)} /></label>
    </div>
    <label class="bright">Brightness
      <input type="range" min="0" max="100" bind:value={brightness} style="--fill:{brightness}%" />
      <b use:typed>{brightness}%</b>
    </label>
  </div>

  {#if message}<p class="message" class:failed role="status">{privacy.text(message)}</p>{/if}
</section>

<section class="card motion">
  <div>
    <h2>Button Animation</h2>
    <p>Played live by KimDog Controller. Picking one applies it straight away; the colours stored on your wheel are not changed.</p>
  </div>
  <EffectPicker label="Animation" title="Button Animation" shape="caps"
    onShow={(frame) => invoke("show_on_wheel", { rim: null, buttons: frame })}
    note="This is playing on your wheel too. Nothing changes until you choose it." value={draft.button_effect}
    items={options.buttons.map((name) => ({ value: name, name, description: BUTTONS[name] ?? "", random: options.random_buttons.includes(name) }))}
    settings={buttonSettings}
    frame={(name, seconds) => invoke<number[][]>("preview_buttons", { settings: { ...$state.snapshot(draft), button_effect: String(name) }, seconds, colours: $state.snapshot(colours) })}
    onPick={(name) => send({ button_effect: String(name) })} />
  {@render colourChoice(draft.button_effect)}
  {#if animated && draft.button_effect !== "RPM fill"}
    <label>Speed <input type="range" min="0.1" max="5" step="0.1" bind:value={draft.button_speed} style="--fill:{(draft.button_speed - 0.1) / 4.9 * 100}%" /><b use:typed>{draft.button_speed.toFixed(1)}×</b></label>
  {/if}
  {#if draft.button_effect === "RPM fill"}
    <p>RPM fill follows your engine revs, so on the wheel it only moves while a supported game is running. The preview above uses made-up revs.</p>
    <button class="try" onclick={async () => {
      try { await invoke("test_button_rpm"); failed = false; message = ""; }
      catch (reason) { failed = true; message = String(reason); }
    }}>Try on the Wheel</button>
  {/if}
  <label><input type="checkbox" checked={draft.button_truck_power && draft.telemetry} onchange={(event) => send(event.currentTarget.checked ? { button_truck_power: true, telemetry: true } : { button_truck_power: false })} /> Telemetry Mode {draft.button_truck_power && draft.telemetry ? "on" : "off"}</label>
  {#if draft.button_truck_power && draft.telemetry}
    <div class="modes" role="group" aria-label="While Driving">
      <span>While Driving Show</span>
      {#each [["Two colours", "Two colours"], ["Wheel colours", "Wheel colours"], ["Animation", "Keep the Animation"]] as [value, label]}
        <button class:on={draft.button_driving === value} aria-pressed={draft.button_driving === value} onclick={() => send({ button_driving: value })}>{label}</button>
      {/each}
    </div>
    {#if draft.button_driving === "Two colours"}
      <div class="modes">
        <label>First <input type="color" value={draft.button_primary} onchange={(event) => send({ button_primary: event.currentTarget.value.toUpperCase() })} /></label>
        <label>Second <input type="color" value={draft.button_secondary} onchange={(event) => send({ button_secondary: event.currentTarget.value.toUpperCase() })} /></label>
        <span>Set both the same for one colour.</span>
      </div>
    {/if}
    <label>Brightness with a Truck's Engine Off <input type="range" min="0" max="100" step="5" bind:value={draft.button_engine_off} style="--fill:{draft.button_engine_off}%" onchange={() => send({ button_engine_off: draft.button_engine_off })} /><b use:typed>{draft.button_engine_off}%</b></label>
    <p>With a game running the buttons leave their idle animation. In ATS and ETS2 they are off with the ignition off, dimmed with it on, and full once the engine runs.</p>
  {:else}
    <p>The buttons keep their idle animation in games. Effects set to show on buttons still do.</p>
  {/if}
  <label><input type="checkbox" bind:checked={draft.button_redline} /> Flash the Buttons at Redline</label>
  <p>Flags, pit limiter and other alerts can light the buttons too: open Telemetry effects and set “Show on”.</p>
  {#if !draft.enabled}<p class="message failed">Turn on “Send to wheel” above to see this on the wheel.</p>{/if}
</section>

<style>
  .buttons-card { display: grid; gap: 22px; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; flex-wrap: wrap; gap: 12px; }
  .head p { color: var(--kmd-muted); font-size: 12.5px; margin-top: 4px; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .caps { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 12px; }
  .cap { display: grid; justify-items: center; gap: 8px; padding: 14px 4px 10px; border-radius: var(--radius); background: color-mix(in srgb, var(--kmd-sink) 30%, transparent); }
  .cap i { width: 46px; height: 46px; max-width: 100%; border-radius: 50%; background: var(--cap); border: 3px solid #05060a; box-shadow: 0 0 0 2px color-mix(in srgb, var(--kmd-ink) 14%, transparent), 0 0 22px -2px var(--cap), inset 0 6px 10px color-mix(in srgb, var(--kmd-ink) 28%, transparent); }
  .cap span { font-family: var(--font-numeric); font-size: 13px; color: var(--kmd-muted); }
  .cap.selected { border-color: var(--kmd-accent); background: var(--kmd-accent-subtle); }
  .cap.selected span { color: var(--kmd-text); }
  .tools { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 16px; }
  .swatches { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  .swatches button { width: 28px; height: 28px; padding: 0; border-radius: 50%; border: 1px solid var(--kmd-stroke-hover); }
  .custom, .bright { display: flex; align-items: center; gap: 10px; color: var(--kmd-muted); }
  .bright input { width: 200px; }
  .bright b { font-family: var(--font-numeric); color: var(--kmd-text); min-width: 3.2em; }
  .motion { display: grid; gap: 14px; }
  .try { justify-self: start; }
  .motion p { color: var(--kmd-muted); font-size: 12.5px; margin-top: 4px; }
  .motion label { display: flex; align-items: center; gap: 12px; }
  .motion input[type="range"] { width: 240px; }
  .motion b { font-family: var(--font-numeric); }
  .modes { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  .modes > span { color: var(--kmd-muted); margin-right: 4px; }
  .modes button.on { border-color: var(--kmd-accent); background: var(--kmd-accent-subtle); }
  .modes input[type="color"] { width: 44px; height: 28px; padding: 2px; }
  .motion .message.failed { color: var(--kmd-warning); }
  .message { color: var(--kmd-live); font-size: 12.5px; }
  .message.failed { color: var(--kmd-warning); }
</style>

<script lang="ts">
  import { typed } from "../typed-value";
  // One telemetry effect's own window: what it does, how it looks, and a
  // preview that plays on screen and on the wheel while it is open.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import type { Rule } from "../lighting";
  import { ALERTS, PATTERNS } from "../effect-info";
  import { repeat } from "../ui.svelte";

  let { rule, games, live, patterns, buttonColours, keeps, dims, change, setKeep, toggle, frame, onShow, onClose }: {
    rule: Rule;
    games: string;
    live: boolean | null;
    patterns: string[];
    /** The wheel's stored button colours; empty when it has no button lights. */
    buttonColours: string[];
    keeps: boolean;
    /** Whether it dims while the truck's engine is off; null where that makes no sense. */
    dims: boolean | null;
    change: (patch: Partial<Rule>, save?: boolean) => void;
    setKeep: (on: boolean) => void;
    toggle: (on: boolean) => void;
    frame: (rule: Rule, pattern: string, seconds: number) => Promise<number[][]>;
    onShow?: (pixels: number[][], under: number[][]) => Promise<unknown>;
    onClose: () => void;
  } = $props();

  const places: [string, number, number][] = [["Left", 1, 2], ["Middle", 5, 6], ["Right", 9, 10], ["Whole Bar", 1, 10]];
  const swatches = ["#FF0000", "#FF7A00", "#FFB000", "#FFD400", "#00FF88", "#00DDFF", "#2F6BFF", "#742FA6", "#FF2FB0", "#FFFFFF"];

  const hasButtons = $derived(buttonColours.length > 0);
  const onLeds = $derived(!hasButtons || rule.target !== "Buttons");
  const onButtons = $derived(hasButtons && rule.target !== "Wheel LEDs");
  const indicator = $derived(rule.effect.includes("Indicator"));

  let dialog: HTMLDialogElement;
  let leds = $state<number[][]>([]);
  let caps = $state<number[][]>([]);
  let problem = $state("");
  // Shows the preview as it looks with the engine off.
  let engineOff = $state(false);
  let busy = false;
  const started = performance.now();

  async function draw() {
    if (busy) return;
    busy = true;
    try {
      const seconds = (performance.now() - started) / 1000;
      const current = $state.snapshot(rule) as Rule;
      if (engineOff && dims) current.brightness *= current.engine_off / 100;
      const [bar, under] = await Promise.all([
        frame(current, current.pattern, seconds),
        onButtons ? invoke<number[][]>("preview_effect_buttons", { rule: current, seconds, count: buttonColours.length }) : [],
      ]);
      leds = bar;
      caps = under;
      // The wheel only plays an effect that is on, and only where it is shown.
      try {
        if (current.enabled && (onLeds || under.length)) await onShow?.(onLeds ? bar : [], under);
        problem = "";
      } catch (reason) { problem = String(reason); }
    } catch (reason) {
      problem = String(reason);
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    dialog.showModal();
    const stop = repeat(draw, 40);
    return () => stop?.();
  });

  const number = (text: string, low: number, high: number, fallback: number) =>
    Math.min(high, Math.max(low, Number(text) || fallback));
</script>

<dialog bind:this={dialog} aria-label={rule.effect} onclose={onClose}>
  <header>
    <input type="checkbox" aria-label={`Enable ${rule.effect}`} checked={rule.enabled} onchange={(event) => toggle(event.currentTarget.checked)} />
    <div>
      <h2>{rule.effect} {#if live === true}<em>Active now</em>{/if}</h2>
      <p>{ALERTS[rule.effect]?.[0]} {rule.enabled ? "" : "It is off: switch it on to use it."}</p>
    </div>
    <button class="primary" onclick={() => dialog.close()}>Done</button>
  </header>

  <div class="body">
    <section class="preview" aria-label="Live Preview">
      <span>Wheel LEDs{onLeds ? "" : " · Not Used by This Effect"}</span>
      <div class="bar">
        {#each leds as pixel}<i style:--led={`rgb(${pixel.join(",")})`}></i>{/each}
      </div>
      {#if hasButtons}
        <span>Buttons{onButtons ? "" : " · Not Used by This Effect"}</span>
        <div class="caps">
          {#each onButtons ? caps.map((pixel) => `rgb(${pixel.join(",")})`) : buttonColours as colour}<i style:--led={colour}></i>{/each}
        </div>
      {/if}
      {#if dims}
        <label class="look"><input type="checkbox" bind:checked={engineOff} /> Preview with the Engine Off</label>
      {/if}
      <p role="status">{problem || (!onShow ? "" : rule.enabled ? "Playing on your wheel too." : "Switch it on to play it on your wheel.")}</p>
      <p><b>How it works.</b> {ALERTS[rule.effect]?.[1]}</p>
      <p>Sent by: {games}.</p>
    </section>

    <section>
      {#if hasButtons}
        <h3>Show On</h3>
        <div class="choice" role="group" aria-label="Show On">
          {#each [["Wheel LEDs", "Wheel LEDs"], ["Buttons", "Buttons Only"], ["Both", "Both"]] as [target, label]}
            <button class:on={rule.target === target} aria-pressed={rule.target === target} onclick={() => change({ target }, true)}>{label}</button>
          {/each}
        </div>
      {/if}

      {#if onLeds}
        <h3>RPM Bar</h3>
        <div class="choice" role="group" aria-label="RPM Bar">
          <button class:on={keeps} aria-pressed={keeps} onclick={() => setKeep(true)}>Stays On</button>
          <button class:on={!keeps} aria-pressed={!keeps} onclick={() => setKeep(false)}>Off While This Shows</button>
        </div>
        <h3>Position</h3>
        <div class="choice" role="group" aria-label="Position">
          {#each places as [label, first, last]}
            <button class:on={rule.first_led === first && rule.last_led === last} aria-pressed={rule.first_led === first && rule.last_led === last} onclick={() => change({ first_led: first, last_led: last }, true)}>{label}</button>
          {/each}
        </div>
        <div class="pair">
          <label>First LED <input type="number" min="1" max={rule.last_led} value={rule.first_led} onchange={(event) => change({ first_led: Math.round(number(event.currentTarget.value, 1, rule.last_led, 1)) }, true)} /></label>
          <label>Last LED <input type="number" min={rule.first_led} max="10" value={rule.last_led} onchange={(event) => change({ last_led: Math.round(number(event.currentTarget.value, rule.first_led, 10, 10)) }, true)} /></label>
        </div>
      {/if}

      <h3>Colour</h3>
      {#if indicator}
        <p>Turn signals are always green.</p>
      {:else}
        <div class="swatches">
          {#each swatches as colour}
            <button class:on={rule.colour.toUpperCase() === colour} style:background={colour} aria-label={`Use ${colour}`} title={colour} onclick={() => change({ colour }, true)}></button>
          {/each}
          <input type="color" aria-label="Custom colour" value={rule.colour} oninput={(event) => change({ colour: event.currentTarget.value.toUpperCase() })} onchange={() => change({}, true)} />
        </div>
      {/if}

      <h3>Pattern</h3>
      <div class="choice" role="group" aria-label="Pattern">
        {#each patterns as pattern}
          <button class:on={rule.pattern === pattern} aria-pressed={rule.pattern === pattern} title={PATTERNS[pattern] ?? ""} onclick={() => change({ pattern }, true)}>{pattern}</button>
        {/each}
      </div>
      {#if rule.pattern !== "Solid"}
        <label>Flashes per Second <input type="number" min="0.5" max="10" step="0.5" value={rule.flash_hz} onchange={(event) => change({ flash_hz: number(event.currentTarget.value, 0.5, 10, 3) }, true)} /></label>
      {/if}

      <h3>Brightness</h3>
      <label>Brightness <input type="range" min="0" max="1" step="0.05" value={rule.brightness} style="--fill:{rule.brightness * 100}%" oninput={(event) => change({ brightness: Number(event.currentTarget.value) })} onchange={() => change({}, true)} /><b use:typed={100}>{Math.round(rule.brightness * 100)}%</b></label>
      {#if dims !== null}
        <label class="look"><input type="checkbox" checked={dims} onchange={(event) => change({ dim_engine_off: event.currentTarget.checked }, true)} /> Dim While the Engine Is Off</label>
        {#if dims}
          <label>Dim To <input type="range" min="0" max="100" step="5" value={rule.engine_off} style="--fill:{rule.engine_off}%" oninput={(event) => change({ engine_off: Number(event.currentTarget.value) })} onchange={() => change({}, true)} /><b use:typed>{rule.engine_off}%</b></label>
        {/if}
      {/if}

      <h3>Priority</h3>
      <label>When two want the same lights, higher wins <input type="number" min="0" max="1000" value={rule.priority} onchange={(event) => change({ priority: Math.round(number(event.currentTarget.value, 0, 1000, 0)) }, true)} /></label>

      {#if rule.effect === "Fuel"}
        <label>Light up at or below (litres or kg) <input type="number" min="0" max="1000" value={rule.fuel_litres} onchange={(event) => change({ fuel_litres: number(event.currentTarget.value, 0, 1000, 0) }, true)} /></label>
      {/if}
    </section>
  </div>
</dialog>

<style>
  dialog { width: min(980px, calc(100vw - 40px)); max-height: calc(100vh - 60px); padding: 0; margin: auto; color: var(--kmd-text); background: var(--panel); border: 1px solid color-mix(in srgb, var(--kmd-glow) 45%, transparent); border-radius: 16px; }
  dialog[open] { display: flex; flex-direction: column; animation: open 0.22s cubic-bezier(0.2, 0.7, 0.2, 1); }
  dialog::backdrop { background: #000b; }
  @keyframes open { from { opacity: 0; transform: translateY(12px) scale(0.98); } }
  header { display: flex; align-items: center; gap: 14px; padding: 16px 20px; border-bottom: 1px solid var(--kmd-stroke); }
  header div { flex: 1; }
  h2 { display: flex; align-items: center; gap: 10px; font-size: 18px; }
  h3 { margin-top: 8px; font-size: 11px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--kmd-muted); }
  em { font-style: normal; font-size: 10.5px; padding: 1px 8px; border-radius: 99px; border: 1px solid currentColor; color: var(--kmd-live); }
  p { color: var(--kmd-muted); font-size: 12.5px; }
  p b { color: var(--kmd-text); }
  .body { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); min-height: 0; overflow-y: auto; }
  section { display: flex; flex-direction: column; gap: 10px; padding: 20px; }
  .preview { position: sticky; top: 0; align-self: start; border-inline-end: 1px solid var(--kmd-stroke); }
  .preview > span { color: var(--kmd-muted); font-size: 12px; }
  .bar, .caps { padding: 26px 18px; border-radius: 14px; background: #040508; box-shadow: inset 0 0 0 1px var(--kmd-stroke); }
  .bar { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 8px; min-height: 80px; }
  .bar i { height: 24px; border-radius: 7px; background: var(--led); box-shadow: 0 0 20px -2px var(--led); }
  .caps { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); justify-items: center; gap: 14px 8px; }
  .caps i { width: 34px; height: 34px; border-radius: 50%; border: 3px solid #05060a; background: var(--led); box-shadow: 0 0 18px -2px var(--led); }
  .choice { display: flex; flex-wrap: wrap; gap: 8px; }
  .choice button.on { border-color: var(--kmd-accent); background: var(--kmd-accent-subtle); }
  .swatches { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .swatches button { width: 28px; height: 28px; padding: 0; border-radius: 50%; border: 2px solid transparent; }
  .swatches button.on { border-color: var(--kmd-text); box-shadow: 0 0 10px color-mix(in srgb, var(--kmd-ink) 50%, transparent); }
  .swatches input { width: 44px; height: 30px; padding: 2px; }
  label { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  label.look { justify-content: flex-start; }
  label b { font-family: var(--font-numeric); min-width: 3.2em; text-align: end; }
  input[type="number"] { width: 100px; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  @media (max-width: 800px) { .body { grid-template-columns: minmax(0, 1fr); } .preview { position: static; border: 0; } }
</style>

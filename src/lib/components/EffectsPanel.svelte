<script lang="ts">
  import type { Rule, Options } from "../lighting";
  import EffectPicker from "./EffectPicker.svelte";
  import { PATTERNS } from "../effect-info";
  import Star from "./Star.svelte";
  import { ordered } from "../favourites.svelte";

  let { rules = $bindable(), options, showButtons, previewing = $bindable(), patternFrame, apply }: {
    rules: Rule[]; options: Options; showButtons: boolean; previewing: string | null;
    patternFrame: (rule: Rule, pattern: string, seconds: number) => Promise<number[][]>;
    apply: (change: { telemetry_effects: Rule[] }) => void;
  } = $props();

  let open = $state("");
  const groups: [string, (name: string) => boolean][] = [
    ["Rev lights", (name) => name.startsWith("RPM (")],
    ["Car systems", (name) => !name.startsWith("RPM (") && !name.includes("Flag") && !name.includes("Indicator")],
    ["Flags", (name) => name.includes("Flag")],
    ["Indicators", (name) => name.includes("Indicator")],
  ];
  const ruleFor = (name: string) => rules.find((rule) => rule.effect === name)
    ?? options.effects.find((entry) => entry.rule.effect === name)!.rule;
  const enabled = $derived(rules.filter((rule) => rule.enabled).length);

  function change(name: string, patch: Partial<Rule>) {
    const next = { ...$state.snapshot(ruleFor(name)), ...patch } as Rule;
    rules = rules.some((rule) => rule.effect === name)
      ? rules.map((rule) => (rule.effect === name ? next : rule))
      : [...rules, next];
  }

  function gearLimit(name: string, gear: number, text: string) {
    const limits = { ...ruleFor(name).gear_limits };
    const rpm = Math.round(Number(text));
    if (rpm >= 500 && rpm <= 50000) limits[gear] = rpm;
    else delete limits[gear];
    change(name, { gear_limits: limits });
  }

  function expand(name: string) {
    open = open === name ? "" : name;
    previewing = null;
  }
</script>

<div class="effects">
  <p class="intro">{enabled ? `${enabled} on.` : "All off."} While driving, the highest priority effect that is happening takes over the lights. An effect only fires in games that send its data.</p>
  {#each groups as [title, member]}
    <h3>{title}</h3>
    {#each ordered("effects", options.effects.filter((entry) => member(entry.rule.effect)), (entry) => entry.rule.effect) as entry (entry.rule.effect)}
      {@const name = entry.rule.effect}
      {@const rule = ruleFor(name)}
      <div class="effect" class:open={open === name}>
        <div class="line">
          <input type="checkbox" aria-label={`Enable ${name}`} checked={rule.enabled} onchange={(event) => change(name, { enabled: event.currentTarget.checked })} />
          <input type="color" class="dot" aria-label={`${name} colour`} value={name.includes("Indicator") ? "#00FF00" : rule.colour} disabled={name.includes("Indicator")} oninput={(event) => change(name, { colour: event.currentTarget.value.toUpperCase() })} />
          <Star list="effects" {name} />
          <button class="name" aria-expanded={open === name} onclick={() => expand(name)}>
            <span>{name}</span>
            {#if entry.live === true}<em class="now">Active now</em>{:else if entry.live === false}<em>Ready in this game</em>{/if}
            <i>{open === name ? "Hide" : "Edit"}</i>
          </button>
        </div>
        {#if open === name}
          <div class="editor">
            <p>Data from: {entry.games}.</p>
            {#if name.includes("Gradient")}
              <label>Second colour <input type="color" value={rule.secondary} oninput={(event) => change(name, { secondary: event.currentTarget.value.toUpperCase() })} /></label>
            {/if}
            <EffectPicker label="Pattern" title={`${name} pattern`} value={rule.pattern}
              items={options.patterns.map((pattern) => ({ value: pattern, name: pattern, description: PATTERNS[pattern] ?? "" }))}
              frame={(pattern, seconds) => patternFrame(rule, String(pattern), seconds)}
              onPick={(pattern) => { change(name, { pattern: String(pattern) }); apply({ telemetry_effects: $state.snapshot(rules) }); }} />
            {#if rule.pattern !== "Solid"}
              <label>Flashes per second <input type="number" min="0.5" max="10" step="0.5" value={rule.flash_hz} onchange={(event) => change(name, { flash_hz: Math.min(10, Math.max(0.5, Number(event.currentTarget.value) || 3)) })} /></label>
            {/if}
            {#if showButtons && !name.startsWith("RPM (")}
              <label>Show on <select value={rule.target} onchange={(event) => change(name, { target: event.currentTarget.value })}>{#each options.targets as target}<option>{target}</option>{/each}</select></label>
            {/if}
            <label>Priority <input type="number" min="0" max="1000" value={rule.priority} onchange={(event) => change(name, { priority: Math.min(1000, Math.max(0, Math.round(Number(event.currentTarget.value) || 0))) })} /></label>
            <label>Brightness <input type="range" min="0" max="1" step="0.05" value={rule.brightness} style="--fill:{rule.brightness * 100}%" oninput={(event) => change(name, { brightness: Number(event.currentTarget.value) })} /></label>
            <label>First LED <input type="number" min="1" max={rule.last_led} value={rule.first_led} onchange={(event) => change(name, { first_led: Math.min(rule.last_led, Math.max(1, Math.round(Number(event.currentTarget.value) || 1))) })} /></label>
            <label>Last LED <input type="number" min={rule.first_led} max="10" value={rule.last_led} onchange={(event) => change(name, { last_led: Math.min(10, Math.max(rule.first_led, Math.round(Number(event.currentTarget.value) || 10))) })} /></label>
            {#if name === "Fuel"}
              <label>Light up at or below (litres or kg) <input type="number" min="0" max="1000" value={rule.fuel_litres} onchange={(event) => change(name, { fuel_litres: Math.min(1000, Math.max(0, Number(event.currentTarget.value) || 0)) })} /></label>
            {/if}
            {#if name.includes("Per-Gear")}
              <div class="gears">
                {#each [1, 2, 3, 4, 5, 6, 7, 8] as gear}
                  <label>Gear {gear} <input type="number" min="500" max="50000" step="100" placeholder="game" value={rule.gear_limits[gear] ?? ""} onchange={(event) => gearLimit(name, gear, event.currentTarget.value)} /></label>
                {/each}
              </div>
            {/if}
            <button onclick={() => {
              if (!rules.some((item) => item.effect === name)) change(name, {});
              previewing = previewing === name ? null : name;
            }}>{previewing === name ? "Stop preview" : "Preview on the bar above"}</button>
          </div>
        {/if}
      </div>
    {/each}
  {/each}
</div>

<style>
  .effects { display: grid; }
  .intro { color: var(--kmd-muted); font-size: 12.5px; }
  h3 { margin: 18px 0 4px; font-size: 11px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--kmd-muted); }
  .effect { border-bottom: 1px solid var(--kmd-stroke); }
  .line { display: flex; align-items: center; gap: 12px; }
  .dot { width: 26px; height: 26px; padding: 0; border-radius: 50%; flex: none; }
  .name { flex: 1; display: flex; align-items: center; gap: 10px; min-height: 46px; padding: 0; background: transparent; border: 0; box-shadow: none; text-align: start; }
  .name span { flex: 1; }
  em { font-style: normal; font-size: 11px; padding: 2px 8px; border-radius: 99px; border: 1px solid var(--kmd-stroke); color: var(--kmd-muted); }
  em.now { color: var(--kmd-live); border-color: currentColor; }
  i { font-style: normal; font-size: 12px; color: var(--kmd-accent); }
  .editor { display: grid; gap: 10px; padding: 4px 0 16px 46px; }
  .editor p { color: var(--kmd-muted); font-size: 12px; }
  label { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  input[type="number"] { width: 100px; }
  input[type="range"] { width: min(260px, 55%); }
  .gears { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 8px 20px; }
  .editor > button { justify-self: start; }
</style>

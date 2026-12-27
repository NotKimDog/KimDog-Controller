<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Rule, Options, Settings } from "../lighting";
  import EffectSettings from "./EffectSettings.svelte";
  import { ALERTS } from "../effect-info";
  import Star from "./Star.svelte";
  import { ordered } from "../favourites.svelte";

  let { rules = $bindable(), editing = $bindable(), sets = $bindable(), options, buttonColours, telemetryOn, previewing = $bindable(), patternFrame, apply, onShow }: {
    rules: Rule[]; editing: string; sets: Record<string, Rule[]>; options: Options; buttonColours: string[]; telemetryOn: boolean; previewing: string | null;
    patternFrame: (rule: Rule, pattern: string, seconds: number) => Promise<number[][]>;
    apply: (change: Partial<Settings>) => void;
    onShow?: (pixels: number[][], under: number[][]) => Promise<unknown>;
  } = $props();

  const TRUCK_GAMES: Record<string, string> = { "American Truck Simulator": "ATS", "Euro Truck Simulator 2": "ETS2" };

  const showButtons = $derived(buttonColours.length > 0);
  let open = $state("");
  let search = $state("");
  let onlyOn = $state(false);
  let running = $state<{ game: string | null; truck: string | null }>({ game: null, truck: null });
  // The menus follow what is running until something else is picked.
  let chosenGame = $state<string | null>(null);
  let chosenTruck = $state<string | null>(null);

  $effect(() => {
    const check = () => invoke<typeof running>("driving").then((now) => {
      // Another game or truck: show it, whatever was being looked at.
      if (now.game && now.game !== running.game) chosenGame = chosenTruck = null;
      else if (now.truck && now.truck !== running.truck) chosenTruck = null;
      running = now;
    }).catch(() => {});
    check();
    const timer = setInterval(check, 2000);
    return () => clearInterval(timer);
  });

  const game = $derived(chosenGame ?? (running.game && options.games.includes(running.game) ? running.game : ""));
  const short = $derived(TRUCK_GAMES[game]);
  const trucks = $derived(short
    ? [...new Set([...Object.keys(sets).filter((name) => name.startsWith(`${short} · `)), ...(running.game === game && running.truck ? [running.truck] : [])])].sort()
    : []);
  const truck = $derived.by(() => {
    const wanted = chosenTruck ?? (running.game === game ? running.truck : null);
    return wanted && trucks.includes(wanted) ? wanted : "";
  });
  // A truck on show is the one being edited. Until it has a change of its own it
  // shows what it would use: the game's set, else the shared one.
  const source = $derived(truck && sets[truck] ? truck : game && sets[game] ? game : "");
  $effect(() => { editing = source; });

  const offers = (entry: Options["effects"][number]) =>
    !game || entry.played.includes(game) || (running.game === game && entry.live !== null);
  const groups: [string, string, (name: string) => boolean][] = [
    ["Truck Warnings", "Faults and speeding.", (name) => warnings.includes(name)],
    ["Truck Lamps", "Your dashboard lamps, each on its own LEDs.", (name) => lamps.includes(name)],
    ["Indicators", "Turn signals.", (name) => name.includes("Indicator")],
    ["Flags", "Race control.", (name) => name.includes("Flag")],
    ["Car Systems", "Driver aids, DRS, tyres and fuel.", (name) => !name.includes("Flag") && !name.includes("Indicator") && !isTruck(name)],
  ];
  const lamps = ["Parking Lights", "Low Beam", "High Beam", "Beacon", "Brake Lights", "Reversing", "Parking Brake", "Engine Brake", "Retarder", "Cruise Control", "Wipers", "Differential Lock", "Engine Off"];
  const warnings = ["Speeding", "Low Air Pressure", "Low Oil Pressure", "Coolant Warning", "Battery Warning", "Low AdBlue"];
  const isTruck = (name: string) => lamps.includes(name) || warnings.includes(name);
  // A dashboard worth of lamps that stay out of each other's way.
  const dash = ["Low Beam", "High Beam", "Parking Brake", "Engine Brake", "Retarder", "Cruise Control", ...warnings];

  const ruleFor = (name: string) => rules.find((rule) => rule.effect === name)
    ?? options.effects.find((entry) => entry.rule.effect === name)!.rule;
  const offered = $derived(options.effects.filter(offers));
  const enabled = $derived(offered.filter((entry) => ruleFor(entry.rule.effect).enabled).length);
  const shown = $derived(offered.filter((entry) => {
    const name = entry.rule.effect;
    const text = `${name} ${ALERTS[name]?.join(" ") ?? ""}`.toLowerCase();
    return text.includes(search.trim().toLowerCase()) && (!onlyOn || ruleFor(name).enabled);
  }));

  function change(name: string, patch: Partial<Rule>) {
    if (truck && !sets[truck]) {
      sets[truck] = $state.snapshot(rules);
      editing = truck;
    }
    const next = { ...$state.snapshot(ruleFor(name)), ...patch } as Rule;
    rules = rules.some((rule) => rule.effect === name)
      ? rules.map((rule) => (rule.effect === name ? next : rule))
      : [...rules, next];
  }

  function save() {
    const mode = rules.some((rule) => rule.enabled) ? { telemetry: true } : {};
    if (source) apply({ ...mode, effect_sets: $state.snapshot(sets) });
    else apply({ ...mode, telemetry_effects: $state.snapshot(rules) });
  }

  // Effects that are already on put the lights in telemetry mode too.
  $effect(() => {
    if (enabled && !telemetryOn) apply({ telemetry: true });
  });

  function toggle(name: string, on: boolean) {
    change(name, { enabled: on });
    save();
  }

  function giveOwnSet(name: string) {
    sets[name] = $state.snapshot(rules);
    apply({ effect_sets: $state.snapshot(sets) });
  }

  function removeSet() {
    const name = source;
    editing = "";
    delete sets[name];
    apply({ effect_sets: $state.snapshot(sets) });
  }

  function addDash() {
    for (const name of dash) change(name, { enabled: true });
    save();
  }

  function allOff() {
    for (const entry of offered) if (ruleFor(entry.rule.effect).enabled) change(entry.rule.effect, { enabled: false });
    save();
  }

  const truckEffect = (rule: Rule) => lamps.includes(rule.effect) || warnings.includes(rule.effect);
  const keeps = (rule: Rule) => rule.keep_rpm ?? truckEffect(rule);
  const places: [string, number, number][] = [["Left", 1, 2], ["Middle", 5, 6], ["Right", 9, 10], ["Whole Bar", 1, 10]];
  const badge = (rule: Rule) => !showButtons || rule.target === "Wheel LEDs" ? (keeps(rule) ? "RPM Bar Stays On" : "Takes Over the Bar")
    : rule.target === "Buttons" ? "Buttons Only" : keeps(rule) ? "Buttons + LEDs, RPM Bar On" : "Buttons + Whole Bar";

  function setKeep(name: string, on: boolean) {
    const rule = ruleFor(name);
    // Covering all ten would hide the RPM bar anyway, so move it to one end.
    change(name, on && rule.first_led === 1 && rule.last_led === 10 ? { keep_rpm: true, first_led: 1, last_led: 2 } : { keep_rpm: on });
    save();
  }

  function expand(name: string) {
    open = name;
    previewing = null;
  }

  // Headlight effects dim with the engine off unless told otherwise; other lamps can.
  const dims = (rule: Rule) => lamps.includes(rule.effect) && rule.effect !== "Engine Off"
    ? rule.dim_engine_off ?? ["Parking Lights", "Low Beam", "High Beam"].includes(rule.effect)
    : null;
</script>

<div class="effects">
  <div class="scope">
    <label>Game
      <select value={game} onchange={(event) => { chosenGame = event.currentTarget.value; chosenTruck = null; previewing = null; }}>
        <option value="">All Games</option>
        {#each options.games as name}<option value={name}>{name}{name === running.game ? " (running)" : ""}</option>{/each}
      </select>
    </label>
    {#if short}
      <label>Truck
        <select value={truck} onchange={(event) => { chosenTruck = event.currentTarget.value; previewing = null; }}>
          <option value="">Any Truck</option>
          {#each trucks as name}<option value={name}>{name.slice(short.length + 3)}{name === running.truck ? " (driving)" : ""}</option>{/each}
        </select>
      </label>
    {/if}
    <p class="using">
      {#if truck && !sets[truck]}<b>Showing {truck}.</b> It uses {source ? `the ${source} effects` : "the shared effects"} until you change something, then keeps its own set.
      {:else if source}<b>Editing the Set For {source}.</b> Changes here only affect it.
      {:else}<b>Editing the shared effects.</b> Every game without its own set uses these.{/if}
    </p>
    <div class="actions">
      {#if game && !truck && !sets[game]}<button class="primary" onclick={() => giveOwnSet(game)}>Give This Game Its Own Set</button>{/if}
      {#if source && (!truck || source === truck)}<button onclick={removeSet}>Remove This Set</button>{/if}
      {#if short}<button onclick={addDash}>Turn on the Truck Dashboard</button>{/if}
      {#if enabled}<button onclick={allOff}>Turn These Off</button>{/if}
    </div>
    {#if short && !trucks.length}<small>Get into a truck with the game running and it appears here.</small>{/if}
  </div>

  <details>
    <summary>How These Work</summary>
    <ul>
      <li>An effect only lights when the game reports that it is happening.</li>
      <li>If several want the bar at once, the one with the highest priority wins.</li>
      <li>Click an effect to choose where it shows and whether the RPM bar stays on. Ones that keep it on can show together.</li>
      <li>The redline flash and your turn signals go on top of everything.</li>
      <li>A truck's set is used before its game's set, and the game's before the shared one.</li>
    </ul>
  </details>

  <div class="filter">
    <input type="search" placeholder="Search Effects" aria-label="Search Effects" bind:value={search} />
    <label class="check"><input type="checkbox" bind:checked={onlyOn} /> Only the Ones That Are On</label>
    <span>{enabled} of {offered.length} on</span>
  </div>

  {#each groups as [title, about, member]}
    {@const entries = ordered("effects", shown.filter((entry) => member(entry.rule.effect)), (entry) => entry.rule.effect)}
    {#if entries.length}
      <h3>{title} <small>{about}</small></h3>
      <div class="grid">
        {#each entries as entry (entry.rule.effect)}
          {@const name = entry.rule.effect}
          {@const rule = ruleFor(name)}
          {@const signal = name.includes("Indicator")}
          <div class="effect" class:on={rule.enabled} style="--colour:{signal ? '#00FF00' : rule.colour}">
            <div class="line">
              <input type="checkbox" class="switch" aria-label={`Enable ${name}`} checked={rule.enabled} onchange={(event) => toggle(name, event.currentTarget.checked)} />
              <button class="title" aria-haspopup="dialog" onclick={() => expand(name)}>
                <strong>{name}</strong>
                {#if entry.live === true}<em class="now">Active now</em>{/if}
              </button>
              <Star list="effects" {name} />
            </div>
            <button class="body" aria-haspopup="dialog" onclick={() => expand(name)}>
              <span class="what">{ALERTS[name]?.[0]}</span>
              <span class="strip" aria-label={`LEDs ${rule.first_led} to ${rule.last_led}`}>
                {#each { length: 10 } as _, led}
                  <i class:lit={(!showButtons || rule.target !== "Buttons") && led + 1 >= rule.first_led && led + 1 <= rule.last_led}></i>
                {/each}
                <b>Customise</b>
              </span>
              <small>{badge(rule)}</small>
            </button>
          </div>
        {/each}
      </div>
    {/if}
  {/each}
  {#if !shown.length}<p class="using">Nothing matches that search.</p>{/if}
</div>

{#if open}
  {@const entry = options.effects.find((item) => item.rule.effect === open)!}
  <EffectSettings rule={ruleFor(open)} games={entry.games} live={entry.live} patterns={options.patterns}
    {buttonColours} keeps={keeps(ruleFor(open))} dims={dims(ruleFor(open))} {onShow}
    change={(patch, andSave) => { change(open, patch); if (andSave) save(); }}
    setKeep={(on) => setKeep(open, on)} toggle={(on) => toggle(open, on)}
    frame={patternFrame} onClose={() => (open = "")} />
{/if}

<style>
  .effects { display: grid; gap: 12px; }
  .scope { display: flex; align-items: center; flex-wrap: wrap; gap: 12px 18px; padding: 16px; border: 1px solid color-mix(in srgb, var(--kmd-glow) 35%, transparent); border-radius: var(--radius); background: color-mix(in srgb, var(--kmd-glow) 8%, transparent); }
  .scope label { display: flex; align-items: center; gap: 10px; font-weight: 700; }
  .scope .using, .scope small { flex-basis: 100%; }
  .using { color: var(--kmd-muted); font-size: 12.5px; }
  .using b { color: var(--kmd-text); }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  small { color: var(--kmd-muted); font-size: 12px; }
  summary { cursor: pointer; color: var(--kmd-accent); font-size: 12.5px; }
  ul { margin: 8px 0 0; padding-inline-start: 18px; color: var(--kmd-muted); font-size: 12.5px; line-height: 1.7; }
  .filter { display: flex; align-items: center; flex-wrap: wrap; gap: 14px; }
  .filter input[type="search"] { flex: 1; min-width: 180px; }
  .filter span { color: var(--kmd-muted); font-size: 12px; font-family: var(--font-numeric); }
  .check { display: flex; align-items: center; gap: 8px; }
  h3 { margin: 10px 0 0; font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; }
  h3 small { margin-inline-start: 10px; letter-spacing: normal; text-transform: none; font-weight: 400; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 12px; align-items: start; }
  .effect { display: grid; gap: 8px; padding: 14px; border: 1px solid var(--kmd-stroke); border-radius: var(--radius); background: color-mix(in srgb, var(--kmd-sink) 25%, transparent); }
  .effect.on { border-color: color-mix(in srgb, var(--colour) 55%, transparent); background: color-mix(in srgb, var(--colour) 7%, color-mix(in srgb, var(--kmd-sink) 25%, transparent)); }
  .line { display: flex; align-items: center; gap: 10px; }
  .title, .body { padding: 0; background: transparent; border: 0; box-shadow: none; text-align: start; }
  .title:hover:not(:disabled), .body:hover:not(:disabled) { background: transparent; }
  .title { flex: 1; display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  .body { display: grid; gap: 8px; width: 100%; font-weight: 400; }
  .what { color: var(--kmd-muted); font-size: 12.5px; min-height: 2.6em; }
  .body b { margin-inline-start: auto; font-size: 12px; color: var(--kmd-accent); }
  .effect:hover { border-color: var(--kmd-accent); }
  .strip { display: flex; align-items: center; gap: 4px; }
  .strip i { width: 11px; height: 11px; border-radius: 50%; background: color-mix(in srgb, var(--kmd-ink) 9%, transparent); }
  .strip i.lit { background: color-mix(in srgb, var(--colour) 35%, color-mix(in srgb, var(--kmd-ink) 12%, var(--kmd-surface))); }
  .effect.on .strip i.lit { background: var(--colour); box-shadow: 0 0 8px var(--colour); }
  em { font-style: normal; font-size: 10.5px; padding: 1px 8px; border-radius: 99px; border: 1px solid currentColor; color: var(--kmd-live); }
</style>

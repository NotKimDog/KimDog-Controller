<script lang="ts">
  import { hasMoza, plugged } from "../maker.svelte";
  import { briefly } from "../briefly.svelte";
  import { autosave } from "../autosave.svelte";
  import { typed } from "../typed-value";
  import DeviceHeader from "../components/DeviceHeader.svelte";
  import { ordered } from "../favourites.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { privacy } from "../privacy.svelte";
  import { every } from "../ui.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Axis = { id: string; device_id: string; device: string; name: string; standard_axis: string | null; raw: number; min: number; max: number };
  type Binding = { source: string; invert: boolean; deadzone_percent: number; curve: number; smoothing_ms: number; low: number; high: number };
  type Settings = { enabled: boolean; axes: Binding[] };
  type Sample = { travel: number; output: number };
  type View = { settings: Settings; axes: Axis[]; status: string; axis_sample_gap_ms: number | null;
    timing: { direct_input_ms: number | null; direct_input_device: string | null; vjoy_ms: number | null };
    trace: (Sample | null)[];
  };

  import HardwarePanel from "../components/HardwarePanel.svelte";
  let { platform }: { platform: string | undefined } = $props();
  const devices = plugged();
  // Another make has nothing stored on it to show, only what KimDog sends on.
  const moza = $derived(hasMoza(devices(), "pedals"));
  let chosen = $state("device");
  const tab = $derived(moza ? chosen : "output");
  const linux = $derived(platform === "Linux");
  const supported = $derived(linux || platform === "Windows");
  const pedals = [
    { label: "Throttle", output: "X", names: /\b(throttle|accelerator|gas pedal)\b/i },
    { label: "Brake", output: "Y", names: /\bbrake\b/i },
    { label: "Clutch", output: "Z", names: /\bclutch\b/i },
  ];
  /** How much history each graph shows. */
  const HISTORY_MS = 5000;

  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let axes = $derived(view?.axes.filter((axis) => axis.max > axis.min) ?? []);
  let history = $state.raw<{ at: number; samples: (Sample | null)[] }[]>([]);
  let message = $state("");
  briefly(() => message, () => message = "");
  let error = $state("");
  let readError = $state("");
  let capture = $state<number | null>(null);
  let baseline = new Map<string, number>();
  let autoApplied = false;
  let manualChanged = false;
  let pending = false;


  function fraction(axis: Axis) {
    return Math.max(0, Math.min(1, (axis.raw - axis.min) / (axis.max - axis.min)));
  }

  // What the pedal set itself reports, before any mapping here.
  const travel = $derived(pedals.map((_, index) => {
    const axis = axes.find((item) => item.id === draft?.axes[index].source);
    return axis ? fraction(axis) * 100 : null;
  }));
  /** Same deadzone and curve maths as the input engine. */
  function shape(binding: Binding, travel: number) {
    const deadzone = binding.deadzone_percent / 100;
    if (binding.high > binding.low) travel = Math.max(0, Math.min(1, (travel * 1000 - binding.low) / (binding.high - binding.low)));
    const live = travel <= deadzone ? 0 : (travel - deadzone) / (1 - deadzone);
    return binding.curve ? Math.pow(live, Math.pow(2, binding.curve / 50)) : live;
  }

  function curvePath(binding: Binding) {
    return Array.from({ length: 51 }, (_, step) => `${step ? "L" : "M"}${step * 2},${100 - shape(binding, step / 50) * 100}`).join("");
  }

  function tracePath(index: number, field: keyof Sample) {
    const now = history.at(-1)?.at ?? 0;
    let path = "";
    let drawing = false;
    for (const entry of history) {
      const sample = entry.samples[index];
      if (!sample) { drawing = false; continue; }
      const x = 300 - (now - entry.at) / HISTORY_MS * 300;
      path += `${drawing ? "L" : "M"}${x.toFixed(1)},${(100 - sample[field] * 100).toFixed(1)}`;
      drawing = true;
    }
    return path;
  }

  // Pedals that keep no calibration of their own have their ends found here:
  // the lowest and highest seen while they are pressed and let go.
  let calibrating = $state<{ index: number; low: number; high: number } | null>(null);
  const travelOf = (binding: Binding) => {
    const axis = axes.find((item) => item.id === binding.source);
    return axis ? (binding.invert ? 1 - fraction(axis) : fraction(axis)) : null;
  };
  function calibrate(index: number) {
    const now = draft && travelOf(draft.axes[index]);
    if (now === null) return;
    calibrating = { index, low: now, high: now };
    message = "";
  }
  function finishCalibration() {
    if (!draft || !calibrating) return;
    const { index, low, high } = calibrating;
    calibrating = null;
    manualChanged = true;
    if (high - low < 0.2) { message = "The pedal barely moved, so nothing was changed. Try again and press it all the way."; return; }
    // Just inside the ends, so rest is 0% and a full press reaches 100%.
    const margin = (high - low) * 0.01;
    Object.assign(draft.axes[index], { low: Math.round((low + margin) * 1000), high: Math.round((high - margin) * 1000) });
  }
  /** Another axis has other ends. */
  function uncalibrate(index: number) {
    calibrating = null;
    if (draft) Object.assign(draft.axes[index], { low: 0, high: 0 });
  }

  // Other makes, often plugged into the base where they cannot be told apart by
  // name: pressing each one in turn finds its axis, direction and ends at once.
  let guide = $state<{ step: number; seen: Record<string, { start: number; low: number; high: number }> } | null>(null);
  const steps = [0, 1, 2];
  /** A base's first axis is its steering, which is never a pedal. */
  const couldBePedal = (axis: Axis) => !(axis.standard_axis === "x" && !/pedal/i.test(axis.device) && devices()?.some((device) => device.kind === "wheelbase" && device.connected));
  function watch() {
    if (!guide) return;
    const seen = { ...guide.seen };
    for (const axis of axes.filter(couldBePedal)) {
      const now = fraction(axis);
      const was = seen[axis.id] ?? { start: now, low: now, high: now };
      seen[axis.id] = { start: was.start, low: Math.min(was.low, now), high: Math.max(was.high, now) };
    }
    guide = { ...guide, seen };
  }
  function begin() {
    capture = null;
    calibrating = null;
    manualChanged = true;
    message = "";
    guide = { step: 0, seen: {} };
  }
  function next(skip: boolean) {
    if (!guide || !draft) return;
    const index = steps[guide.step];
    if (skip) Object.assign(draft.axes[index], { source: "", invert: false, low: 0, high: 0 });
    else {
      const taken = steps.slice(0, guide.step).map((step) => draft!.axes[step].source);
      const moved = Object.entries(guide.seen).filter(([id]) => !taken.includes(id))
        .sort(([, a], [, b]) => (b.high - b.low) - (a.high - a.low))[0];
      if (!moved || moved[1].high - moved[1].low < 0.2) { message = "No pedal moved far enough. Press it all the way down and let go."; return; }
      const [source, { start, low, high }] = moved;
      // Resting nearer the top means the axis counts down as it is pressed.
      const invert = start - low > high - start;
      const margin = (high - low) * 0.01;
      const [from, to] = invert ? [1 - high, 1 - low] : [low, high];
      Object.assign(draft.axes[index], { source, invert, low: Math.round((from + margin) * 1000), high: Math.round((to - margin) * 1000) });
    }
    message = "";
    if (guide.step + 1 < steps.length) guide = { step: guide.step + 1, seen: {} };
    else {
      guide = null;
      if (draft.axes.some((axis) => axis.source)) draft.enabled = true;
      message = "Your pedals are set up.";
    }
  }
  // With no pedal device to name, say what they are coming through.
  const through = $derived.by(() => {
    if (moza || devices()?.some((device) => device.kind === "pedals" && device.connected)) return undefined;
    const axis = axes.find((item) => draft?.axes.some((binding) => binding.source === item.id));
    return axis ? { name: `Through ${axis.device}`, kind: "pedals", connected: true } : undefined;
  });

  // The bottom bar shows the same, so it is noted for it.
  $effect(() => {
    if (!draft || !axes.length) return;
    if (through) localStorage.setItem("pedalsThrough", through.name);
    else localStorage.removeItem("pedalsThrough");
  });

  // A second base the user marked as just for these pedals.
  let pedalBases = $state<string[]>([]);
  onMount(() => { void invoke<string[]>("pedals_only_bases").then((ids) => pedalBases = ids).catch(() => {}); });
  async function baseAgain() {
    try {
      for (const id of pedalBases) await invoke("set_pedals_only", { id, pedalsOnly: false });
      pedalBases = [];
    } catch (reason) { error = String(reason); }
  }

  function suggest() {
    if (!draft) return 0;
    const reserved = new Set(draft.axes.map((item) => item.source));
    const crp = axes.filter((axis) => /\bmoza\b.*\bcrp\b/i.test(axis.device));
    const oneCrp = new Set(crp.map((axis) => axis.device_id)).size === 1;
    let assigned = 0;

    for (const [index, pedal] of pedals.entries()) {
      if (draft.axes[index].source && (!linux || draft.axes[index].source.startsWith("linux:"))) continue;
      const named = axes.filter((axis) => !reserved.has(axis.id) && pedal.names.test(axis.name));
      const standard = oneCrp ? crp.filter((axis) =>
        !reserved.has(axis.id) && (
          axis.standard_axis === pedal.output.toLowerCase() ||
          (linux && axis.name.toUpperCase() === "R" + pedal.output)
        )
      ) : [];
      const matches = named.length ? named : standard;
      if (matches.length === 1) {
        draft.axes[index] = { ...draft.axes[index], source: matches[0].id, invert: false, low: 0, high: 0 };
        reserved.add(matches[0].id);
        assigned += 1;
      }
    }
    return assigned;
  }

  // A MOZA pedal applies its own curve and range before anything reads it, so
  // shaping it again here would apply a curve twice.
  const shapesItself = (source: string) => /\bmoza\b/i.test(axes.find((axis) => axis.id === source)?.device ?? "");
  $effect(() => {
    for (const binding of draft?.axes ?? []) {
      if ((binding.deadzone_percent || binding.curve) && shapesItself(binding.source)) {
        binding.deadzone_percent = 0;
        binding.curve = 0;
      }
    }
  });

  async function refresh() {
    if (pending) return;
    pending = true;
    try {
      view = await invoke<View>("get_pedals");
      draft ??= { enabled: view.settings.enabled, axes: view.settings.axes.map((axis) => ({ ...axis })) };
      readError = "";
      const now = performance.now();
      // One sample older than the graph is kept, so each line runs off the left edge.
      const first = history.findIndex((entry) => now - entry.at <= HISTORY_MS);
      history = [...history.slice(first < 0 ? history.length : Math.max(0, first - 1)), { at: now, samples: view.trace }];
      if (!autoApplied && !manualChanged && axes.length) {
        autoApplied = suggest() > 0;
        if (autoApplied) message = "Detected pedal axes. Check the bars follow your feet.";
      }
      watch();
      if (calibrating && draft) {
        const now = travelOf(draft.axes[calibrating.index]);
        if (now !== null) calibrating = { ...calibrating, low: Math.min(calibrating.low, now), high: Math.max(calibrating.high, now) };
      }
      if (capture !== null) {
        const movements = axes.flatMap((axis) => {
          const start = baseline.get(axis.id);
          if (start === undefined || draft?.axes.some((item, index) => index !== capture && item.source === axis.id)) return [];
          return [{ axis, delta: fraction(axis) - start }];
        }).filter(({ delta }) => Math.abs(delta) >= 0.18);
        if (movements.length === 1) {
          const { axis, delta } = movements[0];
          draft.axes[capture] = { ...draft.axes[capture], source: axis.id, invert: delta < 0, low: 0, high: 0 };
          message = `Assigned ${pedals[capture].label.toLowerCase()} to ${axis.name}.`;
          capture = null;
        }
      }
    } catch (reason) {
      readError = String(reason);
      view = null;
    } finally {
      pending = false;
    }
  }

  function startCapture(index: number) {
    manualChanged = true;
    capture = index;
    baseline = new Map(axes.map((axis) => [axis.id, fraction(axis)]));
    message = "";
  }

  autosave(() => draft, () => view?.settings, async (pedals) => {
    error = "";
    try {
      await invoke("save_virtual_pedals", { pedals });
      message = "Saved.";
    } catch (reason) {
      message = "";
      error = String(reason);
    }
  });

  onMount(() => {
    if (!supported) return;
    void refresh();
    return every(16, refresh);
  });
</script>

<div class="page wide device-page">
  <DeviceHeader title="Pedals" kind="pedals" device={through} />
  {#if pedalBases.length}
    <div class="only"><span>A second wheel base is being used just for its pedals.</span><button type="button" onclick={baseAgain}>Use It as a Wheel Base Again</button></div>
  {/if}
  {#if moza}
    <div class="tabs" role="tablist">
      <button type="button" role="tab" aria-selected={tab === "device"} class:active={tab === "device"} onclick={() => chosen = "device"}>Device</button>
      <button type="button" role="tab" aria-selected={tab === "output"} class:active={tab === "output"} onclick={() => chosen = "output"}>{linux ? "Virtual Output" : "vJoy output"}</button>
      <button type="button" role="tab" aria-selected={tab === "settings"} class:active={tab === "settings"} onclick={() => chosen = "settings"}>Settings</button>
    </div>
  {/if}

  {#if tab === "device"}
    <HardwarePanel kind="pedals" live={travel} />
  {:else if tab === "settings"}
    <HardwarePanel kind="pedals" settingsOnly />
  {:else if !supported}
    <p>Live pedal input and vJoy output are currently available on Windows and Linux.</p>
  {:else}
    {#if readError || error}<p class="error" role="alert">{privacy.text(readError || error)}</p>{/if}
    {#if draft}
      <form class="vjoy" onsubmit={(event) => event.preventDefault()}>
        <fieldset>
          {#if !axes.length}<p class="card">No physical axes with a reported range are available. Connect a pedal set to see live readings.</p>{/if}
          <section class="card graph">
            <div class="head">
              <h2>Sent To {linux ? "the virtual controller" : "vJoy"}</h2>
              <div class="legend">
                {#each [...pedals.entries()].reverse() as [index, pedal] (pedal.label)}
                  {@const sent = view?.trace[index]}
                  <span class={pedal.label.toLowerCase()}><i></i>{pedal.label} <strong>{sent ? `${Math.round(sent.output * 100)}%` : "—"}</strong></span>
                {/each}
              </div>
            </div>
            <svg class="history" viewBox="0 0 300 100" preserveAspectRatio="none" role="img" aria-label="Pedal output over the last five seconds">
              <path class="guide" d="M0,50H300" />
              {#each pedals as pedal, index (pedal.label)}
                <path class="trace {pedal.label.toLowerCase()}" d={tracePath(index, "output")} />
              {/each}
            </svg>
          </section>
          {#if !moza || pedalBases.length}
            <section class="card">
              {#if guide}
                {@const name = pedals[steps[guide.step]].label.toLowerCase()}
                <p role="status">Step {guide.step + 1} of {steps.length}: press the <strong>{name}</strong> all the way down, let it go, then press Next. Leave the wheel and other pedals still.</p>
                <div class="source">
                  <button type="button" class="primary" onclick={() => next(false)}>Next</button>
                  <button type="button" onclick={() => next(true)}>I Have No {pedals[steps[guide.step]].label}</button>
                  <button type="button" onclick={() => { guide = null; message = ""; }}>Cancel</button>
                </div>
              {:else}
                <p>Set up each pedal by pressing it, whether they plug into your wheel base or into USB.</p>
                <div class="source"><button type="button" class="primary" disabled={!axes.length} onclick={begin}>Set Up My Pedals</button></div>
              {/if}
            </section>
          {/if}
          <div class="vjoy-cols three">
            {#each [...pedals.entries()].reverse() as [index, pedal] (pedal.label)}
              {@const binding = draft.axes[index]}
              {@const axis = axes.find((item) => item.id === binding.source)}
              {@const travel = axis ? (binding.invert ? 1 - fraction(axis) : fraction(axis)) : null}
              {@const sent = view?.trace[index]}
              {@const extras = [binding.invert && "inverted", binding.smoothing_ms && `${binding.smoothing_ms} ms smoothing`].filter(Boolean)}
              <section class="card">
                <div class="head">
                  <h2>{pedal.label}</h2>
                  <strong class="percent">{sent ? `${Math.round(sent.output * 100)}%` : "—"}</strong>
                </div>
                <div class="vjoy-bar" aria-hidden="true"><span style:width={`${(sent?.output ?? 0) * 100}%`}></span></div>
                {#if shapesItself(binding.source)}
                  <p class="same">Uses the curve and range from the Device tab, exactly as your games get them.</p>
                {:else}
                <div class="setup">
                  <svg class="response" viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label={`${pedal.label} deadzone and curve`}>
                    <path class="guide" d="M0,100L100,0" />
                    <path class="out" d={curvePath(binding)} />
                    {#if travel !== null}<circle cx={travel * 100} cy={100 - shape(binding, travel) * 100} r="3.5" />{/if}
                  </svg>
                  <div class="tuning">
                    <label><span>Deadzone<output use:typed>{binding.deadzone_percent ? `${binding.deadzone_percent}%` : "Off"}</output></span>
                      <input type="range" min="0" max="100" bind:value={binding.deadzone_percent} style="--fill:{binding.deadzone_percent}%" onchange={() => manualChanged = true} /></label>
                    <label><span>Curve<output use:typed>{binding.curve ? (binding.curve > 0 ? `+${binding.curve}` : binding.curve) : "Linear"}</output></span>
                      <input type="range" min="-100" max="100" step="5" bind:value={binding.curve} style="--fill:{(binding.curve + 100) / 2}%" onchange={() => manualChanged = true} /></label>
                    {#if binding.deadzone_percent === 100}<p>A 100% deadzone holds this pedal at 0%.</p>{/if}
                  </div>
                </div>
                {/if}
                <div class="source">
                  <select aria-label={`${pedal.label} input axis`} bind:value={binding.source} onchange={() => { manualChanged = true; capture = null; uncalibrate(index); }}>
                    <option value="">No input axis</option>
                    {#if binding.source && !axis}<option value={binding.source}>Saved Axis Unavailable</option>{/if}
                    {#each ordered("devices", axes, (item) => `${item.device} · ${item.name}`) as item (item.id)}<option value={item.id}>{item.device} · {item.name}</option>{/each}
                  </select>
                  {#if capture === index}
                    <button type="button" onclick={() => capture = null}>Cancel</button>
                  {:else}
                    <button type="button" disabled={!axes.length} title="Press the pedal to assign it" onclick={() => startCapture(index)}>Assign</button>
                  {/if}
                </div>
                {#if capture === index}<p role="status">Press only the {pedal.label.toLowerCase()} pedal.</p>{/if}
                {#if axis && !shapesItself(binding.source)}
                  {#if calibrating?.index === index}
                    <p role="status">Press the {pedal.label.toLowerCase()} all the way down, let it go, then press Done. Travel so far: {Math.round(calibrating.low * 100)}% to {Math.round(calibrating.high * 100)}%.</p>
                    <div class="source"><button type="button" class="primary" onclick={finishCalibration}>Done</button><button type="button" onclick={() => calibrating = null}>Cancel</button></div>
                  {:else}
                    <div class="source">
                      <button type="button" disabled={!!calibrating} onclick={() => calibrate(index)}>{binding.high ? "Calibrate Again" : "Calibrate"}</button>
                      {#if binding.high}<button type="button" onclick={() => uncalibrate(index)}>Remove Calibration</button>{/if}
                    </div>
                  {/if}
                {/if}
                <details>
                  <summary>More Settings{#if extras.length}<span>{extras.join(" · ")}</span>{/if}</summary>
                  <div class="tuning more">
                    <label><span>Smoothing<output use:typed>{binding.smoothing_ms ? `${binding.smoothing_ms} ms` : "Off"}</output></span>
                      <input type="range" min="0" max="500" step="5" bind:value={binding.smoothing_ms} style="--fill:{binding.smoothing_ms / 5}%" onchange={() => manualChanged = true} /></label>
                    <label class="vjoy-toggle"><input type="checkbox" bind:checked={binding.invert} onchange={() => { manualChanged = true; uncalibrate(index); }} /> Invert the Axis</label>
                  </div>
                </details>
              </section>
            {/each}
          </div>
          <div class="vjoy-foot">
            <label class="vjoy-toggle"><input type="checkbox" bind:checked={draft.enabled} /> Enable {linux ? "KimDog Virtual Controller" : "vJoy Device 1"} output</label>
            <div class="state">
              <p>{view?.status ?? "Virtual Output Status Unavailable"}</p>
              {#if view?.axis_sample_gap_ms}<p>Last physical input sampling gap over 100 ms: {view.axis_sample_gap_ms} ms</p>{/if}
              {#if view?.timing.direct_input_ms}<p>Last slow DirectInput read · {view.timing.direct_input_device} · {view.timing.direct_input_ms} ms</p>{/if}
              {#if view?.timing.vjoy_ms}<p>Last slow vJoy update · {view.timing.vjoy_ms} ms</p>{/if}
              {#if message}<p role="status">{privacy.text(message)}</p>{/if}
            </div>
            <button type="button" disabled={!axes.length} onclick={() => {
              manualChanged = true;
              capture = null;
              message = suggest() ? "Detected pedal axes. Check the bars follow your feet." : "No additional axes could be identified. Choose an axis or assign it by pressing a pedal.";
            }}>Detect Axes</button>
            <small class="auto">Changes save as you make them.</small>
          </div>
        </fieldset>
      </form>
    {:else if !readError}
      <Spinner label="Looking for pedal input…" />
    {/if}
  {/if}
</div>

<style>
  p { color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); margin-bottom: 12px; }
  .legend { display: flex; flex-wrap: wrap; gap: 18px; color: var(--kmd-muted); font-size: 12.5px; font-weight: 400; }
  .legend span { display: flex; align-items: center; gap: 6px; }
  .legend strong { min-width: 2.8em; color: var(--kmd-text); font-variant-numeric: tabular-nums; }
  .legend i { width: 10px; height: 3px; border-radius: 2px; background: currentColor; }
  .legend .clutch i { color: var(--kmd-accent); }
  .legend .brake i { color: var(--kmd-warning); }
  .legend .throttle i { color: var(--kmd-live); }
  svg { display: block; background: var(--kmd-canvas); border: 1px solid var(--kmd-stroke); border-radius: var(--radius-sm); }
  .graph { display: flex; flex: 1; flex-direction: column; }
  .history { flex: 1 1 110px; width: 100%; height: 0; min-height: 110px; }
  .response { flex: none; width: 168px; height: 168px; overflow: visible; }
  path { fill: none; stroke-width: 2; vector-effect: non-scaling-stroke; }
  path.guide { stroke: var(--kmd-stroke-hover); stroke-width: 1; stroke-dasharray: 4 4; }
  path.out, path.trace.clutch { stroke: var(--kmd-accent); }
  path.trace.brake { stroke: var(--kmd-warning); }
  path.trace.throttle { stroke: var(--kmd-live); }
  circle { fill: #fff; }
  .percent { font-family: var(--font-numeric); font-size: 22px; font-variant-numeric: tabular-nums; }
  .same { margin: 0; }
  .only { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 10px; color: var(--kmd-muted); font-size: 12.5px; }
  .setup { display: flex; align-items: center; gap: 20px; }
  .tuning { display: grid; flex: 1; gap: 18px; min-width: 0; }
  .tuning label:not(.vjoy-toggle) { display: grid; gap: 4px; }
  .tuning span { display: flex; justify-content: space-between; }
  output { color: var(--kmd-accent); font-variant-numeric: tabular-nums; }
  .source { display: flex; gap: 8px; }
  .source select { flex: 1; min-width: 0; }
  summary { cursor: pointer; color: var(--kmd-muted); font-size: 12.5px; }
  summary span { margin-left: 10px; color: var(--kmd-accent); }
  .more { margin-top: 12px; }
</style>

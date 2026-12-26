<script lang="ts">
  import { ordered } from "../favourites.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { privacy } from "../privacy.svelte";
  import { every } from "../ui.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Axis = { id: string; device_id: string; device: string; name: string; standard_axis: string | null; raw: number; min: number; max: number };
  type Binding = { source: string; invert: boolean; deadzone_percent: number; curve: number; smoothing_ms: number; rate_limit: number };
  type Settings = { enabled: boolean; axes: Binding[] };
  type Sample = { travel: number; output: number };
  type View = { settings: Settings; axes: Axis[]; status: string; axis_sample_gap_ms: number | null;
    timing: { direct_input_ms: number | null; direct_input_device: string | null; vjoy_ms: number | null };
    trace: (Sample | null)[];
  };

  import HardwarePanel from "../components/HardwarePanel.svelte";
  let { platform }: { platform: string | undefined } = $props();
  let tab = $state("device");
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
  let saving = $state(false);
  let message = $state("");
  let error = $state("");
  let readError = $state("");
  let capture = $state<number | null>(null);
  let baseline = new Map<string, number>();
  let autoApplied = false;
  let manualChanged = false;
  let pending = false;

  const unsaved = $derived(!!draft && !!view && JSON.stringify(draft) !== JSON.stringify(view.settings));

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
        draft.axes[index] = { ...draft.axes[index], source: matches[0].id, invert: false };
        reserved.add(matches[0].id);
        assigned += 1;
      }
    }
    return assigned;
  }

  async function refresh() {
    if (pending) return;
    pending = true;
    try {
      view = await invoke<View>("get_pedals");
      draft ??= { enabled: view.settings.enabled, axes: view.settings.axes.map((axis) => ({ ...axis })) };
      readError = "";
      const now = performance.now();
      history = [...history.filter((entry) => now - entry.at <= HISTORY_MS), { at: now, samples: view.trace }];
      if (!autoApplied && !manualChanged && axes.length) {
        autoApplied = suggest() > 0;
        if (autoApplied) message = "Detected pedal axes. Check the bars and save the assignments.";
      }
      if (capture !== null) {
        const movements = axes.flatMap((axis) => {
          const start = baseline.get(axis.id);
          if (start === undefined || draft?.axes.some((item, index) => index !== capture && item.source === axis.id)) return [];
          return [{ axis, delta: fraction(axis) - start }];
        }).filter(({ delta }) => Math.abs(delta) >= 0.18);
        if (movements.length === 1) {
          const { axis, delta } = movements[0];
          draft.axes[capture] = { ...draft.axes[capture], source: axis.id, invert: delta < 0 };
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

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!draft || saving) return;
    manualChanged = true;
    saving = true;
    capture = null;
    message = "";
    error = "";
    try {
      await invoke("save_virtual_pedals", { pedals: $state.snapshot(draft) });
      message = "Pedal settings saved.";
    } catch (reason) {
      error = String(reason);
    } finally {
      saving = false;
    }
  }

  onMount(() => {
    if (!supported) return;
    void refresh();
    return every(33, refresh);
  });
</script>

{#if saving}<Spinner floating label="Saving…" />{/if}

<div class="page wide">
  <header>
    <h1>Pedals</h1>
    {#if supported}<p>Test every pedal on one screen: what the hardware reports against what the game receives.</p>{/if}
  </header>
  <div class="tabs" role="tablist">
    <button type="button" role="tab" aria-selected={tab === "device"} class:active={tab === "device"} onclick={() => tab = "device"}>Device</button>
    <button type="button" role="tab" aria-selected={tab === "output"} class:active={tab === "output"} onclick={() => tab = "output"}>{linux ? "Virtual output" : "vJoy output"}</button>
  </div>

  {#if tab === "device"}
    <HardwarePanel kind="pedals" live={travel} />
  {:else if !supported}
    <p>Live pedal input and vJoy output are currently available on Windows and Linux.</p>
  {:else}
    {#if readError || error}<p class="error" role="alert">{privacy.text(readError || error)}</p>{/if}
    {#if draft}
      <form onsubmit={save}>
        <fieldset disabled={saving}>
          {#if !axes.length}<p class="card">No physical axes with a reported range are available. Connect a pedal set to see live readings.</p>{/if}
          {#each [...pedals.entries()].reverse() as [index, pedal] (pedal.label)}
            {@const binding = draft.axes[index]}
            {@const axis = axes.find((item) => item.id === binding.source)}
            {@const travel = axis ? (binding.invert ? 1 - fraction(axis) : fraction(axis)) : null}
            {@const sent = view?.trace[index]}
            <section class="card pedal">
              <div class="reading">
                <h2>{pedal.label}</h2>
                <dl>
                  <div><dt><i class="raw"></i>Pedal</dt><dd>{travel === null ? "—" : `${(travel * 100).toFixed(1)}%`}</dd></div>
                  <div><dt><i></i>Sent</dt><dd>{sent ? `${(sent.output * 100).toFixed(1)}%` : "—"}</dd></div>
                </dl>
              </div>
              <div class="graphs">
                <figure>
                  <svg viewBox="0 0 300 100" preserveAspectRatio="none" role="img" aria-label={`${pedal.label} over the last five seconds`}>
                    <path class="guide" d="M0,50H300" />
                    <path class="raw" d={tracePath(index, "travel")} />
                    <path class="out" d={tracePath(index, "output")} />
                  </svg>
                  <figcaption>Last 5 seconds, using saved settings</figcaption>
                </figure>
                <figure class="response">
                  <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label={`${pedal.label} response curve`}>
                    <path class="guide" d="M0,100L100,0" />
                    <path class="out" d={curvePath(binding)} />
                    {#if travel !== null}<circle cx={travel * 100} cy={100 - shape(binding, travel) * 100} r="3.5" />{/if}
                  </svg>
                  <figcaption>Deadzone and curve</figcaption>
                </figure>
              </div>
              <div class="controls">
                <label>Input axis
                  <select bind:value={binding.source} onchange={() => { manualChanged = true; capture = null; }}>
                    <option value="">Unassigned</option>
                    {#if binding.source && !axis}<option value={binding.source}>Saved axis unavailable</option>{/if}
                    {#each ordered("devices", axes, (item) => `${item.device} · ${item.name}`) as item (item.id)}<option value={item.id}>{item.device} · {item.name}</option>{/each}
                  </select>
                </label>
                <button type="button" disabled={!axes.length || capture === index} onclick={() => startCapture(index)}>Assign by pressing</button>
                <label><input type="checkbox" bind:checked={binding.invert} onchange={() => manualChanged = true} /> Invert</label>
              </div>
              <div class="tuning">
                <label><span>Deadzone<output>{binding.deadzone_percent ? `${binding.deadzone_percent}%` : "Off"}</output></span>
                  <input type="range" min="0" max="100" bind:value={binding.deadzone_percent} style="--fill:{binding.deadzone_percent}%" onchange={() => manualChanged = true} /></label>
                <label><span>Curve<output>{binding.curve ? (binding.curve > 0 ? `+${binding.curve}` : binding.curve) : "Linear"}</output></span>
                  <input type="range" min="-100" max="100" step="5" bind:value={binding.curve} style="--fill:{(binding.curve + 100) / 2}%" onchange={() => manualChanged = true} /></label>
                <label><span>Smoothing<output>{binding.smoothing_ms ? `${binding.smoothing_ms} ms` : "Off"}</output></span>
                  <input type="range" min="0" max="500" step="5" bind:value={binding.smoothing_ms} style="--fill:{binding.smoothing_ms / 5}%" onchange={() => manualChanged = true} /></label>
                <label><span>Rate limit<output>{binding.rate_limit ? `${binding.rate_limit}% per s` : "Off"}</output></span>
                  <input type="range" min="0" max="2000" step="50" bind:value={binding.rate_limit} style="--fill:{binding.rate_limit / 20}%" onchange={() => manualChanged = true} /></label>
              </div>
              {#if binding.deadzone_percent === 100}<p>A 100% deadzone holds this pedal at 0%.</p>{/if}
              {#if capture === index}
                <p role="status">Press only the {pedal.label.toLowerCase()} pedal. <button type="button" onclick={() => capture = null}>Cancel</button></p>
              {/if}
            </section>
          {/each}
          <section class="card output">
            <label><input type="checkbox" bind:checked={draft.enabled} /> Enable {linux ? "KimDog Virtual Controller" : "vJoy Device 1"} output</label>
            <p>{view?.status ?? "Virtual output status unavailable"}</p>
            {#if view?.axis_sample_gap_ms}
              <p>Last physical input sampling gap over 100 ms: {view.axis_sample_gap_ms} ms</p>
            {/if}
            {#if view?.timing.direct_input_ms}
              <p>Last slow DirectInput read · {view.timing.direct_input_device} · {view.timing.direct_input_ms} ms</p>
            {/if}
            {#if view?.timing.vjoy_ms}
              <p>Last slow vJoy update · {view.timing.vjoy_ms} ms</p>
            {/if}
            <div class="controls">
              <button type="button" disabled={!axes.length} onclick={() => {
                manualChanged = true;
                capture = null;
                message = suggest() ? "Detected pedal axes. Check the bars and save the assignments." : "No additional axes could be identified. Choose an axis or assign it by pressing a pedal.";
              }}>Detect axes</button>
              <button class="primary">Save pedal settings</button>
              {#if unsaved}<span class="pill warn">Unsaved changes</span>{/if}
            </div>
          </section>
        </fieldset>
        {#if message}<p role="status">{privacy.text(message)}</p>{/if}
      </form>
    {:else if !readError}
      <Spinner label="Looking for pedal input…" />
    {/if}
  {/if}
</div>

<style>
  p, dt, figcaption { color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); margin-bottom: 12px; }
  fieldset { display: grid; gap: 14px; border: 0; min-inline-size: 0; }
  .pedal { display: grid; gap: 14px; }
  .reading, .controls { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .reading { justify-content: space-between; }
  dl { display: flex; gap: 24px; }
  dl div { display: flex; align-items: baseline; gap: 8px; }
  dt { display: flex; align-items: center; gap: 6px; }
  dd { font-size: 20px; font-weight: 650; font-variant-numeric: tabular-nums; min-width: 3.6em; }
  i { width: 10px; height: 3px; border-radius: 2px; background: var(--kmd-accent); }
  i.raw { background: var(--kmd-muted); }
  .graphs { display: grid; grid-template-columns: minmax(0, 1fr) 130px; gap: 14px; }
  svg { display: block; width: 100%; height: 110px; background: var(--kmd-canvas); border: 1px solid var(--kmd-stroke); border-radius: var(--radius-sm); }
  .response svg { overflow: visible; }
  figcaption { font-size: 11.5px; margin-top: 4px; }
  path { fill: none; stroke-width: 2; vector-effect: non-scaling-stroke; }
  path.guide { stroke: var(--kmd-stroke-hover); stroke-width: 1; stroke-dasharray: 4 4; }
  path.raw { stroke: var(--kmd-muted); }
  path.out { stroke: var(--kmd-accent); }
  circle { fill: #fff; }
  .tuning { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 12px 20px; }
  .tuning label { display: grid; gap: 4px; }
  .tuning span { display: flex; justify-content: space-between; }
  output { color: var(--kmd-accent); font-variant-numeric: tabular-nums; }
  label { display: inline-flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  .output { display: grid; gap: 8px; justify-items: start; }
  @media (max-width: 620px) { .graphs { grid-template-columns: 1fr; } }
</style>

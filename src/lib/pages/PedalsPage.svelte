<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Axis = { id: string; device_id: string; device: string; name: string; standard_axis: string | null; raw: number; min: number; max: number };
  type Binding = { source: string; invert: boolean; deadzone_percent: number };
  type Settings = { enabled: boolean; axes: Binding[] };
  type View = { settings: Settings; axes: Axis[]; status: string; axis_sample_gap_ms: number | null;
    timing: { direct_input_ms: number | null; direct_input_device: string | null; vjoy_ms: number | null };
  };

  let { platform }: { platform: string | undefined } = $props();
  const linux = $derived(platform === "Linux");
  const supported = $derived(linux || platform === "Windows");
  const pedals = [
    { label: "Throttle", output: "X", names: /\b(throttle|accelerator|gas pedal)\b/i },
    { label: "Brake", output: "Y", names: /\bbrake\b/i },
    { label: "Clutch", output: "Z", names: /\bclutch\b/i },
  ];

  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let axes = $derived(view?.axes.filter((axis) => axis.max > axis.min) ?? []);
  let saving = $state(false);
  let message = $state("");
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
    const timer = window.setInterval(refresh, 16);
    return () => window.clearInterval(timer);
  });
</script>

<div class="page">
  <header>
    <h1>Pedals</h1>
    {#if supported}<p>Live pedal travel and optional {linux ? "virtual controller" : "vJoy"} output.</p>{/if}
  </header>

  {#if !supported}
    <p>Live pedal input and vJoy output are currently available on Windows and Linux.</p>
  {:else}
    {#if readError || error}<p class="error" role="alert">{privacy.text(readError || error)}</p>{/if}
    {#if draft}
      <form onsubmit={save}>
        <fieldset disabled={saving}>
          <section class="panel">
            {#each pedals as pedal, index (pedal.label)}
              {@const binding = draft.axes[index]}
              {@const axis = axes.find((item) => item.id === binding.source)}
              {@const raw = axis ? (binding.invert ? 1 - fraction(axis) : fraction(axis)) : null}
              {@const threshold = binding.deadzone_percent / 100}
              {@const position = raw === null ? null : raw <= threshold ? 0 : 100 * (raw - threshold) / (1 - threshold)}
              <div class="pedal">
                <div class="reading">
                  <h2>{pedal.label}</h2>
                  <div class="readout">
                    {#if raw !== null && threshold > 0}<small>Before deadzone {(raw * 100).toFixed(1)}%</small>{/if}
                    <output>{position === null ? "â€”" : `${position.toFixed(1)}%`}</output>
                  </div>
                </div>
                <div class="track" role="meter" aria-label={pedal.label} aria-valuemin={0} aria-valuemax={100}
                  aria-valuenow={position ?? undefined} aria-valuetext={position === null ? "No live reading" : undefined}>
                  <div class="fill" style:transform={`scaleX(${(position ?? 0) / 100})`}></div>
                </div>
                <div class="controls">
                  <label>Input axis
                    <select bind:value={binding.source} onchange={() => { manualChanged = true; capture = null; }}>
                      <option value="">Unassigned</option>
                      {#if binding.source && !axis}<option value={binding.source}>Saved axis unavailable</option>{/if}
                      {#each axes as item (item.id)}<option value={item.id}>{item.device} Â· {item.name}</option>{/each}
                    </select>
                  </label>
                  <label><input type="checkbox" bind:checked={binding.invert} onchange={() => manualChanged = true} /> Invert</label>
                  <label>
                    Deadzone <input type="range" min="0" max="100" step="1" bind:value={binding.deadzone_percent}
                      aria-label={`${pedal.label} deadzone`} onchange={() => manualChanged = true} />
                    <span>{binding.deadzone_percent === 0 ? "Off" : `${binding.deadzone_percent}%`}</span>
                  </label>
                  <button type="button" disabled={!axes.length || capture === index} onclick={() => startCapture(index)}>Assign by pressing</button>
                </div>
                {#if binding.deadzone_percent === 100}<p>A 100% deadzone holds this pedal at 0%.</p>{/if}
                {#if capture === index}
                  <p role="status">Press only the {pedal.label.toLowerCase()} pedal. <button type="button" onclick={() => capture = null}>Cancel</button></p>
                {/if}
              </div>
            {/each}
          </section>
          {#if !axes.length}<p>No physical axes with a reported range are available. Connect a pedal set to see live readings.</p>{/if}
          <section class="panel output">
            <label><input type="checkbox" bind:checked={draft.enabled} /> Enable {linux ? "KimDog Virtual Controller" : "vJoy Device 1"}</label>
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
            </div>
          </section>
        </fieldset>
        {#if message}<p role="status">{privacy.text(message)}</p>{/if}
      </form>
    {:else if !readError}
      <p>Looking for pedal inputâ€¦</p>
    {/if}
  {/if}
</div>

<style>
  .page { padding: clamp(20px, 3vw, 44px); max-width: 1040px; margin-inline: auto; }
  header { margin-bottom: 20px; }
  h1 { font-size: 28px; }
  h2 { font-size: 17px; }
  p { color: var(--kmd-muted); margin-top: 6px; }
  .error { color: var(--kmd-warning); }
  fieldset { display: grid; gap: 14px; border: 0; padding: 0; min-inline-size: 0; }
  .panel { border: 1px solid var(--kmd-stroke); border-radius: var(--radius); background: var(--kmd-surface); padding: 18px; }
  .pedal { display: grid; gap: 12px; padding: 12px 0 18px; }
  .pedal + .pedal { border-top: 1px solid var(--kmd-stroke); }
  .pedal:last-child { padding-bottom: 0; }
  .reading, .controls { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .reading { justify-content: space-between; }
  .readout { display: flex; align-items: baseline; gap: 12px; }
  .readout small { color: var(--kmd-muted); }
  input[type="range"] { width: 110px; accent-color: var(--kmd-accent); }
  select { color: inherit; }
  output { font-size: 20px; font-variant-numeric: tabular-nums; }
  .track { height: 12px; border-radius: 6px; overflow: hidden; background: var(--kmd-canvas); }
  .fill { height: 100%; transform-origin: left; background: var(--kmd-accent); }
  label { display: inline-flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  button, select { padding: 7px 10px; background: var(--kmd-raised); border: 1px solid var(--kmd-stroke); border-radius: 7px; max-width: 100%; }
  button:disabled { opacity: .55; }
  .primary { background: var(--kmd-accent); color: var(--kmd-canvas); }
  .output .controls { margin-top: 12px; }
</style>

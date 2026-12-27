<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { every } from "../ui.svelte";
  import { convertTelemetryReading, loadTelemetryUnits, usesMiles } from "../telemetry-units";

  // Everything KimDog reads from one game, with the values as they arrive.
  // The list is written by the Rust tests from the readers themselves.
  type Entry = { core: string[]; extra: string[]; native: [string, string][]; text: string[]; note: string };
  type Live = {
    active_game: string | null; connected: boolean;
    rpm: number | null; max_rpm: number | null; speed_kmh: number | null; gear: number | null;
    turns: [boolean, boolean] | null; selectors: [boolean | null, boolean | null];
    truck_lights: number | null; truck_wipers: boolean | null;
    inputs: Record<"throttle" | "brake" | "clutch" | "steering", number | null>;
    extra: Record<string, number>; metadata: Record<string, string>;
    native_channels: { label: string; unit: string; value: number }[];
  };
  type Value = number | string | null | undefined;
  type Channel = { label: string; unit: string; read: (live: Live, native: Map<string, number>) => Value };

  let { game, running }: { game: string; running: boolean } = $props();
  let entry = $state<Entry | null>();
  let live = $state<Live | null>(null);
  let search = $state("");
  let open = $state<Record<string, boolean>>({ "Car and driving": true });
  const units = loadTelemetryUnits();

  const flag = (value: boolean | null | undefined) => value == null ? null : value ? "On" : "Off";
  const percent = (value: number | null) => value == null ? null : value * 100;
  const CORE: Record<string, Channel[]> = {
    speed: [{ label: "Vehicle speed", unit: "km/h", read: (live) => live.speed_kmh }],
    rpm: [{ label: "Engine speed", unit: "RPM", read: (live) => live.rpm }],
    max_rpm: [{ label: "Max RPM", unit: "RPM", read: (live) => live.max_rpm }],
    gear: [{ label: "Gear", unit: "", read: (live) => live.gear === -1 ? "R" : live.gear === 0 ? "N" : live.gear }],
    throttle: [{ label: "Throttle", unit: "%", read: (live) => percent(live.inputs.throttle) }],
    brake: [{ label: "Brake", unit: "%", read: (live) => percent(live.inputs.brake) }],
    clutch: [{ label: "Clutch", unit: "%", read: (live) => percent(live.inputs.clutch) }],
    steering: [{ label: "Steering", unit: "%", read: (live) => percent(live.inputs.steering) }],
    indicators: [
      { label: "Left indicator", unit: "", read: (live) => flag(live.turns?.[0]) },
      { label: "Right indicator", unit: "", read: (live) => flag(live.turns?.[1]) },
    ],
    lights: [{ label: "Light position", unit: "", read: (live) => live.truck_lights }],
    wipers: [{ label: "Wipers", unit: "", read: (live) => flag(live.truck_wipers) }],
    range: [{ label: "Range selector", unit: "", read: (live) => flag(live.selectors[0]) }],
    splitter: [{ label: "Splitter selector", unit: "", read: (live) => flag(live.selectors[1]) }],
  };

  // The first group whose words appear in a name takes it.
  const GROUPS: [string, RegExp][] = [
    ["Timing, session and race", /time|lap|sector|position in|race|session|stage|flag|penalt|pit|gap|split|event|participant|lead|distance|route/i],
    ["Weather and track", /weather|rain|snow|wind|cloud|ambient|air temp|track|grip|environment|map|surface|terrain|kerb|rumble|puddle/i],
    ["Damage and wear", /damage|wear|dirt|broken|detached|dent/i],
    ["Tyres, wheels and brakes", /tyre|tire|wheel|brake temp|brake pressure|brake pad|brake disc|slip|camber|toe/i],
    ["Suspension and ride height", /suspension|ride height|shock|damper/i],
    ["Engine, fuel and drivetrain", /engine|fuel|oil|water|coolant|turbo|boost|clutch|gear|rpm|torque|power|exhaust|battery|kers|ers |drs|adblue|retarder|differential|energy/i],
    ["Movement and position", /position|velocity|acceleration|rotation|orientation|heading|pitch|roll|yaw|direction|g-force| g$|vector|coordinate|local|world/i],
    ["Lights, assists and warnings", /light|lamp|indicator|beacon|warning|abs|tc |traction|stability|assist|limiter|wiper|horn/i],
    ["Job, trailer and map", /job|trailer|cargo|origin|destination|toll|ferry|train|fine|refuel|truck|implement|tank/i],
  ];
  const ORDER = ["Car and driving", ...GROUPS.map(([title]) => title), "Names and details", "Everything else"];

  const channels = $derived.by(() => {
    if (!entry) return [];
    const found = new Map<string, Channel & { group: string }>();
    const add = (channel: Channel, group?: string) => {
      const id = `${channel.label}|${group === "Names and details" ? "text" : ""}`.toLowerCase();
      if (found.has(id)) return;
      group ??= GROUPS.find(([, words]) => words.test(channel.label))?.[0] ?? "Everything else";
      found.set(id, { ...channel, group });
    };
    for (const name of entry.core) for (const channel of CORE[name] ?? []) add(channel, "Car and driving");
    // Native channels first: they carry a unit where the same value is also listed without one.
    for (const [label, unit] of entry.native) add({ label, unit, read: (_, native) => native.get(label) });
    for (const key of entry.extra) {
      const match = /^(.*) \(([^()]*)\)$/.exec(key);
      add({ label: match?.[1] ?? key, unit: match?.[2] ?? "", read: (live) => live.extra[key] });
    }
    for (const key of entry.text) add({ label: key, unit: "", read: (live) => live.metadata[key] }, "Names and details");
    return [...found.values()];
  });

  // While driving, anything the game sends beyond the fixed list joins it.
  const extras = $derived.by(() => {
    if (!live) return [];
    const known = new Set(channels.map((channel) => channel.label));
    return live.native_channels.filter((channel) => !known.has(channel.label)).map((channel) => ({
      label: channel.label, unit: channel.unit, group: "Everything else",
      read: (_: Live, native: Map<string, number>) => native.get(channel.label),
    }));
  });
  const all = $derived([...channels, ...extras]);
  const native = $derived(new Map((live?.native_channels ?? []).map((channel) => [channel.label, channel.value])));
  const groups = $derived.by(() => {
    const wanted = search.trim().toLowerCase();
    return ORDER.map((title) => ({
      title,
      rows: all.filter((channel) => channel.group === title && `${channel.label} ${channel.unit}`.toLowerCase().includes(wanted)),
    })).filter((group) => group.rows.length);
  });

  function shown(channel: Channel): { value: string; unit: string } {
    const raw = live ? channel.read(live, native) : null;
    if (typeof raw === "string") return { value: raw, unit: "" };
    const reading = convertTelemetryReading(channel.label, raw ?? null, channel.unit || undefined, usesMiles(units, game));
    if (reading.value == null || !Number.isFinite(reading.value)) return { value: "—", unit: reading.unit ?? "" };
    return { value: reading.value.toLocaleString(undefined, { maximumFractionDigits: 2 }), unit: reading.unit ?? "" };
  }

  onMount(() => {
    void import("../telemetry-catalogue.json").then((file) => {
      entry = (file.default as unknown as Record<string, Entry>)[game] ?? null;
    });
    let reading = false;
    return every(250, async () => {
      if (!running) { live = null; return; }
      if (reading || document.hidden) return;
      reading = true;
      try {
        const next = await invoke<Live & { connected: boolean }>("get_live_game_telemetry", { includeNative: true, includeDetails: true });
        live = next.connected && next.active_game === game ? next : null;
      } catch {
        live = null;
      } finally {
        reading = false;
      }
    });
  });
</script>

{#if entry}
  <div class="top">
    <h3>Telemetry data <span>{all.length} values</span></h3>
    <span class="state" class:on={live}>{live ? "Live" : "Values appear while you drive"}</span>
    <input type="search" placeholder="Find a value" aria-label="Find a value" bind:value={search} />
  </div>
  {#if entry.note}<p>{entry.note}</p>{/if}
  {#each groups as group (group.title)}
    {@const expanded = !!search.trim() || !!open[group.title]}
    <section>
      <button type="button" aria-expanded={expanded} onclick={() => open[group.title] = !open[group.title]}>
        <span>{expanded ? "▾" : "▸"} {group.title}</span><span>{group.rows.length}</span>
      </button>
      {#if expanded}
        <dl>
          {#each group.rows as channel (channel.label)}
            {@const reading = shown(channel)}
            <div><dt title={channel.label}>{channel.label}</dt><dd>{reading.value}{#if reading.unit}<small>{reading.unit}</small>{/if}</dd></div>
          {/each}
        </dl>
      {/if}
    </section>
  {:else}
    {#if search.trim()}<p>No values match.</p>{/if}
  {/each}
{/if}

<style>
  p { margin: 0; color: var(--kmd-muted); }
  .top { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; }
  h3 { margin: 0; font-size: 14px; }
  h3 span { margin-left: 8px; color: var(--kmd-muted); font-weight: 400; }
  .state { color: var(--kmd-muted); font-size: 12px; }
  .state.on { color: var(--kmd-live); font-weight: 700; }
  input { width: 200px; margin-left: auto; }
  section { flex: none; border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); }
  section button { display: flex; justify-content: space-between; width: 100%; padding: 10px 14px; border: 0; background: none; box-shadow: none; color: var(--kmd-text); font-weight: 700; }
  section button span + span { color: var(--kmd-muted); font-weight: 400; }
  dl { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr)); column-gap: 22px; margin: 0; padding: 0 14px 10px; }
  dl div { display: flex; justify-content: space-between; gap: 12px; padding: 5px 0; border-top: 1px solid var(--kmd-stroke); font-size: 12.5px; content-visibility: auto; contain-intrinsic-size: auto 30px; }
  dt { overflow: hidden; color: var(--kmd-muted); text-overflow: ellipsis; white-space: nowrap; }
  dd { flex: none; margin: 0; max-width: 55%; overflow: hidden; font-variant-numeric: tabular-nums; text-overflow: ellipsis; white-space: nowrap; }
  small { margin-left: 4px; color: var(--kmd-muted); }
</style>

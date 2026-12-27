<script lang="ts">
  import { selected } from "../selected-device.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "../components/Icon.svelte";
  import DeviceArt from "../components/DeviceArt.svelte";
  import LiveWheel from "../components/LiveWheel.svelte";
  import Star from "../components/Star.svelte";
  import { privacy } from "../privacy.svelte";
  import { ordered } from "../favourites.svelte";
  import { every } from "../ui.svelte";
  import { concern, keyOf, known, remember, watchTrouble } from "../device-status.svelte";

  type Device = { id: string; name: string; kind: string; connected: boolean; manufacturer: string };
  type Live = { active_game: string | null; connected: boolean };
  type Pedals = { settings: { axes: { source: string }[] }; trace: ({ output: number } | null)[] };
  type RawAxis = { name: string; percent: number };
  type Wheelbase = { profile_id: string; profile_name: string; values: Record<string, number>; can_update: boolean };


  let { onNavigate }: { onNavigate: (page: string) => void } = $props();

  const pedalNames = ["Throttle", "Brake", "Clutch"];
  const ranges = [360, 540, 720, 900, 1080, 1440, 1800];
  const percent = (value: number, min: number, max: number) => `${(value - min) / (max - min) * 100}%`;

  let devices = $state<Device[] | null>(null);
  let centring = $state(false);
  let centred = $state("");
  let wheelbase = $state<Wheelbase | null>(null);
  let values = $state<Record<string, number>>({});
  let saving = $state(false);
  let live = $state<Live | null>(null);
  let pedals = $state<Pedals | null>(null);
  let rawPedals = $state<RawAxis[]>([]);
  let pedalController: string | null = null;
  let scanning = $state(false);
  let error = $state("");

  // Gear seen before but unplugged now keeps its place, so the page doesn't jump about.
  const away = $derived<Device[]>(devices === null ? [] : Object.values(known)
    .filter((item) => !devices!.some((device) => keyOf(device) === item.key))
    .sort((a, b) => b.lastSeen - a.lastSeen)
    .map((item) => ({ id: item.key, name: item.name, kind: item.kind, connected: false, manufacturer: item.manufacturer })));
  const rig = $derived([...(devices ?? []), ...away]);
  const base = $derived(rig.find((device) => device.kind === "wheelbase"));
  const rim = $derived(rig.find((device) => device.kind === "wheel"));
  const pedalDevice = $derived(rig.find((device) => device.kind === "pedals"));
  const wheelAway = $derived(!base?.connected || (!!rim && !rim.connected));
  const locked = $derived(!base?.connected || !wheelbase?.can_update || saving);
  // The live wheel keeps the last real id while the base is away.
  let baseId = $state("");
  const assigned = $derived(pedals?.settings.axes.some((axis) => axis.source) ?? false);
  // Assigned pedals show what the game receives; otherwise show the raw axes.
  const meters = $derived(!assigned && rawPedals.length
    ? rawPedals.map((axis) => ({ name: axis.name.replace(/ axis$/i, ""), value: axis.percent as number | null }))
    : pedalNames.map((name, index) => {
        const sample = pedals?.trace[index];
        return { name, value: sample ? sample.output * 100 : null };
      }));

  async function loadWheelbase() {
    // While the base is away the last settings stay on screen.
    if (!base?.connected) return;
    baseId = base.id;
    try {
      const loaded = await invoke<Wheelbase>("get_wheelbase_settings", { deviceId: base.id });
      // Leave the sliders alone while they match, so a refresh never fights a drag.
      if (JSON.stringify(loaded) !== JSON.stringify(wheelbase)) {
        wheelbase = loaded;
        values = { ...loaded.values };
      }
    } catch (reason) { error = String(reason); }
  }

  // Writes the sliders into the preset in use.
  async function save() {
    if (!wheelbase || !base || saving) return;
    saving = true;
    error = "";
    try {
      await invoke("save_wheelbase_settings", {
        profileId: wheelbase.profile_id, deviceId: base.id, values: $state.snapshot(values),
      });
      await loadWheelbase();
    } catch (reason) { error = String(reason); }
    finally { saving = false; }
  }

  // One control for both ranges, as in Pit House.
  function setRange(range: number) {
    values.maximumSteeringAngle = range;
    values.maximumGameSteeringAngle = range;
    void save();
  }

  async function refresh() {
    try {
      const previous = base?.id;
      devices = (await invoke<Device[]>("list_devices")).filter((device) => device.connected);
      remember(devices);
      live = await invoke<Live>("get_live_game_telemetry");
      // A running game can switch the preset, and with it the steering range.
      if (previous !== base?.id || live.active_game) await loadWheelbase();
    } catch (reason) { error = String(reason); }
  }

  async function refreshPedals() {
    try {
      pedals = await invoke<Pedals>("get_pedals");
      if (assigned || !pedalDevice?.connected) { rawPedals = []; pedalController = null; return; }
      pedalController ??= (await invoke<{ controller: string | null } | null>("get_device_details", { id: pedalDevice.id }))?.controller ?? null;
      if (!pedalController) return;
      const inputs = await invoke<{ axes: RawAxis[] } | null>("get_device_inputs", { controller: pedalController });
      rawPedals = inputs?.axes.slice(0, 3) ?? [];
      if (!inputs) pedalController = null;
    } catch { pedals = null; rawPedals = []; }
  }

  async function scan() {
    scanning = true;
    error = "";
    try {
      devices = (await invoke<Device[]>("scan_devices")).filter((device) => device.connected);
      await loadWheelbase();
    } catch (reason) { error = String(reason); }
    finally { scanning = false; }
  }

  async function center() {
    if (!window.confirm("Turn the wheel so it sits exactly straight and hold it there. The base will remember this as its centre. Set it now?")) return;
    centring = true;
    error = "";
    centred = "";
    try {
      await invoke("center_wheelbase");
      centred = "Centre saved on the base.";
    } catch (reason) { error = String(reason); }
    finally { centring = false; }
  }
  onMount(() => {
    void refresh();
    const stops = [every(2000, refresh), every(60, refreshPedals)];
    stops.push(watchTrouble());
    return () => stops.forEach((stop) => stop());
  });
</script>

<div class="page wide">
  <header class="heading">
    <div><h1>Home</h1></div>
    <div class="tools">
      {#if live?.active_game}
        <button class="game" onclick={() => onNavigate("game-telemetry")}>
          <span class="pill" class:live={live.connected} class:warn={!live.connected}>{live.connected ? "Live" : "No feed"}</span>
          {live.active_game}
        </button>
      {/if}
      <button onclick={scan} disabled={scanning} aria-busy={scanning}><Icon name="refresh" size={16} />{scanning ? "Scanning…" : "Scan devices"}</button>
    </div>
  </header>

  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}

  {#if base}
    <div class="cockpit">
      <section class="card wheel">
        <div class="card-head"><h2>{rim?.name ?? "Steering wheel"}{#if rim && !rim.connected}<span class="pill off"><i class="state-dot disconnected"></i>Disconnected</span>{/if}</h2><button onclick={() => onNavigate("steering-wheel")}>More</button></div>
        <LiveWheel {baseId} rimName={rim?.name} range={wheelbase?.values.maximumSteeringAngle ?? null} away={wheelAway} />
        <div class="centre" class:gone={wheelAway}>
          <button onclick={center} disabled={centring || wheelAway} aria-busy={centring}>Center wheel</button>
          {#if centred}<span role="status">{centred}</span>{/if}
        </div>
        {#if wheelbase}
          <div class="range" class:gone={wheelAway} inert={wheelAway}>
            <label class="slider">
              <span>Maximum steering angle<output>{values.maximumSteeringAngle}°</output></span>
              <input type="range" min="90" max="2700" step="10" bind:value={values.maximumSteeringAngle}
                style="--fill:{percent(values.maximumSteeringAngle, 90, 2700)}" disabled={locked}
                onchange={() => setRange(values.maximumSteeringAngle)} />
            </label>
            <div class="chips">
              {#each ranges as range (range)}
                <button class:on={values.maximumSteeringAngle === range} disabled={locked} onclick={() => setRange(range)}>{range}</button>
              {/each}
            </div>
          </div>
        {/if}
      </section>

      <div class="stack">
        <section class="card">
          <div class="card-head"><h2>{base.name}{#if !base.connected}<span class="pill off"><i class="state-dot disconnected"></i>Disconnected</span>{/if}</h2><button onclick={() => onNavigate("wheelbase")}>More</button></div>
          <div class="split">
            <div class="picture"><DeviceArt kind="wheelbase" name={base.name} away={!base.connected} /></div>
            <div class="controls" class:gone={!base.connected} inert={!base.connected}>
              {#if wheelbase}
                <label class="slider">
                  <span>Game force feedback<output>{values.gameForceFeedbackStrength}%</output></span>
                  <input type="range" min="0" max="100" bind:value={values.gameForceFeedbackStrength}
                    style="--fill:{percent(values.gameForceFeedbackStrength, 0, 100)}" disabled={locked}
                    onchange={() => save()} />
                </label>
              {/if}
              {#if wheelbase && !wheelbase.can_update}
                <p class="note">The sliders are locked. Open More to make your own settings.</p>
              {/if}
            </div>
          </div>
        </section>

        <section class="card">
          <div class="card-head"><h2>{pedalDevice?.name ?? "Pedals"}{#if pedalDevice && !pedalDevice.connected}<span class="pill off"><i class="state-dot disconnected"></i>Disconnected</span>{/if}</h2><button onclick={() => onNavigate("pedals")}>More</button></div>
          <div class="split">
            <div class="picture"><DeviceArt kind="pedals" name={pedalDevice?.name ?? ""} away={!!pedalDevice && !pedalDevice.connected} /></div>
            <div class="controls" class:gone={!!pedalDevice && !pedalDevice.connected}>
              <!-- Listed as the pedals sit: clutch on the left, throttle on the right. -->
              {#each [...meters].reverse() as meter (meter.name)}
                <div class="pedal">
                  <span>{meter.name}<output>{meter.value === null ? "—" : `${Math.round(meter.value)}%`}</output></span>
                  <div class="bar"><i style:width={`${meter.value ?? 0}%`}></i></div>
                </div>
              {/each}
            </div>
          </div>
        </section>
      </div>
    </div>
  {/if}

  <div class="section-head"><h2>Your rig</h2><button class="link" onclick={() => onNavigate("devices")}>Manage devices</button></div>
  {#if rig.length}
    <ul class="rig">
      {#each ordered("devices", rig, (device) => device.name) as device (keyOf(device))}
        {@const why = device.connected ? concern(device) : ""}
        {@const state = !device.connected ? "disconnected" : why ? "attention" : "connected"}
        <li class:off={!device.connected}>
          <button class="open" aria-label={`Details for ${device.name}`} onclick={() => { if (device.connected) selected.id = device.id; onNavigate("devices"); }}></button>
          <div class="art"><DeviceArt kind={device.kind} name={device.name} away={!device.connected} /></div>
          <span class="corner"><Star list="devices" name={device.name} /></span>
          <span class="pill {state}"><i class="state-dot {state}"></i>{why || (device.connected ? "Connected" : "Disconnected")}</span>
          <strong>{device.name}</strong>
          <small>{device.kind.replace("_", " ")}</small>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="card empty">
      <h2>{devices === null ? "Looking for your hardware…" : "No devices connected"}</h2>
      <p>Plug in your gear and it appears here.</p>
    </div>
  {/if}
</div>

<style>
  .wide { max-width: 1600px; }
  .pill { display: inline-flex; align-items: center; gap: 7px; }
  .pill .state-dot { width: 7px; height: 7px; }
  .pill.off, .pill.disconnected { color: var(--kmd-danger); border-color: var(--kmd-danger); }
  .pill.connected { border-color: transparent; background: var(--kmd-live-subtle); color: var(--kmd-live); }
  .pill.attention { border-color: transparent; background: var(--kmd-warning-subtle); color: var(--kmd-warning); }
  .card-head h2 .pill { margin-left: 10px; vertical-align: middle; }
  .rig li.off strong, .rig li.off small, .gone { opacity: 0.35; filter: grayscale(1); }
  .heading, .tools { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .tools button { display: inline-flex; align-items: center; gap: 9px; }
  p, small { color: var(--kmd-muted); }
  .error { color: var(--kmd-warning); margin-bottom: 12px; }

  .section-head { display: flex; justify-content: space-between; align-items: center; gap: 10px; margin: 28px 2px 14px; }
  .section-head h2 { font-size: 21px; letter-spacing: -0.02em; }
  .link { background: none; border: 0; padding: 0; box-shadow: none; color: var(--kmd-accent); font-size: 12.5px; }
  .link:hover:not(:disabled) { background: none; text-decoration: underline; }

  .rig { list-style: none; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 14px; }
  @media (max-width: 1200px) { .rig { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  @media (max-width: 960px) { .rig { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .open { position: absolute; z-index: 1; inset: 0; width: 100%; padding: 0; border: 0; background: none; box-shadow: none; border-radius: var(--radius); }
  .open:hover:not(:disabled) { background: none; }
  /* A pressed button must not move, or its full-card area shrinks mid-click. */
  .open:active:not(:disabled) { transform: none; filter: none; }
  .rig li { position: relative; cursor: pointer; display: grid; justify-items: start; gap: 6px; padding: 16px 18px 18px; border-radius: var(--radius); border: 1px solid var(--kmd-stroke); background: var(--panel); box-shadow: var(--shadow); transition: transform 0.18s ease, border-color 0.18s ease; }
  .rig li:hover { transform: translateY(-3px); border-color: var(--kmd-stroke-hover); }
  .rig li:not(.off):hover, .rig li:not(.off):focus-within { border-color: var(--kmd-accent); box-shadow: 0 18px 34px -20px color-mix(in srgb, var(--kmd-glow) 90%, transparent); }
  .corner { position: absolute; z-index: 2; top: 8px; right: 8px; border-radius: 99px; background: color-mix(in srgb, var(--kmd-canvas) 75%, transparent); }
  .art { width: 100%; aspect-ratio: 4 / 3; min-height: 0; margin-bottom: 6px; }
  .rig strong { font-size: 15px; }
  .rig small { text-transform: capitalize; font-size: 12px; }
  .empty { display: grid; justify-items: center; gap: 6px; text-align: center; padding-block: 30px; }

  .cockpit { display: grid; grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr); gap: 16px; margin-top: 14px; }
  @media (max-width: 1100px) { .cockpit { grid-template-columns: minmax(0, 1fr); } }
  .cockpit .card { margin: 0; padding: 20px 24px; }
  .wheel { display: flex; flex-direction: column; justify-content: space-between; gap: 18px; }
  .stack { display: grid; grid-template-rows: 1fr 1fr; gap: 16px; }
  .stack .card { display: flex; flex-direction: column; gap: 12px; }
  .card-head { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  .card-head h2 { font-size: 17px; }
  .card-head button { padding: 4px 18px; font-size: 12.5px; }
  .split { flex: 1; display: grid; grid-template-columns: minmax(0, 2fr) minmax(0, 3fr); align-items: center; gap: 24px; }
  .picture { aspect-ratio: 4 / 3; min-height: 0; }
  .controls { display: grid; gap: 14px; }
  .range { display: grid; gap: 10px; }
  .centre { display: flex; justify-content: center; align-items: center; gap: 12px; }
  .centre span, .note { font-size: 12.5px; color: var(--kmd-muted); margin: 0; }
  .slider { display: grid; gap: 8px; }
  .slider span, .pedal span { display: flex; justify-content: space-between; gap: 10px; font-size: 13.5px; }
  output { font-family: var(--font-numeric); }
  .chips { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 6px; }
  .chips button { min-width: 54px; padding: 4px 0; font-size: 12.5px; font-family: var(--font-numeric); }
  .chips button.on { border-color: var(--kmd-accent); color: var(--kmd-accent); }
  .pedal { display: grid; gap: 7px; }
  .bar { height: 8px; border-radius: 99px; overflow: hidden; background: color-mix(in srgb, var(--kmd-sink) 45%, transparent); box-shadow: inset 0 0 0 1px var(--kmd-stroke); }
  .bar i { display: block; height: 100%; background: linear-gradient(90deg, var(--kmd-accent-3), var(--kmd-accent-1)); }
</style>

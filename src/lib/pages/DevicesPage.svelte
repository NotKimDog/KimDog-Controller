<script lang="ts">
  import Star from "../components/Star.svelte";
  import { ordered } from "../favourites.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { every } from "../ui.svelte";
  import { privacy } from "../privacy.svelte";
  import DeviceArt from "../components/DeviceArt.svelte";
  import { CREDIT } from "../pictures.svelte";
  import DeviceDetails from "../components/DeviceDetails.svelte";
  import { bandOf, baseTemperatures, type BaseHealth } from "../temperatures";
  import { selected } from "../selected-device.svelte";
  import { concern, forget, keyOf, known, remember, watchTrouble, type Known } from "../device-status.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Device = {
    id: string;
    name: string;
    kind: string;
    connected: boolean;
    manufacturer: string;
    model: string;
    firmware?: string | null;
    port?: string | null;
  };

  // Full names for the short ones devices report.
  const MAKERS: Record<string, string> = { MOZA: "Moza Racing", USB: "Unknown" };

  let { safeMode = false, onNavigate }: { safeMode?: boolean; onNavigate: (page: string) => void } = $props();

  let devices = $state<Device[]>([]);
  let health = $state<BaseHealth | null>(null);
  let loading = $state(true);
  let scanning = $state(false);
  let message = $state("");
  let error = $state("");

  type Layout = "grid" | "list";
  const LAYOUT = "deviceLayout";
  let layout = $state<Layout>(localStorage.getItem(LAYOUT) === "list" ? "list" : "grid");

  function show(next: Layout) {
    layout = next;
    localStorage.setItem(LAYOUT, next);
  }

  // Every kind of rig gear gets a card, plugged in or not.
  const SLOTS: [string, string][] = [
    ["wheelbase", "Wheel Base"], ["wheel", "Wheel"], ["pedals", "Pedals"], ["handbrake", "Handbrake"],
    ["shifter", "Shifter"], ["stalks", "Multi-function Stalk"],
  ];
  // `gone` is gear seen before that is not plugged in now.
  type Card = { key: string; kind: string; label: string; device: Device | null; gone: Known | null };
  const present = (device: Device): Card =>
    ({ key: device.id, kind: device.kind, label: device.name, device, gone: null });
  const away = $derived(Object.values(known).filter((item) => !devices.some((device) => keyOf(device) === item.key)));
  const remembered = (item: Known): Card => ({ key: item.key, kind: item.kind, label: item.name, device: null, gone: item });
  const cards = $derived<Card[]>(ordered("devices", [
    ...SLOTS.flatMap(([kind, label]) => {
      const found = [
        ...devices.filter((device) => device.kind === kind).map(present),
        ...away.filter((item) => item.kind === kind).map(remembered),
      ];
      return found.length ? found : [{ key: kind, kind, label, device: null, gone: null }];
    }),
    ...devices.filter((device) => !SLOTS.some(([kind]) => kind === device.kind)).map(present),
    ...away.filter((item) => !SLOTS.some(([kind]) => kind === item.kind)).map(remembered),
  ], (card) => card.label));

  function seen(at: number) {
    const when = new Date(at);
    const time = when.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    return when.toDateString() === new Date().toDateString() ? `today at ${time}` : `${when.toLocaleDateString()} at ${time}`;
  }

  const opened = $derived(devices.find((device) => device.id === selected.id));
  const makerOf = (device: Device) => MAKERS[device.manufacturer] ?? device.manufacturer;

  let reading = false;

  async function load() {
    if (scanning || reading) return;
    reading = true;
    try {
      const discovered = await invoke<Device[]>("list_devices");
      if (!scanning) devices = discovered.filter((device) => device.connected);
      remember(discovered);
      health = await invoke<BaseHealth | null>("get_base_health");
    } catch (reason) {
      if (!scanning) error = String(reason);
    } finally {
      reading = false;
      loading = false;
    }
  }

  onMount(() => {
    if (safeMode) { loading = false; return; }
    void load();
    const timer = every(1000, load);
    const stop = watchTrouble();
    return () => { timer(); stop(); };
  });

  async function scan() {
    scanning = true;
    message = "";
    error = "";
    try {
      devices = (await invoke<Device[]>("scan_devices")).filter((device) => device.connected);
      message =
        devices.length === 0
          ? "Scan complete. No devices were connected at the time of the scan."
          : `Scan complete. Found ${devices.length} connected device${devices.length === 1 ? "" : "s"}.`;
    } catch (e) {
      error = String(e);
      devices = [];
    } finally {
      loading = false;
      scanning = false;
    }
  }
</script>

<div class="page wide">
  {#if opened}
    {#key opened.id}
      <DeviceDetails device={opened} maker={makerOf(opened)} onBack={() => selected.id = null} {onNavigate} />
    {/key}
  {:else}
  <header class="page-header">
    <div>
      <h1>Device Manager</h1>
      <p class="sub">Your rig, updated as you plug things in</p>
    </div>
    <div class="tools">
      <div class="layouts" role="group" aria-label="Layout">
        <button class:chosen={layout === "grid"} aria-pressed={layout === "grid"} onclick={() => show("grid")}>Grid</button>
        <button class:chosen={layout === "list"} aria-pressed={layout === "list"} onclick={() => show("list")}>List</button>
      </div>
      <button class="primary" onclick={scan} disabled={scanning || safeMode} aria-busy={scanning}>
        {scanning ? "Scanning…" : "Scan devices"}
      </button>
    </div>
  </header>

  {#if safeMode}
    <p class="muted">Device scanning is disabled in Safe Mode.</p>
  {:else if loading}
    <Spinner label="Loading devices…" />
  {:else}
    <div class="list" class:grid={layout === "grid"}>
      {#each cards as { key, kind, label, device, gone } (key)}
        {@const why = device ? concern(device) : ""}
        {@const state = device ? (why ? "attention" : "connected") : gone ? "disconnected" : ""}
        <article class="device-card {state}" class:absent={!device}>
          <header>
            {#if device}<span class="card-star"><Star list="devices" name={label} /></span>{/if}
            <h2>
              {#if device}<button class="open" onclick={() => selected.id = device.id}>{label}</button>{:else}{label}{/if}
            </h2>
            <p class="status {state}"><i class="state-dot {state}"></i>{why || (device ? "Connected" : gone ? "Disconnected" : "Not set up")}</p>
          </header>
          <div class="art"><DeviceArt {kind} name={device?.name ?? gone?.name ?? ""} away={!!gone} /></div>
          <footer>
            {#if device}
              <p>Manufacturer: {makerOf(device)}</p>
              {#if device.firmware}<p>Firmware: {device.firmware}</p>{/if}
              {#if device.kind === "wheelbase" && health}
                <p class="temps">
                  {#each baseTemperatures(health) as reading (reading.label)}
                    <span title={`${reading.label}: ${bandOf(reading.celsius).name}. ${reading.info}`}>{reading.short}
                      <b style:color={bandOf(reading.celsius).colour}>{reading.celsius} °C</b></span>
                  {/each}
                </p>
              {/if}
            {:else if gone}
              <p>Last seen {seen(gone.lastSeen)}</p>
              <button class="forget" onclick={() => forget(gone.key)}>Forget this device</button>
            {:else}
              <Spinner size={14} label="Waiting for it to be plugged in" />
            {/if}
          </footer>
        </article>
      {/each}
    </div>
  {/if}

  <p class="credit">{CREDIT}</p>

  {#if message}
    <p class="msg">{privacy.text(message)}</p>
  {/if}
  {#if error}
    <p class="err">{privacy.text(error)}</p>
  {/if}
  {/if}
</div>

<style>
  .wide { max-width: 1600px; }
  .page-header { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .muted, .sub { color: var(--kmd-muted); }
  .tools, .layouts { display: flex; align-items: center; gap: 10px; }
  .layouts { gap: 4px; }
  .layouts .chosen { background: var(--ember); color: var(--kmd-accent-ink); border-color: transparent; }
  .list { display: grid; gap: 14px; }
  .card-star { position: absolute; z-index: 2; top: 10px; right: 10px; }
  .open { padding: 0; border: 0; background: none; box-shadow: none; font: inherit; color: inherit; text-align: inherit; }
  .open:hover:not(:disabled) { background: none; }
  /* A pressed button must not move, or its full-card area shrinks mid-click. */
  .open:active:not(:disabled) { transform: none; filter: none; }
  /* The whole card opens the device. */
  .open::after { content: ""; position: absolute; z-index: 1; inset: 0; border-radius: 8px; }
  .device-card:not(.absent):hover { border-color: var(--kmd-accent); cursor: pointer; transform: translateY(-3px); box-shadow: 0 18px 34px -20px color-mix(in srgb, var(--kmd-glow) 90%, transparent); }
  .device-card { animation: card-in 0.35s cubic-bezier(0.2, 0.7, 0.2, 1) backwards; }
  @keyframes card-in { from { opacity: 0; transform: scale(0.96); } }
  .device-card { position: relative; display: flex; align-items: center; gap: 28px; padding: 16px 24px; border: 1px solid var(--kmd-stroke); border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 1.8%, transparent); transition: border-color 0.18s ease, transform 0.18s ease, box-shadow 0.18s ease; }
  .device-card:hover { border-color: var(--kmd-stroke-hover); }
  .device-card header { width: 250px; flex-shrink: 0; }
  h2 { font-size: 17px; font-weight: 600; }
  .status { display: flex; align-items: center; gap: 8px; margin-top: 10px; font-size: 13px; color: var(--kmd-muted); }
  .status.connected { color: var(--kmd-live); }
  .status.attention { color: var(--kmd-warning); }
  .status.disconnected { color: var(--kmd-danger); }
  .device-card.attention { border-color: color-mix(in srgb, var(--kmd-warning) 45%, transparent); }
  .device-card.disconnected { border-color: color-mix(in srgb, var(--kmd-danger) 45%, transparent); }
  .forget { padding: 4px 10px; font-size: 12px; }
  .device-card.disconnected h2, .device-card.disconnected footer p { opacity: 0.4; }
  .absent h2 { color: var(--kmd-muted); }
  .art { position: relative; width: 240px; height: 150px; flex-shrink: 0; }
  .absent .art { opacity: 0.3; filter: grayscale(1); }
  footer { flex: 1; min-width: 0; display: grid; justify-items: end; gap: 6px; font-size: 13px; color: var(--kmd-muted); }
  .temps { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 4px 10px; }
  /* Above the card's click area, so the explanation shows on hover. */
  .temps span { position: relative; z-index: 2; cursor: help; }
  .grid { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .grid .device-card { flex-direction: column; align-items: stretch; gap: 14px; padding: 20px; min-height: 400px; }
  .grid .device-card header { width: auto; }
  .grid .art { width: 100%; height: auto; aspect-ratio: 4 / 3; min-height: 0; margin-block: auto; }
  .grid footer { flex: none; justify-items: center; text-align: center; min-height: 40px; align-content: start; }
  @media (max-width: 1200px) { .grid { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  @media (max-width: 960px) { .grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .credit { margin-top: 18px; font-size: 11.5px; color: var(--kmd-muted); }
  .msg { margin-top: 16px; font-size: 13px; color: var(--kmd-accent); }
  .err { margin-top: 12px; font-size: 13px; color: var(--kmd-warning); }
</style>

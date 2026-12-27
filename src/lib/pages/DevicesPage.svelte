<script lang="ts">
  import Star from "../components/Star.svelte";
  import { ordered } from "../favourites.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { every } from "../ui.svelte";
  import { privacy } from "../privacy.svelte";
  import DeviceArt from "../components/DeviceArt.svelte";
  import { CREDIT } from "../pictures.svelte";
  import DeviceDetails from "../components/DeviceDetails.svelte";
  import Battery from "../components/Battery.svelte";
  import ExtraDetails from "../components/ExtraDetails.svelte";
  import RoomLights, { type RoomLight } from "../components/RoomLights.svelte";
  import { findAddress, findHandsets, findPeripherals, rig, type Peripheral, type Portable } from "../rig-cache.svelte";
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

  let devices = $state<Device[]>(rig.devices ?? []);
  let loading = $state(rig.devices === null);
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
    ["shifter", "Shifter"], ["stalks", "Multi-Function Stalk"],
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
  // Room lights share one card: they are Bluetooth, so Windows lists none of them.
  const LIGHTS = "room-lights";
  const lights = $derived(rig.lights);
  const lit = $derived(lights.filter((light) => light.connected).length);
  const lightsOpen = $derived(selected.id === LIGHTS);
  const handsets = $derived(rig.handsets);
  const isTablet = (name: string) => /pad|tab|\bTB-?[A-Z]?\d|\bSM-[TXP]\d/i.test(name);
  const typeOf = (handset: Portable) => handset.wifi ? handset.wifi.kind : isTablet(handset.name) || isTablet(handset.model) ? "Tablet" : "Phone";
  const handsetMaker = (handset: Portable) => handset.apple ? "Apple" : handset.manufacturer;
  const SLAB = { Tablet: "M5 3h14v18H5zM11 18h2", Phone: "M8 3h8v18H8zM11 18h2" };

  const peripherals = $derived(rig.peripherals);
  const DESK: Record<string, string> = {
    Keyboard: "M3 7h18v10H3zM6 10h1M9.5 10h1M13 10h1M16.5 10h1M8 14h8",
    Mouse: "M12 3a5 5 0 0 1 5 5v8a5 5 0 0 1-10 0V8a5 5 0 0 1 5-5zM12 7v4",
  };
  const deskIcon = (kind: string) => DESK[kind] ?? DESK.Keyboard;
  const receiverName = (product: number) =>
    product === 0xc548 ? "Logi Bolt" : [0xc52b, 0xc532, 0xc534].includes(product) ? "Unifying"
      : [0xc539, 0xc53a, 0xc53f, 0xc541, 0xc547, 0xc54d].includes(product) ? "Lightspeed" : "Logitech";
  // Rough on purpose: the levels these report are coarse.
  function howLong(days: number) {
    if (days >= 60) return `about ${Math.round(days / 30.4)} months`;
    if (days >= 14) return `about ${Math.round(days / 7)} weeks`;
    return days === 1 ? "about a day" : `about ${days} days`;
  }
  const timeLeft = (item: Peripheral) =>
    item.days_left !== null ? howLong(item.days_left)
      : item.hours_left !== null ? `about ${item.hours_left} hours of use` : null;
  const chargeState = (item: Peripheral) => item.battery === 100 ? "Charged" : "Charging";
  const hex = (value: number) => value.toString(16).toUpperCase().padStart(4, "0");
  const openedHandset = $derived(handsets.find((handset) => handset.id === selected.id));
  const openedPeripheral = $derived(peripherals.find((item) => item.id === selected.id));
  const extraOpen = $derived(!!openedHandset || !!openedPeripheral);
  const makerOf = (device: Device) => MAKERS[device.manufacturer] ?? device.manufacturer;

  // The grid holds two rows; anything more goes on further pages.
  let width = $state(window.innerWidth);
  const perPage = $derived((width > 1200 ? 4 : width > 960 ? 3 : 2) * 2);
  type Tile =
    | { key: string; card: Card; handset?: undefined; peripheral?: undefined }
    | { key: string; card?: undefined; handset: Portable; peripheral?: undefined }
    | { key: string; card?: undefined; handset?: undefined; peripheral: Peripheral }
    | { key: string; card?: undefined; handset?: undefined; peripheral?: undefined };
  const tiles = $derived<Tile[]>([
    ...cards.map((card) => ({ key: card.key, card })),
    ...peripherals.map((peripheral) => ({ key: peripheral.id, peripheral })),
    ...handsets.map((handset) => ({ key: handset.id, handset })),
    ...(lights.length ? [{ key: LIGHTS }] : []),
  ]);
  const pages = $derived(layout === "grid" ? Math.max(1, Math.ceil(tiles.length / perPage)) : 1);
  let wanted = $state(0);
  // Unplugging gear can take the last page away.
  const page = $derived(Math.min(wanted, pages - 1));
  const onPage = $derived(layout === "grid" ? tiles.slice(page * perPage, (page + 1) * perPage) : tiles);
  const turn = (to: number) => wanted = Math.max(0, Math.min(pages - 1, to));

  function arrows(event: KeyboardEvent) {
    const typing = event.target instanceof Element && event.target.closest("input, textarea, select, dialog");
    if (opened || lightsOpen || extraOpen || pages < 2 || typing) return;
    if (event.key === "ArrowLeft") turn(page - 1);
    else if (event.key === "ArrowRight") turn(page + 1);
  }

  let reading = false;

  async function load() {
    if (scanning || reading) return;
    reading = true;
    try {
      const discovered = await invoke<Device[]>("list_devices");
      if (!scanning) rig.devices = devices = discovered.filter((device) => device.connected);
      remember(discovered);
      rig.lights = await invoke<RoomLight[]>("get_room_lights");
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
    void findHandsets();
    void findAddress();
    const handsetTimer = every(3000, findHandsets);
    void findPeripherals();
    const peripheralTimer = every(10000, findPeripherals);
    const stop = watchTrouble();
    return () => { timer(); handsetTimer(); peripheralTimer(); stop(); };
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

<svelte:window bind:innerWidth={width} onkeydown={arrows} />

<div class="page wide" class:manager={!opened && !lightsOpen && !extraOpen} class:opened={opened || lightsOpen || extraOpen}>
  {#if lightsOpen}
    <RoomLights onBack={() => selected.id = null} {onNavigate} />
  {:else if opened}
    {#key opened.id}
      <DeviceDetails device={opened} maker={makerOf(opened)} onBack={() => selected.id = null} {onNavigate} />
    {/key}
  {:else if openedHandset}
    {@const handset = openedHandset}
    <ExtraDetails title={typeOf(handset)} name={handset.name} connected maker={handsetMaker(handset)}
      icon={SLAB[typeOf(handset)]} onBack={() => selected.id = null} groups={[
        ["Device", [["Name", handset.name], ["Model", handset.model], ["Type", typeOf(handset)], ["Manufacturer", handsetMaker(handset)],
          ["System", handset.wifi?.system], ["Browser", handset.wifi?.browser]]],
        ["Connection", handset.wifi ? [
          ["Connected", "Over Wi-Fi, with the dashboard open"],
          ["IP Address", privacy.enabled ? "Hidden" : handset.wifi.address],
        ] : [
          ["Connected", "Directly by USB"],
          ["File Transfer", handset.files ? "On" : "Off"],
          ["USB Debugging", handset.debugging ? "On" : "Off"],
          ["USB Vendor ID", handset.vendor],
          ["USB Product ID", handset.product],
          ["Serial Number", handset.serial && (privacy.enabled ? "Hidden" : handset.serial)],
        ]],
      ]} />
  {:else if openedPeripheral}
    {@const item = openedPeripheral}
    <ExtraDetails title={item.kind} name={item.name} connected={item.connected} maker="Logitech"
      icon={deskIcon(item.kind)} art={`Logitech ${item.name}`} battery={item.battery === null ? null : { level: item.battery, charging: item.charging }} onBack={() => selected.id = null} groups={[
        ["Device", [["Name", item.name], ["Type", item.kind], ["Manufacturer", "Logitech"]]],
        ["Connection", [
          ["Connected", item.wired ? "By its USB cable" : item.connected ? `Through the ${receiverName(item.receiver)} receiver` : "Asleep or switched off"],
          [item.wired ? "USB Vendor ID" : "Receiver Vendor ID", "046D"],
          [item.wired ? "USB Product ID" : "Receiver Product ID", hex(item.receiver)],
        ]],
        ["Power", [
          [item.connected ? "Battery" : "Battery When Last Awake", item.battery === null ? null : `${item.battery}%`],
          ["Charging", item.connected && item.battery !== null ? (item.charging ? "Yes" : "No") : null],
          ["Time Left", item.charging ? chargeState(item) : timeLeft(item)],
          ["Worked Out From", item.charging || !timeLeft(item) ? null : item.measured ? "How fast yours has been going down" : "Logitech’s rating, until yours has dropped"],
        ]],
      ]} />
  {:else}
  <header class="page-header">
    <div>
      <h1>Device Manager</h1>
      <p class="sub">Your rig, updated as you plug things in</p>
      {#if rig.address && !safeMode}
        <p class="sub wifi">Phone or tablet on Wi-Fi? Open <b>{privacy.enabled ? "this PC’s address, port 8765," : rig.address}</b> on it to see it here.</p>
      {/if}
    </div>
    <div class="tools">
      <div class="layouts" role="group" aria-label="Layout">
        <button class:chosen={layout === "grid"} aria-pressed={layout === "grid"} onclick={() => show("grid")}>Grid</button>
        <button class:chosen={layout === "list"} aria-pressed={layout === "list"} onclick={() => show("list")}>List</button>
      </div>
      <button class="primary" onclick={scan} disabled={scanning || safeMode} aria-busy={scanning}>
        {scanning ? "Scanning…" : "Scan Devices"}
      </button>
    </div>
  </header>

  {#if safeMode}
    <p class="muted">Device scanning is disabled in Safe Mode.</p>
  {:else if loading}
    <Spinner label="Loading devices…" />
  {:else}
    <div class="list" class:grid={layout === "grid"}>
      {#each onPage as tile (tile.key)}
        {#if tile.card}
        {@const { kind, label, device, gone } = tile.card}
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
            {:else if gone}
              <p>Last seen {seen(gone.lastSeen)}</p>
              <button class="forget" onclick={() => forget(gone.key)}>Forget This Device</button>
            {:else}
              <Spinner size={14} label="Waiting for it to be plugged in" />
            {/if}
          </footer>
        </article>
        {:else if tile.handset}
        {@const handset = tile.handset}
        <article class="device-card connected">
          <header>
            <h2><button class="open" onclick={() => selected.id = handset.id}>{handset.name}</button></h2>
            <p class="status connected"><i class="state-dot connected"></i>{handset.wifi ? "On Wi-Fi" : "Plugged In"}</p>
          </header>
          <div class="art bulbs" aria-hidden="true">
            <svg viewBox="0 0 24 24"><path d={SLAB[typeOf(handset)]} /></svg>
          </div>
          <footer>
            <p>{handsetMaker(handset) ? `${handsetMaker(handset)} ` : ""}{typeOf(handset)}</p>
            <p>{handset.wifi ? "Connected by Wi-Fi" : handset.debugging && !handset.files ? "USB Debugging" : "Connected by USB"}</p>
          </footer>
        </article>
        {:else if tile.peripheral}
        {@const item = tile.peripheral}
        {@const state = !item.connected ? "" : item.battery !== null && item.battery <= 20 && !item.charging ? "attention" : "connected"}
        <article class="device-card {state}">
          <header>
            <h2><button class="open" onclick={() => selected.id = item.id}>{item.name}</button></h2>
            <p class="status {state}"><i class="state-dot {state}"></i>{!item.connected ? "Asleep" : state === "attention" ? "Battery Low" : "Connected"}</p>
          </header>
          <div class="art bulbs" aria-hidden="true">
            {#snippet drawing()}<svg viewBox="0 0 24 24"><path d={deskIcon(item.kind)} /></svg>{/snippet}
            <DeviceArt kind="other" name={`Logitech ${item.name}`} away={!item.connected} fallback={drawing} />
          </div>
          <footer>
            <p>Logitech {item.kind}</p>
            {#if item.battery !== null}
              <p class="battery">
                <Battery level={item.battery} charging={item.charging} />
                Battery {item.battery}%
              </p>
              {#if item.charging}<p>{chargeState(item)}</p>{:else if timeLeft(item)}<p>{timeLeft(item)} left</p>{/if}
            {:else}
              <p>{item.kind === "Mouse" ? "Move it" : "Press a key"} to read the battery</p>
            {/if}
          </footer>
        </article>
        {:else}
        {@const state = lit === lights.length ? "connected" : "attention"}
        <article class="device-card {state}">
          <header>
            <h2><button class="open" onclick={() => selected.id = LIGHTS}>Room Lights</button></h2>
            <p class="status {state}"><i class="state-dot {state}"></i>{lit} of {lights.length} Connected</p>
          </header>
          <div class="art bulbs" aria-hidden="true">
            <svg viewBox="0 0 24 24"><path d="M9 18h6M10 21h4M12 3a6 6 0 0 0-4 10.500c.7.7 1 1.500 1 2.500h6c0-1 .3-1.800 1-2.500A6 6 0 0 0 12 3z" /></svg>
          </div>
          <footer>
            <p>{lights.length} Bluetooth light{lights.length === 1 ? "" : "s"}</p>
            {#if lights.some((light) => light.server)}<p>Through the bridge server</p>{/if}
          </footer>
        </article>
        {/if}
      {/each}
    </div>
    {#if pages > 1}
      <nav class="pager" aria-label="Device Pages">
        <button aria-label="Previous Page" disabled={page === 0} onclick={() => turn(page - 1)}>‹</button>
        {#each { length: pages } as _, at (at)}
          <button class="dot" class:chosen={at === page} aria-label={`Page ${at + 1}`} aria-current={at === page ? "page" : undefined} onclick={() => turn(at)}></button>
        {/each}
        <button aria-label="Next Page" disabled={page === pages - 1} onclick={() => turn(page + 1)}>›</button>
        <span role="status">Page {page + 1} of {pages}</span>
      </nav>
    {/if}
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
  .page-header { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .muted, .sub { color: var(--kmd-muted); }
  .wifi { margin-top: 2px; font-size: 12.5px; }
  .wifi b { color: var(--kmd-text); user-select: text; }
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
  .bulbs { display: grid; place-items: center; }
  .bulbs :global(img) { position: absolute; inset: 0; }
  .bulbs svg { width: min(120px, 60%); height: 100%; max-height: 120px; fill: color-mix(in srgb, var(--kmd-glow) 18%, transparent); stroke: var(--kmd-accent); stroke-width: 1.2; stroke-linecap: round; filter: drop-shadow(0 0 14px var(--kmd-glow)); }
  footer { flex: 1; min-width: 0; display: grid; justify-items: end; gap: 6px; font-size: 13px; color: var(--kmd-muted); }
  .battery { display: flex; align-items: center; gap: 8px; font-variant-numeric: tabular-nums; }
  .grid { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .grid .device-card { flex-direction: column; align-items: stretch; gap: 10px; padding: 20px; min-height: 0; overflow: hidden; }
  .grid .device-card header { width: auto; }
  .grid .art { width: 100%; height: 0; flex: 1 1 0; min-height: 0; }
  /* Two rows share the window between them; a bigger rig scrolls down to the rest. */
  .page.manager { display: flex; flex-direction: column; height: 100%; }
  .page.opened { display: flex; flex-direction: column; min-height: 100%; padding-bottom: 14px; }
  .manager .grid { flex: 1 1 0; min-height: 0; overflow-y: auto; padding-top: 3px; grid-auto-rows: max(270px, calc((100% - 17px) / 2)); }
  .grid footer { flex: none; justify-items: center; text-align: center; min-height: 40px; align-content: start; }
  @media (max-width: 1200px) { .grid { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  @media (max-width: 960px) { .grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .pager { display: flex; align-items: center; justify-content: center; gap: 8px; margin-top: 10px; }
  .pager button { min-width: 40px; padding: 4px 12px; font-size: 20px; line-height: 1.2; }
  .pager .dot { min-width: 0; width: 10px; height: 10px; padding: 0; border: 0; border-radius: 99px; background: color-mix(in srgb, var(--kmd-ink) 22%, transparent); }
  .pager .dot.chosen { width: 26px; background: var(--ember); }
  .pager span { margin-inline-start: 6px; font-size: 12.5px; color: var(--kmd-muted); }
  .credit { margin-top: 10px; font-size: 11.5px; color: var(--kmd-muted); }
  .msg { margin-top: 16px; font-size: 13px; color: var(--kmd-accent); }
  .err { margin-top: 12px; font-size: 13px; color: var(--kmd-warning); }
</style>

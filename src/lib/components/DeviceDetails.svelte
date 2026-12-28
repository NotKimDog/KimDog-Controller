<script lang="ts">
  import Spinner from "./Spinner.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import DeviceHeader from "./DeviceHeader.svelte";
  import DeviceArt from "./DeviceArt.svelte";
  import DeviceGlyph from "./DeviceGlyph.svelte";
  import { clear, told } from "../device-labels";
  import DeviceSettings from "./DeviceSettings.svelte";
  import WheelControls from "./WheelControls.svelte";
  import { baseTemperatures, type BaseHealth } from "../temperatures";
  import Temperatures from "./Temperatures.svelte";
  import { temperature } from "../units.svelte";
  import { pictures, oemPicture, setPicture, clearPicture, makerMark } from "../pictures.svelte";
  import { privacy } from "../privacy.svelte";
  import { every } from "../ui.svelte";

  type Device = {
    id: string; name: string; kind: string; manufacturer: string; model: string;
    firmware?: string | null; port?: string | null;
  };
  type Details = {
    hardware: string | null; through: string | null; controller: string | null;
    usb: { vendor: number; product: number; serial_number: string | null } | null;
  };
  type Inputs = { buttons: number; held: number[]; axes: { name: string; percent: number; raw: number }[] };

  let { device, maker, onBack, onNavigate }: {
    device: Device; maker: string; onBack: () => void; onNavigate: (page: string) => void;
  } = $props();

  const TYPES: Record<string, [string, string | null]> = {
    wheelbase: ["Wheel Base", "wheelbase"], wheel: ["Steering Wheel", "steering-wheel"],
    pedals: ["Pedals", "pedals"], shifter: ["Shifter", "shifter"],
    handbrake: ["Handbrake", "handbrake"], stalks: ["Multi-Function Stalks", "stalks"],
  };
  const type = $derived<[string, string | null]>(!clear(device) ? ["Accessory", null] : TYPES[told(device.name) ?? device.kind] ?? TYPES[device.kind] ?? ["Other Device", null]);
  const title = $derived(type[0] === "Wheel Base" ? "Base" : type[0] === "Steering Wheel" ? "Wheel" : type[0] === "Multi-Function Stalks" ? "Stalks" : type[0]);
  let details = $state<Details | null>(null);
  let inputs = $state<Inputs | null>(null);
  let copied = $state(false);
  let allButtons = $state(true);
  // Every button shows. A base reports 128, so the list can be cut down to the
  // first 32 and any that have been pressed.
  const shownButtons = $derived(!inputs ? 0 : allButtons ? inputs.buttons : Math.min(inputs.buttons, Math.max(32, ...inputs.held)));
  let health = $state<BaseHealth | null>(null);
  let bluetooth = $state<string | null>(null);
  const adjustable = $derived(device.manufacturer === "MOZA" && (["wheelbase", "wheel", "pedals", "handbrake", "shifter", "meter"].includes(device.kind) || /hub/i.test(device.name)));
  let error = $state("");

  const hex = (value: number) => value.toString(16).toUpperCase().padStart(4, "0");
  type Row = [string, string];
  const temperatures = $derived(baseTemperatures(health));
  const fault = $derived(health?.error ? `Error code ${health.error}` : null);
  const present = (rows: [string, string | null | undefined][]) =>
    rows.filter((row): row is Row => !!row[1]);
  const groups = $derived<[string, Row[]][]>([
    ["Device", present([
      ["Name", device.name], ["Model", device.model], ["Type", type[0]], ["Manufacturer", maker],
    ])],
    ["Connection", present([
      ["Bluetooth Name", bluetooth && (privacy.enabled ? "Hidden" : bluetooth)],
      ["Connected", details?.through ? `Through the ${details.through}` : "Directly by USB"],
      ["Port", details?.through ? null : device.port],
      ["USB Vendor ID", details?.usb ? hex(details.usb.vendor) : null],
      ["USB Product ID", details?.usb ? hex(details.usb.product) : null],
      ["Serial Number", details?.through || !details?.usb?.serial_number ? null
        : privacy.enabled ? "Hidden" : details.usb.serial_number],
    ])],
    ["Firmware and Hardware", present([["Firmware", device.firmware], ["Hardware", details?.hardware]])],
  ]);

  async function choosePicture(input: HTMLInputElement) {
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    error = "";
    try { await setPicture(device.name, file); }
    catch { error = "That file could not be used as a picture."; }
  }

  async function copy() {
    const text = [
      ...groups.flatMap(([, rows]) => rows.map(([label, value]) => `${label}: ${value}`)),
      ...temperatures.map((reading) => `${reading.label}: ${temperature(reading.celsius)}`),
    ].join("\n");
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      window.setTimeout(() => copied = false, 2000);
    } catch { error = "Could not copy to the clipboard."; }
  }

  onMount(() => {
    const read = async () => {
      try {
        details = await invoke<Details | null>("get_device_details", { id: device.id });
        // These readings are the MOZA base's, and no other maker's.
        health = device.kind === "wheelbase" && device.manufacturer === "MOZA" ? await invoke<BaseHealth | null>("get_base_health") : null;
      }
      catch (reason) { error = String(reason); }
    };
    let busy = false;
    const live = async () => {
      if (busy || !details?.controller) return;
      busy = true;
      try { inputs = await invoke<Inputs | null>("get_device_inputs", { controller: details.controller }); }
      catch { inputs = null; }
      finally { busy = false; }
    };
    void read().then(live);
    // Asked once: it never changes. Left out if it cannot be read just now.
    if (device.kind === "wheelbase" && device.manufacturer === "MOZA") {
      invoke<string>("get_base_bluetooth_name", { id: device.id }).then((name) => bluetooth = name, () => {});
    }
    const stops = [every(1500, read), every(60, live)];
    return () => stops.forEach((stop) => stop());
  });
</script>

<div class="details">
<DeviceHeader {title} device={{ ...device, connected: true }}>
  {#snippet info()}<span>{maker}</span>{/snippet}
  {#snippet actions()}
    <button onclick={onBack}>← All Devices</button>
    {#if !oemPicture(device.name)}
      <label class="pick">Change Picture
        <input type="file" accept="image/png,image/jpeg,image/webp" onchange={(event) => choosePicture(event.currentTarget)} />
      </label>
      {#if pictures[device.name]}<button onclick={() => clearPicture(device.name)}>Remove Picture</button>{/if}
    {/if}
    <button onclick={copy}>{copied ? "Copied" : "Copy Details"}</button>
    <!-- Another maker's base is adjusted on this page, not on the MOZA one. -->
    {#if type[1] && (device.kind !== "wheelbase" || device.manufacturer === "MOZA")}<button class="primary" onclick={() => onNavigate(type[1]!)}>Open {type[0]} Settings</button>{/if}
  {/snippet}
</DeviceHeader>

{#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}

{#if !details}<Spinner label="Reading device…" />{/if}

<div class="groups">
  <section class="panel picture">
    <DeviceArt kind={device.kind} name={device.name}>
      {#snippet fallback()}<DeviceGlyph kind={device.kind} size={96} />{/snippet}
    </DeviceArt>
  </section>
  {#each groups.filter(([, rows]) => rows.length) as [title, rows] (title)}
    <section class="panel">
      <h2>{title}</h2>
      <dl>{#each rows as [label, value] (label)}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}</dl>
    </section>
  {/each}
  {#if temperatures.length}<Temperatures readings={temperatures} status={fault} />{/if}
</div>

<!-- A wheel base's settings are on its own page, beside its presets. -->
{#if adjustable && device.kind !== "wheelbase"}<DeviceSettings id={device.id} auto />{/if}

{#if makerMark(device.name)}
  <section class="panel">
    <h2>Recognised</h2>
    <p>KimDog Controller shows this device and its live inputs. Change its own settings in {maker}'s software.</p>
  </section>
{/if}

{#if device.kind === "wheelbase" && (device.manufacturer === "Logitech" || device.manufacturer === "Thrustmaster")}
  <WheelControls id={device.id} maker={device.manufacturer} />
{/if}

<section class="panel inputs">
  <h2>Live Inputs</h2>
  {#if inputs && (inputs.axes.length || inputs.buttons)}
    {#if details?.through}<p>These are all the inputs on the {details.through}, shared by everything plugged into it.</p>{/if}
    <div class="live" class:both={inputs.axes.length && inputs.buttons}>
    {#if inputs.axes.length}
      <ul class="axes">
        {#each inputs.axes as axis, index (index)}
          <li>
            <span>{axis.name}</span>
            <div class="bar"><i style:width={`${axis.percent}%`}></i></div>
            <output>{Math.round(axis.percent)}%</output>
            <small>{axis.raw}</small>
          </li>
        {/each}
      </ul>
    {/if}
    {#if inputs.buttons}
      <div>
      <p>{inputs.buttons} buttons{inputs.held.length ? ` · pressed: ${inputs.held.join(", ")}` : " · Press One to See It Light Up"}</p>
      <ul class="buttons">
        {#each { length: shownButtons } as _, index (index)}
          <li class:down={inputs.held.includes(index + 1)}>{index + 1}</li>
        {/each}
      </ul>
      {#if inputs.buttons > 32}
        <button type="button" onclick={() => (allButtons = !allButtons)}>{allButtons ? "Show Fewer" : `Show all ${inputs.buttons}`}</button>
      {/if}
      </div>
    {/if}
    </div>
  {:else}
    {#if details && !details.controller}<p>Windows reports no buttons or axes for this device.</p>
    {:else}<Spinner label="Reading inputs…" />{/if}
  {/if}
</section>
</div>

<style>
  .details { display: flex; flex: 1; flex-direction: column; gap: 10px; animation: details-in 0.35s cubic-bezier(0.2, 0.7, 0.2, 1) backwards; }
  @keyframes details-in { from { opacity: 0; transform: translateX(28px); } }
  p, small, dt { color: var(--kmd-muted); }
  .pick { cursor: pointer; padding: 8px 14px; border: 1px solid var(--kmd-stroke); border-radius: 8px; font-size: 13px; }
  .pick input { position: absolute; width: 1px; height: 1px; opacity: 0; }
  .groups { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr)); gap: 10px; }
  .picture { position: relative; min-height: 190px; color: var(--kmd-muted); }
  /* Placed against the panel, so a large picture can never stretch the row. */
  .picture > :global(*) { position: absolute; inset: 14px; width: calc(100% - 28px); height: calc(100% - 28px); }
  .panel, .details :global(> section) { min-width: 0; margin: 0; padding: 14px 16px; border: 1px solid transparent; border-radius: 6px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); box-shadow: none; }
  h2 { margin: 0 0 12px; padding-bottom: 10px; border-bottom: 1px solid var(--kmd-stroke); font-size: 15px; }
  .inputs { flex: 1; }
  .live { display: grid; gap: 14px 32px; align-items: start; }
  .live.both { grid-template-columns: minmax(300px, 1fr) minmax(0, 2fr); }
  .live p { margin: 0; }
  @media (max-width: 1100px) { .live.both { grid-template-columns: minmax(0, 1fr); } }
  dl { margin: 0; display: grid; gap: 9px; }
  dl div { display: flex; justify-content: space-between; gap: 14px; font-size: 13px; }
  dd { margin: 0; text-align: end; overflow-wrap: anywhere; user-select: text; }
  ul { list-style: none; padding: 0; margin: 10px 0; }
  .axes { display: grid; gap: 12px; margin: 0; }
  .axes li { display: grid; grid-template-columns: 90px 1fr 46px 50px; align-items: center; gap: 12px; font-size: 13px; }
  .axes output, .axes small { text-align: end; font-variant-numeric: tabular-nums; }
  .bar { height: 8px; border-radius: 4px; overflow: hidden; background: color-mix(in srgb, var(--kmd-sink) 45%, transparent); box-shadow: inset 0 0 0 1px var(--kmd-stroke); }
  .bar i { display: block; height: 100%; background: var(--ember); }
  .buttons { display: grid; grid-template-columns: repeat(auto-fill, minmax(42px, 1fr)); gap: 6px; }
  .buttons li { display: grid; place-items: center; height: 36px; border-radius: 6px; border: 1px solid var(--kmd-stroke); font-size: 12px; font-family: var(--font-numeric); color: var(--kmd-muted); }
  .buttons li.down { background: var(--ember); color: var(--kmd-accent-ink); border-color: transparent; box-shadow: 0 0 10px color-mix(in srgb, var(--kmd-glow) 80%, transparent); }
  .error { color: var(--kmd-warning); margin-bottom: 10px; }
</style>

<script lang="ts">
  import Spinner from "./Spinner.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import DeviceArt from "./DeviceArt.svelte";
  import DeviceSettings from "./DeviceSettings.svelte";
  import WheelControls from "./WheelControls.svelte";
  import { baseTemperatures, type BaseHealth } from "../temperatures";
  import Temperatures from "./Temperatures.svelte";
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
    wheelbase: ["Wheel base", "wheelbase"], wheel: ["Steering wheel", "steering-wheel"],
    pedals: ["Pedals", "pedals"], shifter: ["Shifter", "shifter"],
    handbrake: ["Handbrake", "handbrake"], stalks: ["Multi-function stalks", "stalks"],
  };
  const type = $derived(TYPES[device.kind] ?? ["Other device", null]);
  let details = $state<Details | null>(null);
  let inputs = $state<Inputs | null>(null);
  let copied = $state(false);
  let allButtons = $state(false);
  // A base reports 128 buttons, most of them never wired. Enough are shown to
  // cover any that have been pressed.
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
      ["Bluetooth name", bluetooth && (privacy.enabled ? "Hidden" : bluetooth)],
      ["Connected", details?.through ? `Through the ${details.through}` : "Directly by USB"],
      ["Port", details?.through ? null : device.port],
      ["USB vendor ID", details?.usb ? hex(details.usb.vendor) : null],
      ["USB product ID", details?.usb ? hex(details.usb.product) : null],
      ["Serial number", details?.through || !details?.usb?.serial_number ? null
        : privacy.enabled ? "Hidden" : details.usb.serial_number],
    ])],
    ["Firmware and hardware", present([["Firmware", device.firmware], ["Hardware", details?.hardware]])],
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
      ...temperatures.map((reading) => `${reading.label}: ${reading.celsius} °C`),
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
        health = device.kind === "wheelbase" ? await invoke<BaseHealth | null>("get_base_health") : null;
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
<div class="top">
  <button onclick={onBack}>← All devices</button>
  <div class="actions">
    <button onclick={copy}>{copied ? "Copied" : "Copy details"}</button>
    {#if type[1]}<button class="primary" onclick={() => onNavigate(type[1]!)}>Open {type[0].toLowerCase()} settings</button>{/if}
  </div>
</div>

<section class="hero">
  <div class="art"><DeviceArt kind={device.kind} name={device.name} /></div>
  <div>
    <h1>{device.name}</h1>
    <p class="status"><i class="state-dot connected"></i>Connected</p>
    <p>{type[0]} · {maker}</p>
    {#if !oemPicture(device.name)}
      <div class="actions">
        <label class="pick">Change picture
          <input type="file" accept="image/png,image/jpeg,image/webp" onchange={(event) => choosePicture(event.currentTarget)} />
        </label>
        {#if pictures[device.name]}<button onclick={() => clearPicture(device.name)}>Remove picture</button>{/if}
      </div>
    {/if}
  </div>
</section>

{#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}

{#if !details}<Spinner label="Reading device…" />{/if}

<div class="groups">
  {#each groups.filter(([, rows]) => rows.length) as [title, rows] (title)}
    <section class="panel">
      <h2>{title}</h2>
      <dl>{#each rows as [label, value] (label)}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}</dl>
    </section>
  {/each}
  {#if temperatures.length}<Temperatures readings={temperatures} status={fault} />{/if}
</div>

{#if adjustable}<DeviceSettings id={device.id} auto />{/if}

{#if makerMark(device.name)}
  <section class="panel">
    <h2>Recognised</h2>
    <p>KimDog Controller shows this device and its live inputs. Change its own settings in {maker}'s software.</p>
  </section>
{/if}

{#if device.kind === "wheelbase" && (device.manufacturer === "Logitech" || device.manufacturer === "Thrustmaster")}
  <WheelControls id={device.id} maker={device.manufacturer} />
{/if}

<section class="panel">
  <h2>Live inputs</h2>
  {#if inputs && (inputs.axes.length || inputs.buttons)}
    {#if details?.through}<p>These are all the inputs on the {details.through}, shared by everything plugged into it.</p>{/if}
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
      <p>{inputs.buttons} buttons{inputs.held.length ? ` · pressed: ${inputs.held.join(", ")}` : " · press one to see it light up"}</p>
      <ul class="buttons">
        {#each { length: shownButtons } as _, index (index)}
          <li class:down={inputs.held.includes(index + 1)}>{index + 1}</li>
        {/each}
      </ul>
      {#if inputs.buttons > 32}
        <button type="button" onclick={() => (allButtons = !allButtons)}>{allButtons ? "Show fewer" : `Show all ${inputs.buttons}`}</button>
      {/if}
    {/if}
  {:else}
    {#if details && !details.controller}<p>Windows reports no buttons or axes for this device.</p>
    {:else}<Spinner label="Reading inputs…" />{/if}
  {/if}
</section>
</div>

<style>
  .details { animation: details-in 0.35s cubic-bezier(0.2, 0.7, 0.2, 1) backwards; }
  @keyframes details-in { from { opacity: 0; transform: translateX(28px); } }
  .top, .actions, .hero { display: flex; align-items: center; gap: 10px; }
  .top { justify-content: space-between; margin-bottom: 14px; }
  p, small, dt { color: var(--kmd-muted); }
  .hero { gap: 34px; margin-bottom: 14px; }
  .art { width: 320px; aspect-ratio: 4 / 3; min-height: 0; flex-shrink: 0; }
  h1 { margin-bottom: 8px; }
  .status { display: flex; align-items: center; gap: 8px; color: var(--kmd-live); margin-bottom: 6px; }
  .hero .actions { margin-top: 14px; }
  .pick { cursor: pointer; padding: 8px 14px; border: 1px solid var(--kmd-stroke); border-radius: 8px; font-size: 13px; }
  .pick input { position: absolute; width: 1px; height: 1px; opacity: 0; }
  .groups { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr)); gap: 14px; margin-bottom: 14px; }
  .panel { padding: 18px 20px; border: 1px solid var(--kmd-stroke); border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 1.8%, transparent); }
  h2 { font-size: 15px; margin-bottom: 12px; }
  dl { margin: 0; display: grid; gap: 9px; }
  dl div { display: flex; justify-content: space-between; gap: 14px; font-size: 13px; }
  dd { margin: 0; text-align: end; overflow-wrap: anywhere; user-select: text; }
  ul { list-style: none; padding: 0; margin: 10px 0; }
  .axes { display: grid; gap: 8px; }
  .axes li { display: grid; grid-template-columns: 150px 1fr 46px 60px; align-items: center; gap: 12px; font-size: 13px; }
  .axes output, .axes small { text-align: end; font-variant-numeric: tabular-nums; }
  .bar { height: 8px; border-radius: 4px; overflow: hidden; background: color-mix(in srgb, var(--kmd-sink) 45%, transparent); box-shadow: inset 0 0 0 1px var(--kmd-stroke); }
  .bar i { display: block; height: 100%; background: var(--ember); }
  .buttons { display: grid; grid-template-columns: repeat(auto-fill, minmax(36px, 1fr)); gap: 6px; }
  .buttons li { display: grid; place-items: center; height: 30px; border-radius: 6px; border: 1px solid var(--kmd-stroke); font-size: 11px; color: var(--kmd-muted); }
  .buttons li.down { background: var(--ember); color: var(--kmd-accent-ink); border-color: transparent; box-shadow: 0 0 10px color-mix(in srgb, var(--kmd-glow) 80%, transparent); }
  .error { color: var(--kmd-warning); margin-bottom: 10px; }
</style>

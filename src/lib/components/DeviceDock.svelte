<script lang="ts">
  // The rig along the bottom of every page, with what each part is doing right now.
  // One click opens a device's settings.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import DeviceArt from "./DeviceArt.svelte";
  import DeviceGlyph from "./DeviceGlyph.svelte";
  import { branded, clear, told, TITLES } from "../device-labels";
  import { selected } from "../selected-device.svelte";
  import { concern, keyOf, known, watchTrouble } from "../device-status.svelte";
  import { every, ui } from "../ui.svelte";

  type Device = { id: string; name: string; kind: string; connected: boolean; manufacturer: string };
  type Axis = { name: string; axis: string | null; percent: number };

  let { page, onNavigate }: { page: string; onNavigate: (page: string) => void } = $props();

  const SLOTS = [
    { kind: "wheelbase", label: "Base", page: "wheelbase" },
    { kind: "wheel", label: "Wheel", page: "steering-wheel" },
    { kind: "pedals", label: "Pedals", page: "pedals" },
    { kind: "shifter", label: "Shifter", page: "shifter" },
    { kind: "handbrake", label: "Handbrake", page: "handbrake" },
  ];

  let devices = $state<Device[]>([]);
  // Pedals plugged into another make's base are not a device of their own, so
  // their card says what they come through, as the Pedals page last found.
  let through = $state<string | null>(null);
  const otherBase = $derived(devices.some((device) => device.connected && device.kind === "wheelbase" && device.manufacturer !== "MOZA"));
  // Where the steering is, -1 to 1, and the range that turns it into degrees.
  let position = $state<number | null>(null);
  let range = $state<number | null>(null);
  // The steering is read from one base only, so only its card shows an angle.
  const steeringId = $derived(devices.find((item) => item.connected && item.kind === "wheelbase")?.id);
  const degrees = $derived(position === null || range === null ? null : Math.round(position * range / 2));

  const slots = $derived.by(() => {
    const here = devices.filter((device) => device.connected);
    // Gear seen before but unplugged now keeps its place, greyed out.
    const away = Object.values(known)
      .filter((item) => !here.some((device) => keyOf(device) === item.key))
      .sort((a, b) => b.lastSeen - a.lastSeen)
      .map((item) => ({ id: item.key, name: item.name, kind: item.kind, connected: false, manufacturer: item.manufacturer }));
    const all = [...here, ...away];
    const rig = all.filter(clear).map((device) => branded(device.name) ? device : { ...device, kind: told(device.name)! });
    const of = (kind: string) => {
      const list = rig.filter((device) => device.kind === kind);
      // Rims get swapped, so an old one only shows while no rim is on.
      // With none on, only the last one used keeps its place.
      if (kind !== "wheel") return list;
      const on = list.filter((device) => device.connected);
      return on.length ? on : list.slice(0, 1);
    };
    const main = SLOTS.flatMap((slot) => {
      const list = of(slot.kind);
      if (!list.length) return [{ ...slot, device: undefined }];
      // Another maker's base opens its own details, not the MOZA settings.
      return list.map((device) => ({ ...slot, device, page: slot.kind === "wheelbase" && device.manufacturer !== "MOZA" ? "devices" : slot.page }));
    });
    // Other known gear, such as stalks or a hub, follows, and keeps its card once unplugged.
    const others = rig.filter((device) => !SLOTS.some((slot) => slot.kind === device.kind))
      .map((device) => ({ kind: device.kind, label: TITLES[device.kind] ?? "Device", page: device.kind === "stalks" ? "stalks" : "devices", device }));
    // What cannot be told apart, such as a screen or button knob, comes last as an accessory.
    const extras = all.filter((device) => !clear(device))
      .map((device) => ({ kind: device.kind, label: "Accessory", page: "devices", device }));
    // Numbered, so two of the same model each keep a card of their own.
    const seen = new Map<string, number>();
    // Known makers first. An empty slot holds its place among them.
    const later = (slot: { device?: Device }) => Number(!!slot.device && !branded(slot.device.name));
    return [...[...main, ...others].sort((a, b) => later(a) - later(b)), ...extras].map((slot) => {
      const name = `${slot.kind} ${slot.device?.name ?? ""}`;
      const nth = seen.get(name) ?? 0;
      seen.set(name, nth + 1);
      return { ...slot, key: `${name} ${nth}` };
    });
  });

  function open(slot: (typeof slots)[number]) {
    if (slot.page === "devices" && slot.device) selected.id = slot.device.id;
    onNavigate(slot.page);
  }

  // Which game controller each device reports its movement through.
  const controllers = new Map<string, { id: string | null; asked: number }>();
  async function inputsOf(kind: string) {
    const device = devices.find((item) => item.connected && item.kind === kind);
    if (!device) return null;
    let entry = controllers.get(device.id);
    // The controller list fills in a moment after startup, so keep asking for a while.
    if (!entry || (!entry.id && Date.now() - entry.asked > 2000)) {
      controllers.set(device.id, entry = { id: null, asked: Date.now() });
      entry.id = (await invoke<{ controller: string | null } | null>("get_device_details", { id: device.id }))?.controller ?? null;
    }
    return entry.id ? invoke<{ axes: Axis[] } | null>("get_device_inputs", { controller: entry.id }) : null;
  }

  async function readMovement() {
    const steering = (await inputsOf("wheelbase"))?.axes.find((axis) => axis.axis === "x");
    position = steering ? (steering.percent - 50) / 50 : null;
  }

  onMount(() => {
    const read = async () => {
      try { devices = await invoke<Device[]>("list_devices"); }
      catch { devices = []; }
      through = localStorage.getItem("pedalsThrough");
      const base = devices.find((item) => item.connected && item.kind === "wheelbase");
      if (!base) return;
      try { range = (await invoke<{ values: Record<string, number> }>("get_wheelbase_settings", { deviceId: base.id })).values.maximumSteeringAngle ?? null; }
      catch { range = null; }
    };
    let busy = false;
    const move = async () => {
      if (busy || document.hidden || ui.hidden) return;
      busy = true;
      try { await readMovement(); }
      catch { position = null; }
      finally { busy = false; }
    };
    void read();
    const stops = [every(2000, read), every(50, move), watchTrouble()];
    return () => stops.forEach((stop) => stop());
  });
</script>

<nav class="dock" aria-label="Your Devices">
  <ul>
    {#each slots as slot (slot.key)}
      {@const device = slot.device}
      {@const why = device?.connected ? concern(device) : ""}
      {@const status = device ? why || (device.connected ? "Connected" : "Disconnected") : "Not connected"}
      {@const via = !device && slot.kind === "pedals" && otherBase ? through : null}
      {@const live = !!device?.connected || !!via}
      <li>
        <button class:on={page === slot.page && (slot.page !== "devices" || selected.id === device?.id)} class:live class:warn={!!why} class:gone={!!device && !live}
          title={device ? `${device.name} · ${status}` : via ?? `No ${slot.label.toLowerCase()} connected`}
          onclick={() => open(slot)}>
          <span class="label">{slot.label}</span>
          <span class="icon">
            {#if device}
              <span class="turn" style:transform={slot.kind === "wheel" && live && degrees !== null ? `rotate(${degrees}deg)` : null}>
                <DeviceArt kind={slot.kind} name={device.name} away={!device.connected}>
                  {#snippet fallback()}<DeviceGlyph kind={slot.kind} size={52} />{/snippet}
                </DeviceArt>
              </span>
            {:else}
              <DeviceGlyph kind={slot.kind} size={52} />
            {/if}
          </span>
          {#if slot.kind === "wheelbase" && live && position !== null && device?.id === steeringId}
            <output class="angle">{degrees === null ? `${Math.round(position * 100)}%` : `${degrees}°`}</output>
          {/if}
          <span class="name" class:bad={!!device && (!!why || !device.connected)}>{!device ? via ?? "Not connected" : why || (device.connected ? device.name : "Disconnected")}</span>
          <i></i>
        </button>
      </li>
    {/each}
  </ul>
</nav>

<style>
  .dock { display: flex; flex: none; min-width: 0; height: clamp(140px, 20vh, 220px); padding: 8px 10px 10px; background: var(--kmd-navigation); border-top: 1px solid var(--kmd-stroke); }
  ul { flex: 1; display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); gap: 10px; margin: 0; padding: 0; list-style: none; }
  li { min-width: 0; min-height: 0; }
  li button { position: relative; display: flex; flex-direction: column; align-items: center; gap: 4px; width: 100%; height: 100%; padding: 8px 10px 17px; overflow: hidden; border: 1px solid transparent; border-radius: 6px; background: linear-gradient(180deg, color-mix(in srgb, var(--kmd-ink) 5%, transparent), color-mix(in srgb, var(--kmd-ink) 11%, transparent)); color: var(--kmd-muted); box-shadow: none; transition: border-color 0.15s, background 0.15s, transform 0.15s; }
  li button:hover:not(:disabled) { border-color: var(--kmd-accent); background: linear-gradient(180deg, color-mix(in srgb, var(--kmd-glow) 8%, transparent), color-mix(in srgb, var(--kmd-glow) 24%, transparent)); }
  li button.on { border-color: var(--kmd-accent); background: color-mix(in srgb, var(--kmd-glow) 20%, transparent); }
  .label { flex: none; font-size: 13.5px; font-weight: 700; color: var(--kmd-text); }
  /* The picture is placed against this box, so a large one can never push the card about. */
  .icon { position: relative; display: grid; flex: 1; place-items: center; align-self: stretch; min-height: 0; overflow: hidden; }
  .live .icon { color: var(--kmd-text); }
  .turn { position: absolute; inset: 0; transition: transform 50ms linear; }
  .gone .label { color: var(--kmd-muted); }
  .angle { flex: none; font-family: var(--font-numeric); font-size: 22px; font-weight: 700; line-height: 1.1; font-variant-numeric: tabular-nums; color: var(--kmd-text); }
  .name { flex: none; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11px; }
  .bad { color: var(--kmd-warning); }
  i { position: absolute; left: 50%; bottom: 7px; width: 30px; height: 3px; border-radius: 3px; background: var(--kmd-stroke-hover); transform: translateX(-50%); }
  /* Green connected, amber wants a look, red unplugged; grey has never been seen. */
  .live i { background: var(--kmd-live); box-shadow: 0 0 8px var(--kmd-live); }
  .gone i { background: var(--kmd-danger); box-shadow: 0 0 8px var(--kmd-danger); }
  .warn i { background: var(--kmd-warning); box-shadow: 0 0 8px var(--kmd-warning); }
</style>

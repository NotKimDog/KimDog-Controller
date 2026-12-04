<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import RigIllustration from "../components/RigIllustration.svelte";

  type Device = { id: string; name: string; model: string; kind: string; port: string | null };
  type Presets = { effective_profile: string; profiles: { id: string; name: string }[]; running_games: string[]; follow_game: boolean };

  let { onNavigate }: { onNavigate: (page: string) => void } = $props();
  let devices = $state<Device[]>([]);
  let hardware = $state<{ state: string; message: string } | null>(null);
  let presets = $state<Presets | null>(null);
  let scanning = $state(true);
  let error = $state("");
  let base = $derived(devices.find((device) => device.kind === "wheelbase"));
  let wheel = $derived(devices.find((device) => device.kind === "wheel"));
  let pedals = $derived(devices.find((device) => device.kind === "pedals"));
  let peripherals = $derived(devices.filter((device) => !["wheelbase", "wheel", "pedals", "serial_port"].includes(device.kind)));

  onMount(() => {
    void scan();
    void refreshStatus();
    const interval = window.setInterval(refreshStatus, 2000);
    return () => window.clearInterval(interval);
  });

  async function scan() {
    scanning = true;
    error = "";
    try { devices = await invoke<Device[]>("scan_devices"); }
    catch (reason) { error = String(reason); }
    finally { scanning = false; }
  }

  async function refreshStatus() {
    try {
      const [available, status] = await Promise.all([
        invoke<Presets>("get_presets"), invoke<{ state: string; message: string }>("get_wheelbase_apply_status"),
      ]);
      presets = available;
      hardware = status;
    }
    catch (reason) { error = String(reason); }
  }
</script>

<div class="page">
  <header>
    <div><h1>Your rig</h1><p>Connected hardware and the preset in use.</p></div>
    <div class="actions">
      <button class="btn" onclick={scan} disabled={scanning}>{scanning ? "Scanning…" : "Refresh hardware"}</button>
      <button class="btn" onclick={() => onNavigate("devices")}>Device Manager</button>
    </div>
  </header>

  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  <div class="layout">
    <section class="card hero" aria-label="Wheelbase">
      <div>
        <p class="category">Wheelbase</p>
        <h2>{base?.model ?? (scanning ? "Detecting base…" : "No wheelbase detected")}</h2>
        {#if base}<p class="status"><i></i> Connected{base.port ? " · " + base.port : ""}</p>
        {:else}<p>Connect the base by USB and refresh hardware.</p>{/if}
        <button class="primary" onclick={() => onNavigate("wheelbase")}>Wheelbase settings</button>
      </div>
      <RigIllustration kind="wheelbase" />
    </section>

    <aside class="card session">
      <h2>Current session</h2>
      <dl>
        <div><dt>Preset</dt><dd>{presets?.profiles.find((profile) => profile.id === presets?.effective_profile)?.name ?? "—"}</dd></div>
        <div><dt>Follow game</dt><dd>{presets ? (presets.follow_game ? "On" : "Off") : "—"}</dd></div>
        <div><dt>Game</dt><dd>{presets?.running_games.join(", ") || "No game detected"}</dd></div>
      </dl>
      {#if hardware?.message && hardware.state !== "idle"}<p class="apply" role="status">{hardware.message}</p>{/if}
      <button class="btn" onclick={() => onNavigate("profiles")}>Manage presets</button>
    </aside>

    <div class="device-grid">
      {#each [{ kind: "wheel", label: "Steering wheel", device: wheel, page: "led-studio", action: "Wheel lighting" },
        { kind: "pedals", label: "Pedals", device: pedals, page: "pedals", action: "Pedal settings" }] as item}
        <section class="card device">
          <div><p class="category">{item.label}</p><h2>{item.device?.model ?? (scanning ? "Detecting…" : "No device detected")}</h2>
          {#if item.device}<p class="status"><i></i> Connected{item.device.port ? " · " + item.device.port : ""}</p>{/if}</div>
          <RigIllustration kind={item.kind === "wheel" ? "wheel" : "pedals"} />
          <button class="btn" onclick={() => onNavigate(item.page)}>{item.action}</button>
        </section>
      {/each}
    </div>

    <section class="card connected">
      <h2>Other hardware</h2>
      {#if peripherals.length}
        <ul>{#each peripherals as device (device.id)}<li><span>{device.model}</span><small>{device.port ?? "Connected"}</small></li>{/each}</ul>
      {:else}<p>{scanning ? "Scanning…" : "No other hardware detected."}</p>{/if}
    </section>
  </div>
</div>

<style>
  .page { padding: clamp(20px, 3vw, 44px); max-width: 1600px; margin-inline: auto; }
  header, .actions { display:flex; align-items:center; justify-content:space-between; gap:12px; flex-wrap:wrap; }
  header { margin-bottom:24px; }
  h1 { font-size: 32px; font-weight: 650; letter-spacing:-.025em; }
  h2 { font-size: 18px; font-weight: 620; }
  p, dt, small { color:var(--kmd-muted); }
  p { margin-top:4px; }
  .layout { display:grid; grid-template-columns:minmax(0, 1fr) minmax(210px, .43fr); gap:16px; align-items:stretch; }
  .card { border:1px solid var(--kmd-stroke); border-radius:16px; padding:20px; background:var(--kmd-surface); min-width:0; }
  .hero { display:grid; grid-template-columns:minmax(0, 1fr) minmax(145px, .66fr); align-items:center; min-height:222px; padding:26px; background:linear-gradient(135deg,#24263d,var(--kmd-surface) 75%); }
  .hero h2 { font-size:clamp(23px, 3vw, 38px); line-height:1.15; margin-top:8px; }
  .category { font-size:12px; font-weight:650; color:var(--kmd-accent); }
  .status { display:flex; align-items:center; gap:7px; font-size:13px; margin-top:8px; }
  .status i { width:7px; height:7px; background:var(--kmd-live); border-radius:50%; }
  .btn, .primary { min-height:34px; padding:7px 12px; border-radius:8px; background:var(--kmd-raised); }
  button:hover { outline:1px solid var(--kmd-accent); }
  button:disabled { opacity:.6; }
  .primary { background:var(--kmd-accent); color:var(--kmd-canvas); font-weight:620; margin-top:18px; }
  .device-grid { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:16px; }
  .device .btn { margin-top:5px; }
  .device h2 { margin-top:4px; }
  .apply { margin-bottom:12px; font-size:12px; }
  dl { margin:8px 0 14px; }
  dl div, li { display:flex; gap:10px; justify-content:space-between; border-bottom:1px solid var(--kmd-stroke); padding:9px 0; }
  dd { text-align:right; overflow-wrap:anywhere; }
  ul { list-style:none; margin-top:7px; }
  .error { color:var(--kmd-warning); margin-bottom:10px; }
  @media (max-width: 1050px) { .layout { grid-template-columns:1fr; } .session { grid-row:3; } }
  @media (max-width: 650px) { .device-grid { grid-template-columns:1fr; } .hero { grid-template-columns:1fr; } }
</style>

<script lang="ts">
  import Spinner from "../components/Spinner.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import DeviceStage from "../components/DeviceStage.svelte";
  import { keep, recall } from "../page-cache";
  import DeviceSettings from "../components/DeviceSettings.svelte";
  import RgbPanel from "../components/RgbPanel.svelte";
  import { privacy } from "../privacy.svelte";

  type Setting = { key: string; label: string; tab: string; section: string; min: number; max: number; step: number;
    unit: string; choices: string[]; colour: boolean; value: number; held: boolean };
  type Wheel = { model: string; settings: Setting[] };

  const TABS = [["general", "General"], ["indicator", "Indicator lights"], ["buttons", "Button lights"]];
  let tab = $state("general");
  // Lighting is KimDog's own; the rest is stored on the wheel.
  let view = $state<"lighting" | "wheel">("wheel");
  let wheel = $state<Wheel | null>(recall<Wheel>("wheel") ?? null);
  $effect(() => keep("wheel", wheel));
  let problem = $state("");
  let message = $state("");
  let failed = $state(false);
  let busy = $state(false);
  let rim = $state("");
  const shown = $derived(wheel?.settings.filter((setting) => setting.tab === tab) ?? []);
  const sections = $derived([...new Set(shown.map((setting) => setting.section))]);

  const hex = (value: number) => `#${value.toString(16).padStart(6, "0")}`;
  const fill = (setting: Setting, value: number) => `${(value - setting.min) / (setting.max - setting.min) * 100}%`;
  function reading(setting: Setting) {
    if (setting.key === "idle-timeout" && !setting.value) return "Off";
    return setting.unit === "%" ? `${setting.value}%` : `${setting.value} ${setting.unit}`;
  }

  async function load() {
    if (busy) return;
    busy = true;
    try {
      wheel = await invoke<Wheel>("get_wheel_settings");
      problem = "";
      rim = (await invoke<{ id: string; kind: string }[]>("list_devices")).find((device) => device.kind === "wheel")?.id ?? "";
    }
    catch (reason) { problem = String(reason); }
    finally { busy = false; }
  }

  // Offered with the paddle settings, which only rims with clutch paddles report.
  let calibrating = $state(false);
  async function paddles(start: boolean) {
    if (busy || (start && !window.confirm("Calibrate the clutch paddles? Pull both all the way in, then let go. This replaces their saved calibration."))) return;
    message = "";
    failed = false;
    busy = true;
    try {
      const devices = await invoke<{ id: string; kind: string }[]>("list_devices");
      const id = devices.find((device) => device.kind === "wheel")?.id;
      if (!id) throw "The wheel is not connected.";
      await invoke("calibrate_device", { id, name: "Clutch paddles", start });
      calibrating = start;
      if (!start) message = "Clutch paddle calibration saved.";
    } catch (reason) {
      failed = true;
      message = String(reason);
    } finally { busy = false; }
  }

  onMount(() => {
    void load();
    // Follow the wheel on the base: a swap reads the new one straight away.
    const timer = window.setInterval(async () => {
      if (busy) return;
      try {
        const devices = await invoke<{ kind: string; model: string }[]>("list_devices");
        const attached = devices.find((device) => device.kind === "wheel")?.model;
        if (wheel && attached !== wheel.model) { wheel = null; message = ""; }
        if (!wheel) await load();
      } catch { /* Try again on the next tick. */ }
    }, 1500);
    return () => window.clearInterval(timer);
  });

  async function change(setting: Setting, value: number) {
    const before = setting.value;
    setting.value = value;
    message = "";
    failed = false;
    busy = true;
    try {
      await invoke("set_wheel_setting", { key: setting.key, value });
      message = setting.held ? `${setting.label} noted. The wheel takes it when KimDog lets the lights go.` : `${setting.label} saved on the wheel.`;
    } catch (reason) {
      setting.value = before;
      failed = true;
      message = String(reason);
    } finally { busy = false; }
  }
</script>

<div class="page wide">
  <header class="head">
    <div>
      <h1>Steering Wheel</h1>
      <p class="sub">{view === "lighting" ? "Wheel lights, telemetry effects and button colours" : "Settings stored on the wheel itself"}</p>
    </div>
    <div class="actions">
      <div class="views" role="group" aria-label="Show">
        <button class:chosen={view === "wheel"} aria-pressed={view === "wheel"} onclick={() => view = "wheel"}>Wheel settings</button>
        <button class:chosen={view === "lighting"} aria-pressed={view === "lighting"} onclick={() => view = "lighting"}>Lighting</button>
      </div>
      {#if view === "wheel"}<button onclick={load} disabled={busy}>Read again</button>{/if}
    </div>
  </header>

  {#if view === "lighting"}
    <RgbPanel ambient={false} />
  {:else if wheel}
    <div class="layout">
      <div class="settings">
        <div class="tabs" role="tablist" aria-label="Wheel settings">
          {#each TABS as [id, label] (id)}
            <button role="tab" aria-selected={tab === id} class:active={tab === id} onclick={() => tab = id}>{label}</button>
          {/each}
        </div>

        {#if shown.some((setting) => setting.held)}
          <p class="note">KimDog is running the indicator lights right now, so the mode and standby effect below apply when it is closed or its lighting is off.</p>
        {/if}

        {#each sections as section (section)}
          <section class="card">
            <h3>{section}</h3>
            {#each shown.filter((setting) => setting.section === section) as setting (setting.key)}
              <label>
                <span>{setting.label}</span>
                {#if setting.colour}
                  <input type="color" value={hex(setting.value)} disabled={busy}
                    onchange={(event) => change(setting, parseInt(event.currentTarget.value.slice(1), 16))} />
                {:else if setting.choices.length}
                  <select value={setting.value} disabled={busy} onchange={(event) => change(setting, Number(event.currentTarget.value))}>
                    {#each setting.choices as choice, index}<option value={setting.min + index}>{choice}</option>{/each}
                  </select>
                {:else}
                  <input type="range" min={setting.min} max={setting.max} step={setting.step} value={setting.value} disabled={busy}
                    style="--fill:{fill(setting, setting.value)}"
                    oninput={(event) => event.currentTarget.style.setProperty("--fill", fill(setting, Number(event.currentTarget.value)))}
                    onchange={(event) => change(setting, Number(event.currentTarget.value))} />
                  <b>{reading(setting)}</b>
                {/if}
              </label>
            {/each}
            {#if section === "Paddles"}
              <div class="calibrate">
                {#if calibrating}
                  <span>Pull both clutch paddles all the way in, then let go.</span>
                  <button type="button" class="primary" disabled={busy} onclick={() => paddles(false)}>Done</button>
                {:else}
                  <span>Clutch paddle range</span>
                  <button type="button" disabled={busy} onclick={() => paddles(true)}>Calibrate clutch paddles</button>
                {/if}
              </div>
            {/if}
          </section>
        {/each}
        {#if tab === "general" && rim}
          {#key rim}<DeviceSettings id={rim} auto only={/^(combo|paddleAdaptive|paddleButton)/} />{/key}
        {/if}
        {#if !shown.length}<p class="sub">This wheel did not report any settings for this tab.</p>{/if}

        {#if tab !== "general"}
          <button class="primary" onclick={() => view = "lighting"}>
            {tab === "buttons" ? "Button colours and animations" : "Telemetry effects and animations"}
          </button>
        {/if}
        {#if message}<p class="message" class:failed role="status">{privacy.text(message)}</p>{/if}
        <p class="sub">Only settings your wheel answers for are shown. Each change is read back to confirm it.</p>
      </div>

      <aside class="card hero">
        <div class="title">
          <div><h2>MOZA {wheel.model}</h2><p class="sub">Manufacturer: Moza Racing</p></div>
          <span class="pill live">Connected</span>
        </div>
        <DeviceStage kind="wheel" name={`MOZA ${wheel.model} Wheel`} />
      </aside>
    </div>
  {:else}
    <div class="card empty">
      {#if problem}<p>{privacy.text(problem)}</p>{:else}<Spinner label="Looking for your wheel…" />{/if}
      <p class="sub">The wheel is found through a connected MOZA wheelbase. Close Pit House first.</p>
    </div>
  {/if}
</div>

<style>
  .calibrate { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px; padding-top: 10px; }
  .page { display: grid; gap: 16px; }
  .head { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .sub { color: var(--kmd-muted); font-size: 12.5px; }
  .actions { display: flex; align-items: center; gap: 10px; }
  .views { display: flex; gap: 4px; padding: 4px; border: 1px solid var(--kmd-stroke); border-radius: 12px; }
  .views button { border: 0; background: transparent; box-shadow: none; color: var(--kmd-muted); }
  .views button.chosen { background: linear-gradient(135deg, var(--kmd-accent-1), var(--kmd-accent-3)); color: #fff; }
  .layout { display: grid; grid-template-columns: minmax(340px, 5fr) minmax(320px, 7fr); gap: 16px; align-items: start; }
  .settings { display: grid; gap: 14px; justify-items: start; }
  .settings .card { width: 100%; }
  .tabs { display: flex; gap: 4px; width: 100%; border-bottom: 1px solid var(--kmd-stroke); }
  .tabs button { background: none; border: 0; border-bottom: 2px solid transparent; border-radius: 0; color: var(--kmd-muted); }
  .tabs button.active { color: var(--kmd-text); border-bottom-color: var(--kmd-accent); }
  .note { padding: 10px 14px; border: 1px solid var(--kmd-accent); border-radius: 8px; font-size: 12.5px; }
  h3 { font-size: 11px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--kmd-muted); margin-bottom: 6px; }
  label { display: flex; align-items: center; gap: 12px; min-height: 50px; border-bottom: 1px solid var(--kmd-stroke); }
  label:last-child { border-bottom: 0; }
  label span { flex: 1; }
  input[type="range"] { width: 40%; }
  input[type="color"] { width: 54px; height: 30px; padding: 2px; background: none; border: 1px solid var(--kmd-stroke); border-radius: 6px; cursor: pointer; }
  b { font-family: var(--font-numeric); min-width: 5em; text-align: end; }
  .hero { position: sticky; top: 16px; display: grid; justify-items: center; gap: 12px; padding: 24px; }
  .title { display: flex; justify-content: space-between; align-items: start; width: 100%; }
  .hero h2 { font-size: 26px; }
  .empty { padding: 40px; text-align: center; }
  .message { color: var(--kmd-live); font-size: 12.5px; }
  .message.failed { color: var(--kmd-warning); }
  @media (max-width: 900px) { .layout { grid-template-columns: 1fr; } .hero { position: static; order: -1; } }
</style>

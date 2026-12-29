<script lang="ts">
  import { hasMoza, plugged } from "../maker.svelte";
  import { briefly } from "../briefly.svelte";
  import { typed } from "../typed-value";
  import DeviceHeader from "../components/DeviceHeader.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import DeviceStage from "../components/DeviceStage.svelte";
  import { keep, recall } from "../page-cache";
  import { rig } from "../rig-cache.svelte";
  import DeviceSettings from "../components/DeviceSettings.svelte";
  import RgbPanel from "../components/RgbPanel.svelte";
  import { privacy } from "../privacy.svelte";

  type Setting = { key: string; label: string; tab: string; section: string; min: number; max: number; step: number;
    unit: string; choices: string[]; colour: boolean; value: number; held: boolean };
  type Wheel = { model: string; settings: Setting[] };

  const TABS = [["general", "General"], ["indicator", "Indicator Lights"], ["buttons", "Button Lights"]];
  let tab = $state("general");
  // Lighting is KimDog's own; the rest is stored on the wheel.
  let view = $state<"lighting" | "wheel">("wheel");
  const devices = plugged();
  const otherBase = $derived(hasMoza(devices(), "wheelbase") ? undefined
    : devices()?.find((device) => device.kind === "wheelbase" && device.connected));
  // Filled only while the wheel on the base will not say which it is.
  let choices = $state<string[]>([]);
  let attached = $state(rig.devices?.find((device) => device.kind === "wheel")?.model ?? "");
  let wheel = $state<Wheel | null>(recall<Wheel>("wheel") ?? null);
  $effect(() => keep("wheel", wheel));
  let problem = $state("");
  let message = $state("");
  briefly(() => failed ? "" : message, () => message = "");
  let failed = $state(false);
  let busy = $state(false);
  let rim = $state(rig.devices?.find((device) => device.kind === "wheel")?.id ?? "");
  const shown = $derived(wheel?.settings.filter((setting) => setting.tab === tab) ?? []);
  const sections = $derived([...new Set(shown.map((setting) => setting.section))]);

  const hex = (value: number) => `#${value.toString(16).padStart(6, "0")}`;
  const fill = (setting: Setting, value: number) => `${(value - setting.min) / (setting.max - setting.min) * 100}%`;
  // The number follows a slider while it is dragged. The device is written on release.
  let dragged = $state<{ key: string; value: number } | null>(null);
  const moved = (setting: Setting) => dragged?.key === setting.key ? { ...setting, value: dragged.value } : setting;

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

  async function pick(model: string) {
    failed = false;
    message = "";
    try { await invoke("set_wheel_model", { model }); }
    catch (reason) { failed = true; message = String(reason); }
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
      await invoke("calibrate_device", { id, name: "Clutch Paddles", start });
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
        attached = devices.find((device) => device.kind === "wheel")?.model ?? "";
        choices = await invoke<string[]>("get_wheel_choices");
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
      message = setting.held ? `${setting.label} noted. The wheel takes it when KimDog Controller lets the lights go.` : `${setting.label} saved on the wheel.`;
    } catch (reason) {
      setting.value = before;
      failed = true;
      message = String(reason);
    } finally { busy = false; }
  }
</script>

<div class="page wide device-page">
  <DeviceHeader title="Wheel" kind="wheel">
    {#snippet actions()}
      <div class="views" role="group" aria-label="Show">
        <button class:chosen={view === "wheel"} aria-pressed={view === "wheel"} onclick={() => view = "wheel"}>Wheel Settings</button>
        <button class:chosen={view === "lighting"} aria-pressed={view === "lighting"} onclick={() => view = "lighting"}>Lighting</button>
      </div>
      {#if view === "wheel"}<button onclick={load} disabled={busy}>Read Again</button>{/if}
    {/snippet}
  </DeviceHeader>

  {#if choices.length}
    <label class="which">
      <span>This wheel will not say which it is. Choose it once:</span>
      <select value={choices.includes(attached) ? attached : ""} onchange={(event) => pick(event.currentTarget.value)}>
        <option value="" disabled>Choose a wheel</option>
        {#each choices as choice (choice)}<option value={choice}>{choice}</option>{/each}
      </select>
    </label>
  {/if}

  {#if view === "lighting"}
    <RgbPanel ambient={false} />
  {:else if wheel}
    <div class="layout">
      <div class="settings">
        <div class="tabs" role="tablist" aria-label="Wheel Settings">
          {#each TABS.filter(([id]) => id !== "buttons" || wheel?.settings.some((setting) => setting.tab === id)) as [id, label] (id)}
            <button role="tab" aria-selected={tab === id} class:active={tab === id} onclick={() => tab = id}>{label}</button>
          {/each}
        </div>

        {#if shown.some((setting) => setting.held)}
          <p class="note">KimDog Controller is running the indicator lights right now, so the mode and standby effect below apply when it is closed or its lighting is off.</p>
        {/if}

        <div class="cards">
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
                    oninput={(event) => {
                      dragged = { key: setting.key, value: Number(event.currentTarget.value) };
                      event.currentTarget.style.setProperty("--fill", fill(setting, dragged.value));
                    }}
                    onchange={async (event) => { const value = Number(event.currentTarget.value); dragged = null; await change(setting, value); }} />
                  <b use:typed>{reading(moved(setting))}</b>
                {/if}
              </label>
            {/each}
            {#if section === "Paddles"}
              <div class="calibrate">
                {#if calibrating}
                  <span>Pull both clutch paddles all the way in, then let go.</span>
                  <button type="button" class="primary" disabled={busy} onclick={() => paddles(false)}>Done</button>
                {:else}
                  <span>Clutch Paddle Range</span>
                  <button type="button" disabled={busy} onclick={() => paddles(true)}>Calibrate Clutch Paddles</button>
                {/if}
              </div>
            {/if}
          </section>
        {/each}
        {#if tab === "general" && rim}
          <div class="full">{#key rim}<DeviceSettings id={rim} auto only={/^(combo|paddleAdaptive|paddleButton|screenRotate)/} />{/key}</div>
        {/if}
        </div>
        {#if !shown.length}<p class="sub">This wheel did not report any settings for this tab.</p>{/if}

        {#if tab !== "general"}
          <button class="primary" onclick={() => view = "lighting"}>
            {tab === "buttons" ? "Button Colours and Animations" : "Telemetry Effects and Animations"}
          </button>
        {/if}
        {#if message}<p class="message" class:failed role="status">{privacy.text(message)}</p>{/if}
        <p class="sub">Only settings your wheel answers for are shown. Each change is read back to confirm it.</p>
      </div>

      <aside class="card hero">
        <h2>Buttons and Lights</h2>
        <DeviceStage kind="wheel" name={devices()?.find((device) => device.kind === "wheel")?.name ?? `MOZA ${wheel.model} Wheel`} />
      </aside>
    </div>
  {:else if otherBase}
    <!-- Another make's wheel and base are set up as one. -->
    <div class="card empty"><p>Your {otherBase.manufacturer} wheel is set up together with its base, on the Base page.</p></div>
  {:else}
    <div class="card empty">
      {#if problem}<p>{privacy.text(problem)}</p>{:else}<Spinner label="Looking for your wheel…" />{/if}
      <p class="sub">The wheel is found through a connected MOZA wheelbase. Close Pit House first.</p>
    </div>
  {/if}
</div>

<style>
  .which { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; margin-bottom: 12px; }
  .calibrate { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px; padding-top: 10px; }
  .sub { color: var(--kmd-muted); font-size: 12.5px; }
  .views { display: flex; gap: 4px; padding: 4px; border: 1px solid var(--kmd-stroke); border-radius: 12px; }
  .views button { border: 0; background: transparent; box-shadow: none; color: var(--kmd-muted); }
  .views button.chosen { background: linear-gradient(135deg, var(--kmd-accent-1), var(--kmd-accent-3)); color: #fff; }
  .layout { display: grid; flex: 1; grid-template-columns: minmax(0, 1fr) clamp(400px, 34vw, 820px); gap: 10px; align-items: stretch; }
  .settings { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .settings > button { align-self: flex-start; }
  .cards { display: grid; flex: 1; grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr)); gap: 10px; align-items: stretch; }
  .cards :global(section.card) { align-content: start; }
  .full { display: grid; }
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
  .hero { display: flex; flex-direction: column; align-items: center; gap: 12px; }
  .hero h2 { align-self: stretch; }
  .empty { padding: 40px; text-align: center; }
  .message { color: var(--kmd-live); font-size: 12.5px; }
  .message.failed { color: var(--kmd-warning); }
  @media (max-width: 900px) { .layout { grid-template-columns: 1fr; } .hero { order: -1; } }
</style>

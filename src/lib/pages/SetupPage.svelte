<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import AccountMenu from "../components/AccountMenu.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { ACCENTS, DEFAULT_ACCENT, THEMES, applyAppearance } from "../appearance";
  import { setUnit, units, UNIT_ROWS } from "../units.svelte";

  type Preferences = { theme: string; accent: string; text_weight: string; font: string; discord_rich_presence: boolean; setup_complete: boolean };

  type Channel = "early_access" | "stable";
  type Setup = { accepted: boolean; complete: boolean; update_channel: Channel; error: string | null };
  type Device = { id: string; name: string; kind: string };
  let { setup, reviewing = false, onFinish, onCancel }: {
    setup: Setup; reviewing?: boolean; onFinish: () => Promise<void>; onCancel: () => void;
  } = $props();

  let accepted = $state(false);
  let confirmed = $state(false);
  let step = $state(0);
  let channel = $state<Channel>("early_access");
  let busy = $state(false);
  let error = $state("");
  let devices = $state<Device[] | null>(null);
  const titles = ["Do You Want to Sign In?", "Choose Your Look", "Choose Your Units", "Your Devices", "Almost Done"];
  const DEVICES = 3;
  let preferences = $state<Preferences | null>(null);
  let windows = $state(false);
  let autostart = $state(false);

  const load = () => invoke<Preferences>("get_application_settings").then((found) => preferences = found).catch((reason) => error = String(reason));
  onMount(() => {
    void load();
    void invoke<{ platform: string }>("get_app_info").then(async (info) => {
      windows = info.platform === "Windows";
      if (windows) autostart = await invoke<boolean>("get_windows_autostart");
    }).catch(() => {});
  });

  // Saved as it is chosen, so it is already on screen.
  async function choose<K extends keyof Preferences>(key: K, value: Preferences[K]) {
    if (!preferences) return;
    preferences[key] = value;
    const settings = $state.snapshot(preferences);
    applyAppearance(settings.theme, settings.accent, settings.text_weight, settings.font);
    try { await invoke("save_application_settings", { settings }); }
    catch (reason) { error = String(reason); }
  }

  async function startWithWindows(enabled: boolean) {
    try { autostart = await invoke<boolean>("set_windows_autostart", { enabled }); }
    catch (reason) { error = String(reason); }
  }

  $effect(() => {
    accepted = setup.accepted;
    channel = setup.update_channel;
  });

  async function accept() {
    busy = true;
    error = "";
    try {
      const value = await invoke<Setup>("accept_warning", { confirmed });
      accepted = value.accepted;
    } catch (reason) { error = String(reason); }
    finally { busy = false; }
  }

  async function scan() {
    busy = true;
    error = "";
    try { devices = await invoke<Device[]>("scan_devices"); }
    catch (reason) { devices = null; error = String(reason); }
    finally { busy = false; }
  }

  async function finish() {
    busy = true;
    error = "";
    try {
      await invoke("finish_setup", { updateChannel: channel });
      await onFinish();
    } catch (reason) { error = String(reason); }
    finally { busy = false; }
  }

  // The account has been through this on another PC.
  let returning = $state(false);

  async function restore() {
    busy = true;
    error = "";
    try {
      const { status } = await invoke<{ status: string }>("cloud_sync", { keep: "cloud" });
      if (status === "offline") throw "Your settings could not be downloaded. Check your connection and try again.";
      await invoke("finish_setup", { updateChannel: channel });
      // Downloaded files are put in place as the app starts.
      if (status === "restart") await invoke("restart_app");
      else await onFinish();
    } catch (reason) { error = String(reason); busy = false; }
  }

  async function next() {
    // Signing in brings the account's look with it, so that is what is shown next.
    if (step === 0 && !returning) {
      busy = true;
      try {
        await invoke("sync_settings");
        await load();
        if (preferences) applyAppearance(preferences.theme, preferences.accent, preferences.text_weight, preferences.font);
      } catch { /* Signed out or offline: this PC's settings stand. */ }
      busy = false;
      if (!reviewing && !returning && preferences?.setup_complete) { returning = true; return; }
    }
    returning = false;
    step += 1;
    if (step === DEVICES && !devices) await scan();
  }
</script>

<div class="setup">
  <main class="card">
    <div class="brand"><img src="/kimdog.png" alt="" /><span>KimDog Controller</span></div>
    {#if !accepted}
      <h1>Hardware Warning</h1>
      <p>Use KimDog Controller at your own risk. The app can change wheelbase settings and control your hardware.</p>
      <p>KimDog Studios is not responsible for bricked devices, damage, loss of warranty, or data loss.</p>
      <label class="confirm"><input type="checkbox" bind:checked={confirmed} /> I understand these risks and accept responsibility for using the app.</label>
      <footer>
        <button disabled={busy} onclick={() => invoke("decline_warning")}>Decline and Exit</button>
        <button class="primary" disabled={!confirmed || busy || !!setup.error} onclick={accept}>{busy ? "Saving…" : "Accept and Continue"}</button>
      </footer>
    {:else if returning}
      <h1>Welcome Back</h1>
      <p>Your account is already set up. KimDog Controller can bring your settings and presets to this PC, restarting once to load them.</p>
      <footer>
        <button disabled={busy} onclick={next}>Set Up Again Instead</button>
        <button class="primary" disabled={busy} onclick={restore}>{busy ? "Restoring…" : "Restore My Settings"}</button>
      </footer>
    {:else}
      <p class="step">Setup · {step + 1} of {titles.length}</p>
      <h1>{titles[step]}</h1>
      {#if step === 0}
        <p>A KimDog Studios account keeps your setups and settings, and lets you share presets. Signing in is optional, and you can do it later from the title bar.</p>
        <div class="account"><AccountMenu wide direct /></div>
      {:else if step === 1}
        {#if preferences}
          <div class="themes" role="group" aria-label="Theme">
            {#each THEMES as [id, title, hint] (id)}
              <button type="button" aria-pressed={(preferences.theme || "dark") === id} onclick={() => choose("theme", id)}><b>{title}</b><small>{hint}</small></button>
            {/each}
          </div>
          <div class="accents" role="group" aria-label="Accent Colour">
            {#each ACCENTS as [colour, name] (colour)}
              <button type="button" title={name} aria-label={name} style:background={colour}
                aria-pressed={(preferences.accent || DEFAULT_ACCENT) === colour} onclick={() => choose("accent", colour)}></button>
            {/each}
          </div>
          <p>Fonts and your own themes are in Settings → Appearance.</p>
        {/if}
      {:else if step === 2}
        {#each UNIT_ROWS as item (item.key)}
          <div class="unit"><span>{item.title}</span>
            <span class="segments" role="group" aria-label={item.title}>
              {#each item.choices as [value, label] (value)}
                <button type="button" aria-pressed={units[item.key] === value} onclick={() => setUnit(item.key, value as never)}>{label}</button>
              {/each}
            </span>
          </div>
        {/each}
      {:else if step === DEVICES}
        {#if busy}<p role="status">Scanning for connected USB and serial devices…</p>
        {:else if devices?.length}
          <ul>{#each devices as device (device.id)}<li>{device.name}</li>{/each}</ul>
        {:else if devices}<p>No devices detected. Connect your hardware and scan again, or continue.</p>{/if}
        <button class="scan" disabled={busy} onclick={scan}>Scan Again</button>
      {:else}
        {#if windows}
          <label class="channel">Start KimDog Controller When You Sign In to Windows
            <input type="checkbox" checked={autostart} onchange={(event) => startWithWindows(event.currentTarget.checked)} /></label>
        {/if}
        {#if preferences}
          <label class="channel">Show What You Are Playing on Discord
            <input type="checkbox" checked={preferences.discord_rich_presence} onchange={(event) => choose("discord_rich_presence", event.currentTarget.checked)} /></label>
        {/if}
        <label class="channel">Update Channel
          <select bind:value={channel} disabled={busy}>
            <option value="early_access">Early Access</option>
            <option value="stable">Stable</option>
          </select>
        </label>
        <p>Everything here can be changed later in Settings.</p>
      {/if}
      <footer>
        {#if step > 0}
          <button disabled={busy} onclick={() => step -= 1}>Back</button>
        {:else if reviewing}
          <button disabled={busy} onclick={onCancel}>Cancel Setup</button>
        {:else}
          <button disabled={busy} onclick={() => invoke("decline_warning")}>Exit Setup</button>
        {/if}
        {#if step < titles.length - 1}
          <button class="primary" disabled={busy} onclick={next}>Continue</button>
        {:else}
          <button class="primary" disabled={busy} onclick={finish}>{busy ? "Starting…" : "Finish Setup"}</button>
        {/if}
      </footer>
    {/if}
    {#if error || setup.error}<p class="error" role="alert">{privacy.text(error || setup.error)}</p>{/if}
  </main>
</div>

<style>
  .setup { height: 100%; overflow: auto; display: grid; place-items: center; padding: 28px; background: radial-gradient(70% 60% at 50% 0%, var(--kmd-accent-subtle), transparent), var(--kmd-canvas); }
  .card { border-radius: var(--radius-lg); max-width: 640px; width: 100%; padding: 30px; display: grid; gap: 15px; }
  .brand { display: flex; align-items: center; gap: 9px; color: var(--kmd-muted); font-weight: 600; }
  .brand img { width: 32px; height: 32px; }
  p, small { color: var(--kmd-muted); line-height: 1.5; }
  .confirm, .channel { display: flex; align-items: center; gap: 10px; }
  .confirm { border: 1px solid var(--kmd-stroke); padding: 12px; border-radius: var(--radius-sm); }
  .themes { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .themes button { display: grid; gap: 3px; justify-items: start; text-align: left; padding: 12px; }
  .themes button[aria-pressed="true"] { border-color: var(--kmd-accent); background: var(--kmd-accent-subtle); }
  .accents { display: flex; flex-wrap: wrap; gap: 10px; }
  .accents button { width: 30px; height: 30px; padding: 0; border-radius: 50%; }
  .accents button[aria-pressed="true"] { outline: 2px solid var(--kmd-text); outline-offset: 2px; }
  .unit { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; font-size: 13px; }
  .segments { display: flex; flex-wrap: wrap; gap: 4px; }
  .segments button { padding: 5px 10px; font-size: 12px; }
  .segments button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .step { font-size: 12px; font-weight: 700; color: var(--kmd-accent); margin-bottom: -9px; }
  footer { display: flex; justify-content: space-between; gap: 10px; flex-wrap: wrap; margin-top: 6px; }
  ul { list-style: none; max-height: 175px; overflow: auto; display: grid; gap: 7px; }
  li { padding: 6px 0; border-bottom: 1px solid var(--kmd-stroke); }
  .scan, .account { justify-self: start; }
  .channel { justify-content: space-between; }
  .error { color: var(--kmd-warning); }
</style>

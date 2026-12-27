<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { preview, setMasterVolume, setSound, sounds, tunesFor, type Kind } from "../sounds.svelte";
  import { setUnit, units, type Units } from "../units.svelte";
  import { applyAppearance } from "../appearance";
  import ThemeSettings from "../components/ThemeSettings.svelte";
  import ServiceStatus from "../components/ServiceStatus.svelte";
  import Spinner from "../components/Spinner.svelte";
  import Icon from "../components/Icon.svelte";
  import AboutPanel from "../components/AboutPanel.svelte";
  import { privacy } from "../privacy.svelte";
  import UpdatesPanel from "../components/UpdatesPanel.svelte";
  import DeviceControl from "../components/DeviceControl.svelte";
  import DashboardDesigner from "../components/DashboardDesigner.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-shell";

  type Info = {name:string;version:string;stage:string;platform:string};
  type Preferences = {compact_sidebar:boolean;start_minimized:boolean;privacy_mode:boolean;developer_mode:boolean;discord_rich_presence:boolean;automatic_telemetry_setup:boolean;compact_density:boolean;close_to_tray:boolean;minimize_to_tray:boolean;performance_mode:boolean;theme:string;accent:string;text_weight:string;font:string};
  type Inventory = {root:string;snapshots:string[];restore_pending:boolean};
  let { onPreferences, onRunSetup }: { onPreferences: (settings: Preferences) => void; onRunSetup: () => void } = $props();
  type Section = "General" | "Devices" | "Dashboards" | "Appearance" | "Units" | "Audio" | "Controller" | "Backups" | "Updates" | "Status" | "Advanced" | "About";
  const sections: [Section, string][] = [
    ["General", "power"], ["Devices", "plug"], ["Dashboards", "games"], ["Appearance", "sidebar"], ["Units", "thermometer"], ["Audio", "bell"], ["Controller", "steering-wheel"],
    ["Backups", "cloud"], ["Updates", "refresh"], ["Status", "info"], ["Advanced", "wrench"], ["About", "info"],
  ];
  const UNIT_ROWS: { key: keyof Units; icon: string; title: string; hint: string; choices: [string, string][] }[] = [
    { key: "distance", icon: "games", title: "Speed and Distance", hint: "Drive history, the speed readout and telemetry.", choices: [["mi", "Miles and mph"], ["km", "Kilometres and km/h"]] },
    { key: "temperature", icon: "thermometer", title: "Temperature", hint: "The wheel base and anything a game reports.", choices: [["C", "Celsius °C"], ["F", "Fahrenheit °F"]] },
    { key: "power", icon: "power", title: "Engine Power", hint: "What a game reports the engine is making.", choices: [["bhp", "bhp"], ["kW", "kW"], ["PS", "PS"]] },
    { key: "torque", icon: "wrench", title: "Torque", hint: "Engine and steering torque from games.", choices: [["Nm", "Newton Metres"], ["lbft", "Pound-Feet"]] },
    { key: "fuel", icon: "library", title: "Fuel", hint: "Fuel level, capacity and use.", choices: [["L", "Litres"], ["gal", "UK Gallons"], ["usgal", "US Gallons"]] },
    { key: "weight", icon: "library", title: "Weight", hint: "Cargo, fuel and other weights from games. Tonnes shows kilograms below one tonne.", choices: [["kg", "Kilograms"], ["lb", "Pounds"], ["t", "Tonnes"]] },
    { key: "pressure", icon: "info", title: "Pressure", hint: "Tyre and boost pressures from games.", choices: [["psi", "PSI"], ["bar", "Bar"]] },
    { key: "time", icon: "history", title: "Clock", hint: "Times in drive history and elsewhere in the app.", choices: [["12", "12-hour · 1:00 pm"], ["24", "24-hour · 13:00"]] },
  ];
  const SOUND_ROWS: { kind: Kind; icon: string; title: string; hint: string }[] = [
    { kind: "notifications", icon: "bell", title: "Notification Sounds", hint: "When something is added to the bell: updates, cloud sync and the like." },
    { kind: "alerts", icon: "thermometer", title: "Alert Sounds", hint: "When something needs you now, such as the wheel base running hot." },
    { kind: "connections", icon: "plug", title: "Connection Sounds", hint: "When a device is plugged in or drops out." },
  ];
  /** The kind whose list of sounds is open. */
  let picking = $state<Kind | null>(null);
  const links = [
    { title: "Website", url: "https://kimdog-logistics.com/controller" },
    { title: "Help and Support", url: "https://kimdog-logistics.com/support" },
    { title: "GitHub", url: "https://github.com/NotKimDog/KimDog-Controller" },
  ];
  async function visit(url: string) {
    try { await open(url); } catch (reason) { error = String(reason); }
  }
  let sync = $state<"" | "saving" | "synced" | "signed_out" | "offline">("");
  const syncText = {
    "": "", saving: "Saving…", synced: "Saved to your KimDog account",
    signed_out: "Saved on this PC · sign in to keep them with your account",
    offline: "Saved on this PC · the website could not be reached",
  };
  let section = $state<Section>("General");
  let info = $state<Info | null>(null);
  let preferences = $state<Preferences | null>(null);
  let backups = $state<Inventory | null>(null);
  let selected = $state("");
  let path = $state("");
  let followGame = $state(false);
  let keyboardOutput = $state(false);
  let autostart = $state<boolean | null>(null);
  let autostartPending = $state(false);
  let asAdmin = $state(false);
  let busy = $state(false);
  let message = $state("");
  let error = $state("");

  onMount(async () => {
    try {
      const [identity, settings, inventory, presets, input] = await Promise.all([
        invoke<Info>("get_app_info"), invoke<Preferences>("get_application_settings"), invoke<Inventory>("list_settings_backups"),
        invoke<{follow_game:boolean}>("get_presets"),invoke<{settings:{enabled:boolean}}>("get_input"),
      ]);
      void syncNow();
      info = identity; preferences = settings; backups = inventory; followGame = presets.follow_game; keyboardOutput = input.settings.enabled;
      if (identity.platform === "Windows") {
        autostart = await invoke<boolean>("get_windows_autostart");
        asAdmin = await invoke<boolean>("get_run_as_admin");
      }
    } catch (reason) { error = String(reason); }
  });

  // Kept current, so a switch here does not put back what a paired device just changed.
  onMount(() => {
    const changed = listen("settings-changed", () => void invoke<Preferences>("get_application_settings").then((settings) => preferences = settings).catch(() => {}));
    return () => void changed.then((stop) => stop());
  });

  async function run(operation: () => Promise<string>) {
    if (busy) return;
    error = ""; message = ""; busy = true;
    try {
      message = await operation();
      backups = await invoke<Inventory>("list_settings_backups");
    } catch (reason) { error = String(reason); }
    finally { busy = false; }
  }

  async function toggleAutostart(enabled: boolean) {
    if (autostartPending) return;
    autostartPending = true;
    error = "";
    message = "";
    try {
      autostart = await invoke<boolean>("set_windows_autostart", { enabled });
      message = autostart ? "KimDog will start when you sign in to Windows." : "Windows startup disabled.";
    } catch (reason) { error = String(reason); }
    finally { autostartPending = false; }
  }

  async function toggleAdmin(enabled: boolean) {
    error = ""; message = "";
    try {
      await invoke("set_run_as_admin", { enabled });
      asAdmin = enabled;
      message = enabled ? "Close KimDog and open it again. Windows will ask you to allow it." : "KimDog opens normally from next time.";
    } catch (reason) { asAdmin = !enabled; error = String(reason); }
  }

  // The account's copy may be newer, or this PC's may not have reached it yet.
  async function syncNow() {
    try {
      const result = await invoke<{ preferences: Preferences; status: "synced" | "signed_out" | "offline" }>("sync_settings");
      preferences = result.preferences;
      sync = result.status;
      privacy.enabled = result.preferences.privacy_mode;
      onPreferences(result.preferences);
    } catch (reason) { error = String(reason); }
  }

  let cloud = $state<{ status: string; message: string } | null>(null);
  let syncing = $state(false);
  async function cloudSync(keep: "cloud" | "local" | null = null) {
    syncing = true;
    try { cloud = await invoke("cloud_sync", { keep }); }
    catch (reason) { error = String(reason); }
    finally { syncing = false; }
  }
  $effect(() => {
    if (section === "Backups") void cloudSync();
  });

  // Each switch saves as it is flipped: on this PC first, then to the account.
  async function set<K extends keyof Preferences>(key: K, value: Preferences[K]) {
    if (!preferences) return;
    preferences[key] = value;
    const settings = $state.snapshot(preferences);
    error = "";
    sync = "saving";
    try {
      await invoke("save_application_settings", { settings });
      privacy.enabled = settings.privacy_mode;
      onPreferences(settings);
      applyAppearance(settings.theme, settings.accent, settings.text_weight, settings.font);
      await syncNow();
    } catch (reason) { sync = ""; error = String(reason); }
  }
</script>

{#if busy}<Spinner floating label="Working…" />{/if}

{#snippet heading(icon: string, title: string, hint: string)}
  <div class="heading">
    <span class="badge big"><Icon name={icon} size={20} /></span>
    <div><h2>{title}</h2><small>{hint}</small></div>
  </div>
{/snippet}

{#snippet row(icon: string, title: string, hint: string, checked: boolean, change: (value: boolean) => void, disabled = false)}
  <label class="row-setting" class:on={checked} class:off={disabled}>
    <span class="badge"><Icon name={icon} /></span>
    <span class="words"><b>{title}</b>{#if hint}<small>{hint}</small>{/if}</span>
    <input type="checkbox" {checked} {disabled} onchange={(event) => change(event.currentTarget.checked)} />
  </label>
{/snippet}

{#snippet pref(key: Exclude<keyof Preferences, "theme" | "accent" | "text_weight" | "font">, icon: string, title: string, hint: string)}
  {#if preferences}{@render row(icon, title, hint, preferences[key], (value) => void set(key, value))}{/if}
{/snippet}

<div class="page">
  <header class="top">
    <h1>Settings</h1>
    {#if sync}
      <button class="sync-state" class:ok={sync === "synced"} class:warn={sync === "offline"} title="Check Again"
        disabled={sync === "saving"} onclick={() => void syncNow()}>
        <Icon name="cloud" size={16} /><span role="status">{syncText[sync]}</span><Icon name="refresh" size={14} />
      </button>
    {/if}
  </header>
  <div class="layout">
    <nav aria-label="Settings Sections">
      {#each sections as [item, icon] (item)}
        <button aria-current={section === item ? "page" : undefined} onclick={() => section = item}><Icon name={icon} size={17} />{item}</button>
      {/each}
      <div class="about">
        {#if info}<small>KimDog Controller V{info.version}</small>{/if}
        {#each links as link (link.url)}
          <button class="link" onclick={() => visit(link.url)}>{link.title}</button>
        {/each}
      </div>
    </nav>
    <div class="content">
      {#if message}<p class="success" role="status">{privacy.text(message)}</p>{/if}
      {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
      {#if section === "General" && preferences}
        <section class="card">
          {@render heading("power", "Startup and Tray", "How KimDog opens, hides and closes.")}
          {#if info?.platform === "Windows"}
            {@render row("power", "Start with Windows", "Open KimDog when you sign in.", autostart ?? false, (value) => void toggleAutostart(value), autostart === null || autostartPending)}
            {@render row("wrench", "Run as Administrator", "Only needed when a game runs as administrator and will not take KimDog's keys. Windows asks you to allow it each time KimDog starts, and games KimDog starts may run as administrator too.", asAdmin, (value) => void toggleAdmin(value))}
          {/if}
          {@render pref("start_minimized", "minimise", "Start Minimised", "Takes effect next time KimDog starts.")}
          {@render pref("minimize_to_tray", "tray", "Minimise to the System Tray", "Lights, inputs and telemetry keep running. Click the tray icon to come back.")}
          {@render pref("close_to_tray", "close", "Close Button Hides to the Tray", "Use Quit in the tray menu to exit.")}
        </section>
        <div class="pair">
        <section class="card">
          {@render heading("bolt", "Performance", "How hard it works.")}
          {@render pref("performance_mode", "bolt", "Performance Mode", "Refresh readouts twice a second while KimDog is in the background. Game output is unaffected.")}
        </section>
        <section class="card">
          {@render heading("games", "Privacy and Games", "What is shown, shared and set up for you.")}
          {@render pref("privacy_mode", "eye-off", "Privacy Mode", "Hide names and folders on screen.")}
          {#if info?.platform === "Windows"}
            {@render pref("automatic_telemetry_setup", "plug", "Set Up Game Telemetry Automatically", "Install and update the files for detected games. Games in use are updated after they close.")}
          {/if}
          {#if info && ["Windows", "Linux", "macos"].includes(info.platform)}
            {@render pref("discord_rich_presence", "chat", "Discord Rich Presence", "Show the game or page you are on. Privacy Mode pauses it.")}
          {/if}
        </section>
        </div>
        <p class="hint">Shortcuts: Ctrl+1 to Ctrl+9 switch pages in sidebar order, Ctrl+, opens Settings.</p>
      {:else if section === "Devices"}
        <DeviceControl />
      {:else if section === "Dashboards"}
        <DashboardDesigner />
      {:else if section === "Appearance" && preferences}
        <ThemeSettings theme={preferences.theme || "dark"} accent={preferences.accent} weight={preferences.text_weight} font={preferences.font}
          onSet={set} />
        <section class="card">
          {@render heading("sidebar", "Layout", "How much fits on screen.")}
          {@render pref("compact_density", "density", "Compact Density", "Fit more on small rig monitors.")}
        </section>
      {:else if section === "Units"}
        <section class="card">
          {@render heading("thermometer", "Units", "How measurements are shown, here and on your phone or tablet.")}
          {#each UNIT_ROWS as item (item.key)}
            <div class="row-setting choice">
              <span class="badge"><Icon name={item.icon} /></span>
              <span class="words"><b>{item.title}</b><small>{item.hint}</small></span>
              <span class="segments" role="group" aria-label={item.title}>
                {#each item.choices as [value, label] (value)}
                  <button aria-pressed={units[item.key] === value} onclick={() => setUnit(item.key, value as never)}>{label}</button>
                {/each}
              </span>
            </div>
          {/each}
        </section>
      {:else if section === "Audio"}
        <section class="card">
          {@render heading("bell", "Audio", "The app's own sounds. Game audio is not affected.")}
          <div class="row-setting choice">
            <span class="badge"><Icon name="bell" /></span>
            <span class="words"><b>Master Volume</b><small>Sets the level of every sound below.</small></span>
            <span class="volume">
              <input type="range" min="0" max="100" step="5" value={sounds.volume} aria-label="Master Volume" style="--fill:{sounds.volume}%"
                oninput={(event) => setMasterVolume(Number(event.currentTarget.value))} />
              <output>{sounds.volume}%</output>
            </span>
          </div>
          {#each SOUND_ROWS as item (item.kind)}
            <div class="row-setting choice" class:on={sounds[item.kind].on}>
              <span class="badge"><Icon name={item.icon} /></span>
              <span class="words"><b>{item.title}</b><small>{item.hint}</small></span>
              <span class="volume">
                <input type="range" min="0" max="100" step="5" value={sounds[item.kind].volume} aria-label={`${item.title} volume`}
                  disabled={!sounds[item.kind].on} style="--fill:{sounds[item.kind].volume}%"
                  oninput={(event) => setSound(item.kind, { volume: Number(event.currentTarget.value) })} />
                <output>{sounds[item.kind].volume}%</output>
                <button class="pick" aria-expanded={picking === item.kind} aria-controls={`tunes-${item.kind}`}
                  onclick={() => picking = picking === item.kind ? null : item.kind}>Sound {sounds[item.kind].tune + 1} <i aria-hidden="true"></i></button>
                <input type="checkbox" checked={sounds[item.kind].on} aria-label={item.title}
                  onchange={(event) => { setSound(item.kind, { on: event.currentTarget.checked }); if (event.currentTarget.checked) preview(item.kind); }} />
              </span>
            </div>
            {#if picking === item.kind}
              <ul class="tunes" id={`tunes-${item.kind}`} aria-label={`${item.title} to choose from`}>
                {#each tunesFor(item.kind) as name, index (name)}
                  <li class:chosen={sounds[item.kind].tune === index}>
                    <button class="play" aria-label={`Preview Sound ${index + 1}`} onclick={() => preview(item.kind, index)}>▶</button>
                    <span class="words"><b>Sound {index + 1}{index === 0 ? " · Default" : ""}</b><small>{name}</small></span>
                    <button aria-pressed={sounds[item.kind].tune === index}
                      onclick={() => { setSound(item.kind, { tune: index }); preview(item.kind, index); }}>{sounds[item.kind].tune === index ? "Selected" : "Use"}</button>
                  </li>
                {/each}
              </ul>
            {/if}
          {/each}
        </section>
      {:else if section === "Controller" && info}
        <section class="card">
          {@render heading("steering-wheel", "Controller", "These two stay on this PC.")}
          {@render row("profiles", "Follow Game Presets", "Switch preset when a game you have tied to one is running.", followGame, (enabled) => void run(async () => {
            await invoke("set_follow_game", { enabled }); followGame = enabled; return "Follow game updated.";
          }), busy)}
          {@render row("mapping", "Send Mapped Keyboard Input", info.platform === "Windows" ? "Turn button maps into key presses." : "Available on Windows.", keyboardOutput, (enabled) => void run(async () => {
            const view = await invoke<{ settings: Record<string, unknown> }>("get_input");
            await invoke("save_input", { settings: { ...view.settings, enabled } });
            keyboardOutput = enabled; return "Keyboard output updated.";
          }), busy || info.platform !== "Windows")}
        </section>
      {:else if section === "About" && info}
        <AboutPanel version={info.version} platform={info.platform} onUpdates={() => section = "Updates"} />
      {:else if section === "Status"}
        <ServiceStatus />
      {:else if section === "Updates"}
        <UpdatesPanel />
      {:else if section === "Advanced" && preferences}
        <section class="card">
          {@render heading("wrench", "Troubleshooting", "For when something is not behaving.")}
          {@render pref("developer_mode", "debug", "Developer Mode", "Show the Debug Console in the sidebar, with live telemetry, input timings and diagnostic exports.")}
          <div class="row"><button class="with-icon" onclick={onRunSetup}><Icon name="refresh" size={16} /> Run Setup Again</button></div>
        </section>
  {:else if section === "Backups" && backups}
    <section class="card sync">
      {@render heading("cloud", "Cloud Sync", "Your settings, kept with your KimDog account.")}
      <p>Presets, lighting and telemetry effects, button maps, stalks and vibration are saved to your account as they change. A newer copy from another PC is loaded at the next start, after this PC's files are backed up.</p>
      <p role="status" class:success={cloud?.status === "synced"}>{cloud?.message ?? "Checking…"}</p>
      <div class="row">
        {#if cloud?.status === "conflict"}
          <button class="primary" disabled={syncing} onclick={() => cloudSync("local")}>Keep This PC's Settings</button>
          <button disabled={syncing} onclick={() => {
            if (window.confirm("Replace this PC's settings with the cloud copy at the next start? KimDog backs up the current ones first.")) void cloudSync("cloud");
          }}>Use the Cloud Copy</button>
        {:else}
          <button disabled={syncing} onclick={() => cloudSync()}>Sync Now</button>
        {/if}
      </div>
    </section>
    <section class="card sync">
      {@render heading("backup", "Local Backup and Transfer", "Keep a copy, or move your setup to another PC.")}
      <p>Backups include mappings, stalk settings, presets, RGB and the game list. Keep the ZIP backup to move settings to another PC. Older JSON backups can still be imported.</p>
      <p class="path">{privacy.path(backups.root + "\\Backups")}</p>
      <button class="primary with-icon" onclick={() => run(async () => {
        selected = await invoke<string>("create_settings_backup"); return "Created " + selected;
      })} disabled={busy}><Icon name="backup" size={16} /> Create Settings Backup</button>
      <div class="row">
        <label>Backup File Path <input type={privacy.enabled ? "password" : "text"} autocomplete="off" bind:value={path} placeholder="C:\…\settings-backup.zip" /></label>
        <button disabled={busy || !path.trim()} onclick={() => run(async () => {
          selected = await invoke<string>("import_settings_backup",{path: path.trim().replace(/^"|"$/g,"")});
          return "Backup imported. Select Restore on restart to apply it.";
        })}>Import Bundle</button>
      </div>
      <div class="row">
        <label>Saved Backup <select bind:value={selected}>
          <option value="">Choose a Backup</option>
          {#each backups.snapshots as snapshot (snapshot)}<option value={snapshot}>{snapshot}</option>{/each}
        </select></label>
        <button disabled={busy || !selected} onclick={() => {
          if (window.confirm("Restore the selected settings at next launch? KimDog will back up your current settings first.")) {
            void run(async () => {
              await invoke("queue_settings_restore",{name:selected});
              return "Restore queued for the next launch.";
            });
          }
        }}>Restore on Restart</button>
      </div>
      {#if backups.restore_pending}<p class="success">A restore is queued for the next launch.</p>{/if}
    </section>
  {/if}
    </div>
  </div>
</div>

<style>
  .badge { display: grid; place-items: center; width: 36px; height: 36px; flex-shrink: 0; border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 5%, transparent); color: var(--kmd-muted); transition: background-color 0.2s ease, color 0.2s ease, box-shadow 0.2s ease; }
  .badge.big { width: 44px; height: 44px; border-radius: 13px; }
  .badge.big, .row-setting.on .badge { background: var(--kmd-accent-subtle); color: var(--kmd-accent); box-shadow: inset 0 0 0 1px rgba(157, 107, 255, 0.35); }
  .heading { display: flex; align-items: center; gap: 14px; margin-bottom: 10px; }
  .heading h2 { margin: 0; }
  .heading small { color: var(--kmd-muted); font-size: 12.5px; }
  .words { display: grid; gap: 3px; flex: 1; min-width: 0; }
  .pair { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(420px, 100%), 1fr)); gap: 14px; align-items: stretch; }
  .with-icon { display: inline-flex; align-items: center; gap: 8px; }
  .page { max-width: none; }
  .top { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 12px; margin-bottom: 8px; }
  p { color: var(--kmd-muted); margin: 0; }
  .layout { display: grid; grid-template-columns: 210px minmax(0, 1fr); gap: 24px; align-items: start; }
  nav { position: sticky; top: 0; display: grid; gap: 3px; }
  nav > button { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border: 0; border-radius: 10px; background: none; box-shadow: none; color: var(--kmd-muted); font-weight: 700; text-align: left; }
  nav > button:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-ink) 6%, transparent); color: var(--kmd-text); }
  nav > button[aria-current] { background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); color: var(--kmd-text); box-shadow: inset 3px 0 0 var(--kmd-accent); }
  .about { display: grid; justify-items: start; gap: 2px; margin-top: 16px; padding: 12px 14px 0; border-top: 1px solid var(--kmd-stroke); }
  .about small { margin-bottom: 4px; color: var(--kmd-muted); font-size: 11.5px; }
  .content { display: grid; gap: 14px; align-content: start; max-width: 1100px; min-width: 0; }
  .content .card { display: grid; gap: 4px; margin: 0; padding: 18px 20px; border: 1px solid var(--kmd-stroke); border-radius: 14px; background: color-mix(in srgb, var(--kmd-ink) 3%, transparent); box-shadow: none; }
  .link { padding: 3px 0; border: 0; background: none; box-shadow: none; color: var(--kmd-muted); font-size: 12.5px; text-decoration: underline; }
  .link:hover:not(:disabled) { background: none; color: var(--kmd-accent); }
  .choice { flex-wrap: wrap; cursor: default; }
  .segments { display: flex; flex-wrap: wrap; gap: 4px; padding: 4px; border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 6%, transparent); }
  .segments button { padding: 6px 14px; border: 0; background: none; box-shadow: none; color: var(--kmd-muted); font-size: 12.5px; }
  .segments button[aria-pressed="true"] { background: color-mix(in srgb, var(--kmd-glow) 28%, transparent); color: var(--kmd-text); box-shadow: inset 0 0 0 1px var(--kmd-accent); }
  .volume { display: flex; align-items: center; gap: 10px; }
  .volume input[type="range"] { width: 200px; }
  .volume output { width: 42px; color: var(--kmd-accent); font-family: var(--font-numeric); text-align: right; }
  .pick { display: inline-flex; align-items: center; justify-content: space-between; gap: 10px; min-width: 112px; }
  .pick i { width: 7px; height: 7px; border: solid currentColor; border-width: 0 2px 2px 0; transform: translateY(-2px) rotate(45deg); }
  .pick[aria-expanded="true"] i { transform: translateY(2px) rotate(-135deg); }
  .tunes { display: grid; gap: 4px; margin: 0 0 8px 50px; padding: 8px; list-style: none; border: 1px solid var(--kmd-stroke); border-radius: 12px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); }
  .tunes li { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 9px; }
  .tunes li.chosen { background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); box-shadow: inset 0 0 0 1px var(--kmd-accent); }
  .tunes small { color: var(--kmd-muted); font-size: 12px; }
  .tunes .play { display: grid; place-items: center; width: 34px; height: 34px; padding: 0; border-radius: 50%; }
  @media (max-width: 800px) { .layout { grid-template-columns: 1fr; } nav { position: static; display: flex; flex-wrap: wrap; } .about { display: none; } }
  .row-setting { display: flex; align-items: center; gap: 14px; margin: 0 -10px; padding: 12px 10px; background: linear-gradient(var(--kmd-stroke), var(--kmd-stroke)) 10px 0 / calc(100% - 20px) 1px no-repeat; border-radius: 10px; cursor: pointer; transition: background-color 0.15s ease; }
  .row-setting:hover { background-color: color-mix(in srgb, var(--kmd-ink) 3%, transparent); }
  .row-setting.off { opacity: 0.55; cursor: default; }
  .row-setting small, .hint { color: var(--kmd-muted); font-size: 12.5px; }
  .row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-top: 8px; }
  .sync { gap: 12px; justify-items: start; }
  .sync label { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .sync-state { display: inline-flex; align-items: center; gap: 8px; background: var(--kmd-surface); font-size: 12px; color: var(--kmd-muted); border: 1px solid var(--kmd-stroke); border-radius: 99px; padding: 6px 12px; }
  .sync-state.ok { color: var(--kmd-live); }
  .sync-state.warn { color: var(--kmd-warning); }
  .path { overflow-wrap: anywhere; }
  .error { color: var(--kmd-warning); }
  .success { color: var(--kmd-live); }
</style>

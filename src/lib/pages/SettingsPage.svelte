<script lang="ts">
  import { setConnectionSounds, sounds } from "../sounds.svelte";
  import { applyAppearance } from "../appearance";
  import ThemeSettings from "../components/ThemeSettings.svelte";
  import ServiceStatus from "../components/ServiceStatus.svelte";
  import Spinner from "../components/Spinner.svelte";
  import Icon from "../components/Icon.svelte";
  import AboutPanel from "../components/AboutPanel.svelte";
  import { privacy } from "../privacy.svelte";
  import UpdatesPanel from "../components/UpdatesPanel.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-shell";

  type Info = {name:string;version:string;stage:string;platform:string};
  type Preferences = {compact_sidebar:boolean;start_minimized:boolean;privacy_mode:boolean;developer_mode:boolean;discord_rich_presence:boolean;automatic_telemetry_setup:boolean;compact_density:boolean;close_to_tray:boolean;minimize_to_tray:boolean;performance_mode:boolean;theme:string;accent:string;text_weight:string};
  type Inventory = {root:string;snapshots:string[];restore_pending:boolean};
  let { onPreferences, onRunSetup }: { onPreferences: (settings: Preferences) => void; onRunSetup: () => void } = $props();
  type Section = "General" | "Appearance" | "Controller" | "Backups" | "Updates" | "Status" | "Advanced" | "About";
  const sections: Section[] = ["General", "Appearance", "Controller", "Backups", "Updates", "Status", "Advanced", "About"];
  const links = [
    { title: "Website", url: "https://kimdog-logistics.com/controller" },
    { title: "Help and support", url: "https://kimdog-logistics.com/support" },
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
      if (identity.platform === "Windows") autostart = await invoke<boolean>("get_windows_autostart");
    } catch (reason) { error = String(reason); }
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
      applyAppearance(settings.theme, settings.accent, settings.text_weight);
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

{#snippet pref(key: Exclude<keyof Preferences, "theme" | "accent" | "text_weight">, icon: string, title: string, hint: string)}
  {#if preferences}{@render row(icon, title, hint, preferences[key], (value) => void set(key, value))}{/if}
{/snippet}

<div class="page">
  <header class="top">
    <h1>Settings</h1>
    {#if sync}
      <button class="sync-state" class:ok={sync === "synced"} class:warn={sync === "offline"} title="Check again"
        disabled={sync === "saving"} onclick={() => void syncNow()}>
        <Icon name="cloud" size={16} /><span role="status">{syncText[sync]}</span><Icon name="refresh" size={14} />
      </button>
    {/if}
  </header>
  <nav aria-label="Settings sections">
    {#each sections as item (item)}
      <button aria-current={section === item ? "page" : undefined} onclick={() => section = item}>{item}</button>
    {/each}
  </nav>
  <div class="layout">
    <div class="content">
      {#if message}<p class="success" role="status">{privacy.text(message)}</p>{/if}
      {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
      {#if section === "General" && preferences}
        <section class="card">
          {@render heading("power", "Startup and tray", "How KimDog opens, hides and closes.")}
          {#if info?.platform === "Windows"}
            {@render row("power", "Start with Windows", "Open KimDog when you sign in.", autostart ?? false, (value) => void toggleAutostart(value), autostart === null || autostartPending)}
          {/if}
          {@render pref("start_minimized", "minimise", "Start minimised", "Takes effect next time KimDog starts.")}
          {@render row("bell", "Connection sounds", "A short tone when a device is plugged in or drops out.", sounds.connections, setConnectionSounds)}
          {@render pref("minimize_to_tray", "tray", "Minimise to the system tray", "Lights, inputs and telemetry keep running. Click the tray icon to come back.")}
          {@render pref("close_to_tray", "close", "Close button hides to the tray", "Use Quit in the tray menu to exit.")}
        </section>
        <div class="pair">
        <section class="card">
          {@render heading("bolt", "Performance", "How hard it works.")}
          {@render pref("performance_mode", "bolt", "Performance Mode", "Refresh readouts twice a second while KimDog is in the background. Game output is unaffected.")}
        </section>
        <section class="card">
          {@render heading("games", "Privacy and games", "What is shown, shared and set up for you.")}
          {@render pref("privacy_mode", "eye-off", "Privacy Mode", "Hide names and folders on screen.")}
          {#if info?.platform === "Windows"}
            {@render pref("automatic_telemetry_setup", "plug", "Set up game telemetry automatically", "Install and update the files for detected games. Games in use are updated after they close.")}
          {/if}
          {#if info && ["Windows", "Linux", "macos"].includes(info.platform)}
            {@render pref("discord_rich_presence", "chat", "Discord Rich Presence", "Show the game or page you are on. Privacy Mode pauses it.")}
          {/if}
        </section>
        </div>
        <p class="hint">Shortcuts: Ctrl+1 to Ctrl+9 switch pages in sidebar order, Ctrl+, opens Settings.</p>
      {:else if section === "Appearance" && preferences}
        <ThemeSettings theme={preferences.theme || "dark"} accent={preferences.accent} weight={preferences.text_weight}
          onSet={set} />
        <section class="card">
          {@render heading("sidebar", "Layout", "How much fits on screen.")}
          {@render pref("compact_density", "density", "Compact density", "Fit more on small rig monitors.")}
        </section>
      {:else if section === "Controller" && info}
        <section class="card">
          {@render heading("steering-wheel", "Controller", "These two stay on this PC.")}
          {@render row("profiles", "Follow game presets", "Switch preset when a game you have tied to one is running.", followGame, (enabled) => void run(async () => {
            await invoke("set_follow_game", { enabled }); followGame = enabled; return "Follow game updated.";
          }), busy)}
          {@render row("mapping", "Send mapped keyboard input", info.platform === "Windows" ? "Turn button maps into key presses." : "Available on Windows.", keyboardOutput, (enabled) => void run(async () => {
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
          <div class="row"><button class="with-icon" onclick={onRunSetup}><Icon name="refresh" size={16} /> Run setup again</button></div>
        </section>
  {:else if section === "Backups" && backups}
    <section class="card sync">
      {@render heading("cloud", "Cloud sync", "Your settings, kept with your KimDog account.")}
      <p>Presets, lighting and telemetry effects, button maps, stalks and vibration are saved to your account as they change. A newer copy from another PC is loaded at the next start, after this PC's files are backed up.</p>
      <p role="status" class:success={cloud?.status === "synced"}>{cloud?.message ?? "Checking…"}</p>
      <div class="row">
        {#if cloud?.status === "conflict"}
          <button class="primary" disabled={syncing} onclick={() => cloudSync("local")}>Keep this PC's settings</button>
          <button disabled={syncing} onclick={() => {
            if (window.confirm("Replace this PC's settings with the cloud copy at the next start? KimDog backs up the current ones first.")) void cloudSync("cloud");
          }}>Use the cloud copy</button>
        {:else}
          <button disabled={syncing} onclick={() => cloudSync()}>Sync now</button>
        {/if}
      </div>
    </section>
    <section class="card sync">
      {@render heading("backup", "Local backup and transfer", "Keep a copy, or move your setup to another PC.")}
      <p>Backups include mappings, stalk settings, presets, RGB and the game list. Keep the ZIP backup to move settings to another PC. Older JSON backups can still be imported.</p>
      <p class="path">{privacy.path(backups.root + "\\Backups")}</p>
      <button class="primary with-icon" onclick={() => run(async () => {
        selected = await invoke<string>("create_settings_backup"); return "Created " + selected;
      })} disabled={busy}><Icon name="backup" size={16} /> Create settings backup</button>
      <div class="row">
        <label>Backup file path <input type={privacy.enabled ? "password" : "text"} autocomplete="off" bind:value={path} placeholder="C:\…\settings-backup.zip" /></label>
        <button disabled={busy || !path.trim()} onclick={() => run(async () => {
          selected = await invoke<string>("import_settings_backup",{path: path.trim().replace(/^"|"$/g,"")});
          return "Backup imported. Select Restore on restart to apply it.";
        })}>Import bundle</button>
      </div>
      <div class="row">
        <label>Saved backup <select bind:value={selected}>
          <option value="">Choose a backup</option>
          {#each backups.snapshots as snapshot (snapshot)}<option value={snapshot}>{snapshot}</option>{/each}
        </select></label>
        <button disabled={busy || !selected} onclick={() => {
          if (window.confirm("Restore the selected settings at next launch? KimDog will back up your current settings first.")) {
            void run(async () => {
              await invoke("queue_settings_restore",{name:selected});
              return "Restore queued for the next launch.";
            });
          }
        }}>Restore on restart</button>
      </div>
      {#if backups.restore_pending}<p class="success">A restore is queued for the next launch.</p>{/if}
    </section>
  {/if}
    </div>
    <aside aria-label="About this app">
      <img src="/kimdog.png" alt="" />
      <h2>KimDog Controller</h2>
      {#if info}<strong>V{info.version}</strong>{/if}
      <p>KimDog Studios</p>
      {#each links as link (link.url)}
        <button class="link" onclick={() => visit(link.url)}>{link.title}</button>
      {/each}
      <button class="link" onclick={() => section = "About"}>Credits and licences</button>
      <button class="primary" onclick={() => section = "Updates"}>Check for updates</button>
    </aside>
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
  nav { display: flex; flex-wrap: wrap; gap: 4px 24px; margin-bottom: 14px; }
  nav button { padding: 6px 0 9px; border: 0; border-bottom: 3px solid transparent; border-radius: 0; background: none; box-shadow: none; color: var(--kmd-muted); font-weight: 700; }
  nav button:hover:not(:disabled) { background: none; color: var(--kmd-text); }
  nav button[aria-current] { border-bottom-color: var(--kmd-accent-1); color: var(--kmd-text); }
  .layout { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 40px; align-items: start; }
  .content { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 480px), 1fr)); gap: 22px 40px; align-items: start; align-content: start; }
  .content > p, .content > .pair { grid-column: 1 / -1; }
  .content .card { display: grid; gap: 4px; margin: 0; padding: 0; border: 0; background: none; box-shadow: none; }
  .content .heading .badge { display: none; }
  aside { position: sticky; top: 0; display: grid; justify-items: start; gap: 8px; padding: 4px 0 4px 28px; border-left: 1px solid var(--kmd-stroke); }
  aside img { width: 72px; height: 72px; object-fit: contain; }
  aside h2 { margin: 6px 0 0; font-size: 22px; }
  .link { padding: 3px 0; border: 0; background: none; box-shadow: none; color: var(--kmd-muted); text-decoration: underline; }
  .link:hover:not(:disabled) { background: none; color: var(--kmd-accent); }
  aside .primary { margin-top: 8px; }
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
  @media (max-width: 900px) { .layout { grid-template-columns: 1fr; } aside { position: static; padding: 0; border: 0; } }
</style>

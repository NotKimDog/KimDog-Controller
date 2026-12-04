<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import UpdatesPanel from "../components/UpdatesPanel.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Info = {name:string;version:string;stage:string;platform:string};
  type Preferences = {compact_sidebar:boolean;start_minimized:boolean;privacy_mode:boolean;developer_mode:boolean;discord_rich_presence:boolean};
  type Inventory = {root:string;snapshots:string[];restore_pending:boolean};
  let { onPreferences, onRunSetup }: { onPreferences: (settings: Preferences) => void; onRunSetup: () => void } = $props();
  type Section = "General" | "Controller" | "Backups" | "Updates" | "Advanced";
  const sections: Section[] = ["General", "Controller", "Backups", "Updates", "Advanced"];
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

  function savePreferences() {
    if (!preferences) return;
    const settings = $state.snapshot(preferences);
    return run(async () => {
      await invoke("save_application_settings", { settings });
      privacy.enabled = settings.privacy_mode;
      onPreferences(settings);
      return "Application preferences saved.";
    });
  }
</script>

<div class="page">
  <header><h1>Settings</h1></header>
  <nav class="sections" aria-label="Settings sections">
    {#each sections as item (item)}
      <button aria-current={section === item ? "page" : undefined} onclick={() => section = item}>{item}</button>
    {/each}
  </nav>
  {#if message}<p class="success" role="status">{privacy.text(message)}</p>{/if}
  {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
  {#if section === "General" && preferences}
      <section class="card">
        <h2>Startup and appearance</h2>
        <label><input type="checkbox" bind:checked={preferences.compact_sidebar}/> Start with compact navigation</label>
        {#if info?.platform === "Windows"}
          <label><input type="checkbox" checked={autostart ?? false} disabled={autostart === null || autostartPending}
            onchange={(event) => {
              const enabled = event.currentTarget.checked;
              event.currentTarget.checked = autostart ?? false;
              void toggleAutostart(enabled);
            }} /> Start with Windows</label>
        {/if}
        <label><input type="checkbox" bind:checked={preferences.start_minimized}/> Start minimized on next launch</label>
        <label><input type="checkbox" bind:checked={preferences.privacy_mode}/> Privacy Mode</label>
        {#if info && ["Windows", "Linux", "macos"].includes(info.platform)}
          <label><input type="checkbox" bind:checked={preferences.discord_rich_presence}/> Discord Rich Presence</label>
          <p>Share the game or the settings page you are using through the Discord desktop app. Privacy Mode pauses sharing.</p>
        {/if}
        <div class="row"><button onclick={savePreferences} disabled={busy}>Save preferences</button></div>
      </section>
  {:else if section === "Controller" && info}
      <section class="card">
        <h2>Controller preferences</h2>
        <label><input type="checkbox" checked={followGame} disabled={busy} onchange={(event) => {
          const enabled = event.currentTarget.checked;
          void run(async () => { await invoke("set_follow_game",{enabled}); followGame=enabled; return "Follow game updated."; });
        }} /> Follow game presets</label>
        <label><input type="checkbox" checked={keyboardOutput} disabled={busy || info.platform !== "Windows"} onchange={(event) => {
          const enabled = event.currentTarget.checked;
          void run(async () => {
            const view = await invoke<{settings:Record<string, unknown>}>("get_input");
            await invoke("save_input",{settings:{...view.settings,enabled}});
            keyboardOutput=enabled; return "Keyboard output updated.";
          });
        }} /> Send mapped keyboard input</label>
        {#if info.platform !== "Windows"}<p>Mapped keyboard output is available on Windows.</p>{/if}
        <p>{info.name} {info.version} · {info.platform}</p>
      </section>
  {:else if section === "Updates"}
    <UpdatesPanel />
  {:else if section === "Advanced" && preferences}
    <section class="card">
      <h2>Device troubleshooting</h2>
      <label><input type="checkbox" bind:checked={preferences.developer_mode}/> Developer Mode</label>
      <p>Show Debug Console in the sidebar for live telemetry, input timings and diagnostic exports.</p>
      <div class="row"><button onclick={savePreferences} disabled={busy}>Save preferences</button><button onclick={onRunSetup}>Run setup again</button></div>
    </section>
  {:else if section === "Backups" && backups}
    <section class="card sync">
      <h2>Local backup and transfer</h2>
      <p>Backups include mappings, stalk settings, presets, RGB and the game list. Keep the ZIP backup to move settings to another PC. Older JSON backups can still be imported.</p>
      <p class="path">{privacy.path(backups.root + "\\Backups")}</p>
      <button onclick={() => run(async () => {
        selected = await invoke<string>("create_settings_backup"); return "Created " + selected;
      })} disabled={busy}>Create settings backup</button>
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

<style>
  .page{padding:28px 32px 48px;max-width:1050px}header{margin-bottom:20px}h1{font-size:26px}h2{font-size:17px}
  p{color:var(--kmd-muted);margin:4px 0}
  .sections{display:flex;gap:6px;flex-wrap:wrap;margin-bottom:16px;border-bottom:1px solid var(--kmd-stroke);padding-bottom:8px}
  .sections button{background:transparent;border-color:transparent;padding:8px 13px}
  .sections button[aria-current]{background:var(--kmd-raised);border-color:var(--kmd-stroke);color:var(--kmd-accent)}
  .card{background:var(--kmd-surface);border:1px solid var(--kmd-stroke);border-radius:var(--radius);padding:16px;display:grid;justify-items:start;gap:10px}
  .sync{margin-top:12px}.row,label{display:flex;align-items:center;gap:8px;flex-wrap:wrap}.path{overflow-wrap:anywhere}
  button,input:not([type=checkbox]),select{border-radius:7px;background:var(--kmd-raised);border:1px solid var(--kmd-stroke);color:var(--kmd-text);padding:7px 9px;max-width:100%}
  input{accent-color:var(--kmd-accent)}button:disabled{opacity:.6}.error{color:var(--kmd-warning)}.success{color:var(--kmd-live)}
</style>

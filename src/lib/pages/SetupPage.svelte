<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import AccountMenu from "../components/AccountMenu.svelte";
  import { invoke } from "@tauri-apps/api/core";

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
  const titles = ["Choose Your Mode", "Sign in (Optional)", "Find Connected Devices", "Finish Setup"];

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

  async function next() {
    step += 1;
    if (step === 2 && !devices) await scan();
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
    {:else}
      <p class="step">Setup · {step + 1} of {titles.length}</p>
      <h1>{titles[step]}</h1>
      {#if step === 0}
        <div class="modes">
          <label class="mode selected"><input type="radio" name="mode" value="rig" checked />
            <span><strong>Rig Mode</strong><small>Wheelbase, pedals, lighting and game profiles.</small></span>
          </label>
          <label class="mode unavailable"><input type="radio" name="mode" value="controller" disabled />
            <span><strong>Controller Mode</strong><small>Unavailable in this build.</small></span>
          </label>
        </div>
      {:else if step === 1}
        <p>Link your KimDog website account, or continue offline. You can sign in later from the title bar.</p>
        <div class="account"><AccountMenu /></div>
      {:else if step === 2}
        {#if busy}<p role="status">Scanning for connected USB and serial devices…</p>
        {:else if devices?.length}
          <ul>{#each devices as device (device.id)}<li>{device.name}</li>{/each}</ul>
        {:else if devices}<p>No devices detected. Connect your hardware and scan again, or continue.</p>{/if}
        <button class="scan" disabled={busy} onclick={scan}>Scan Again</button>
      {:else}
        <label class="channel">Update Channel
          <select bind:value={channel} disabled={busy}>
            <option value="early_access">Early Access</option>
            <option value="stable">Stable</option>
          </select>
        </label>
        <p>You can check for releases for this channel in Settings → Updates.</p>
        <p>vJoy is optional. Set up and test pedal output on the Pedals page once KimDog is running.</p>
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
  .card { border-radius: var(--radius-lg); max-width: 580px; width: 100%; padding: 30px; display: grid; gap: 15px; }
  .brand { display: flex; align-items: center; gap: 9px; color: var(--kmd-muted); font-weight: 600; }
  .brand img { width: 32px; height: 32px; }
  p, small { color: var(--kmd-muted); line-height: 1.5; }
  .confirm, .mode, .channel { display: flex; align-items: center; gap: 10px; }
  .confirm { border: 1px solid var(--kmd-stroke); padding: 12px; border-radius: var(--radius-sm); }
  .modes { display: grid; gap: 8px; }
  .mode { padding: 12px; border-radius: var(--radius-sm); border: 1px solid var(--kmd-stroke); }
  .selected { border-color: var(--kmd-accent); background: var(--kmd-accent-subtle); }
  .mode small { display: block; margin-top: 3px; }
  .unavailable { opacity: .6; }
  .step { font-size: 12px; font-weight: 700; color: var(--kmd-accent); margin-bottom: -9px; }
  footer { display: flex; justify-content: space-between; gap: 10px; flex-wrap: wrap; margin-top: 6px; }
  ul { list-style: none; max-height: 175px; overflow: auto; display: grid; gap: 7px; }
  li { padding: 6px 0; border-bottom: 1px solid var(--kmd-stroke); }
  .scan, .account { justify-self: start; }
  .channel { justify-content: space-between; }
  .error { color: var(--kmd-warning); }
</style>

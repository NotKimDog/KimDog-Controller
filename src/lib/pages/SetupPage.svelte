<script lang="ts">
  import { privacy } from "../privacy.svelte";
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
  const titles = ["Choose your mode", "Find connected devices", "Finish setup"];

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
    if (step === 0) {
      step = 1;
      if (!devices) await scan();
    } else { step = 2; }
  }
</script>

<div class="setup">
  <main class="card">
    <div class="brand"><img src="/kimdog.png" alt="" /><span>KimDog Controller</span></div>
    {#if !accepted}
      <h1>Hardware warning</h1>
      <p>Use KimDog Controller at your own risk. The app can change wheelbase settings and control your hardware.</p>
      <p>KimDog Studios is not responsible for bricked devices, damage, loss of warranty, or data loss.</p>
      <label class="confirm"><input type="checkbox" bind:checked={confirmed} /> I understand these risks and accept responsibility for using the app.</label>
      <footer>
        <button disabled={busy} onclick={() => invoke("decline_warning")}>Decline and exit</button>
        <button class="primary" disabled={!confirmed || busy || !!setup.error} onclick={accept}>{busy ? "Saving…" : "Accept and continue"}</button>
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
        {#if busy}<p role="status">Scanning for connected USB and serial devices…</p>
        {:else if devices?.length}
          <ul>{#each devices as device (device.id)}<li>{device.name}</li>{/each}</ul>
        {:else if devices}<p>No devices detected. Connect your hardware and scan again, or continue.</p>{/if}
        <button class="scan" disabled={busy} onclick={scan}>Scan again</button>
      {:else}
        <label class="channel">Update channel
          <select bind:value={channel} disabled={busy}>
            <option value="early_access">Early Access</option>
            <option value="stable">Stable</option>
          </select>
        </label>
        <p>You can check for releases for this channel in Settings & Sync.</p>
        <dl>
          <div><dt>Account</dt><dd>Continue offline. Sign-in is unavailable in this build.</dd></div>
          <div><dt>vJoy</dt><dd>Continue without virtual axes, or configure vJoy pedal output later on the Pedals page on Windows.</dd></div>
        </dl>
      {/if}
      <footer>
        {#if step > 0}
          <button disabled={busy} onclick={() => step -= 1}>Back</button>
        {:else if reviewing}
          <button disabled={busy} onclick={onCancel}>Cancel setup</button>
        {:else}
          <button disabled={busy} onclick={() => invoke("decline_warning")}>Exit setup</button>
        {/if}
        {#if step < 2}
          <button class="primary" disabled={busy} onclick={next}>Continue</button>
        {:else}
          <button class="primary" disabled={busy} onclick={finish}>{busy ? "Starting…" : "Finish setup"}</button>
        {/if}
      </footer>
    {/if}
    {#if error || setup.error}<p class="error" role="alert">{privacy.text(error || setup.error)}</p>{/if}
  </main>
</div>

<style>
  .setup{height:100%;overflow:auto;display:grid;place-items:center;padding:28px;background:var(--kmd-canvas)}
  .card{background:var(--kmd-surface);border:1px solid var(--kmd-stroke);border-radius:14px;max-width:560px;width:100%;padding:28px;display:grid;gap:15px}
  .brand{display:flex;align-items:center;gap:9px;color:var(--kmd-muted);font-weight:600}.brand img{width:32px;height:32px}
  h1{font-size:27px;font-weight:650} p,small,dd{color:var(--kmd-muted);line-height:1.5}
  input{accent-color:var(--kmd-accent)} .confirm,.mode,.channel{display:flex;align-items:center;gap:10px}
  .confirm{border:1px solid var(--kmd-stroke);padding:12px;border-radius:8px}
  .modes{display:grid;gap:8px}.mode{padding:12px;border-radius:8px;border:1px solid var(--kmd-stroke)}.selected{border-color:var(--kmd-accent)}
  .mode small{display:block;margin-top:3px}.unavailable{opacity:.7}.step{font-size:12px;color:var(--kmd-accent);margin-bottom:-9px}
  button,select{padding:8px 12px;border-radius:7px;border:1px solid var(--kmd-stroke);background:var(--kmd-raised);color:var(--kmd-text);font:inherit}
  button:disabled{opacity:.58;cursor:default}.primary{color:var(--kmd-canvas);background:var(--kmd-accent);font-weight:650}
  footer{display:flex;justify-content:space-between;gap:10px;flex-wrap:wrap;margin-top:3px}
  ul{list-style:none;max-height:175px;overflow:auto;display:grid;gap:7px}li{padding:6px 0;border-bottom:1px solid var(--kmd-stroke)}
  .scan{justify-self:start}.channel{justify-content:space-between}dl{display:grid;gap:9px}dd{margin-top:3px}
  .error{color:var(--kmd-warning)}
</style>

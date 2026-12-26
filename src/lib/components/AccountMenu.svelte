<script lang="ts">
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-shell";

  type Profile = { name: string; picture: string | null };
  type Challenge = { userCode: string; verificationUrl: string; interval: number; expiresIn: number };
  type Poll = { status: "pending" | "denied" | "expired" }
    | { status: "slow_down"; interval: number }
    | { status: "approved"; profile: Profile };

  let { onSettings }: { onSettings?: () => void } = $props();
  let expanded = $state(false);
  let dropdown: HTMLDivElement;
  let trigger: HTMLButtonElement;

  function dismissOutside(event: PointerEvent) {
    if (expanded && event.target instanceof Node && !dropdown.contains(event.target)) expanded = false;
  }

  function dismissWithEscape(event: KeyboardEvent) {
    if (expanded && event.key === "Escape") {
      expanded = false;
      trigger.focus();
    }
  }

  function openAccountDialog() {
    expanded = false;
    dialog.showModal();
  }

  let profile = $state<Profile | null>(null);
  let challenge = $state<Challenge | null>(null);
  let message = $state("");
  let busy = $state(false);
  let dialog: HTMLDialogElement;
  let timer: number | undefined;
  let deadline = 0;

  onMount(() => {
    void refresh();
    return () => window.clearTimeout(timer);
  });

  // A saved sign-in that could not be checked, for example while offline.
  let unchecked = $state(false);

  async function refresh() {
    try {
      profile = await invoke<Profile | null>("account_profile");
      if (unchecked) message = "";
      unchecked = false;
    } catch (reason) {
      unchecked = true;
      message = String(reason);
    }
  }

  function retryIfUnchecked() {
    if (unchecked) void refresh();
  }

  function schedulePoll(seconds: number) {
    window.clearTimeout(timer);
    timer = window.setTimeout(poll, seconds * 1000);
  }

  async function poll() {
    const current = challenge;
    if (!current) return;
    if (Date.now() >= deadline) {
      challenge = null;
      message = "The approval code expired. Start sign-in again.";
      return;
    }
    try {
      const result = await invoke<Poll>("poll_account_sign_in");
      if (challenge !== current) return;
      if (result.status === "approved") {
        profile = result.profile;
        challenge = null;
        message = "";
      } else if (result.status === "pending" || result.status === "slow_down") {
        message = "";
        schedulePoll(result.status === "slow_down" ? result.interval : current.interval);
      } else {
        challenge = null;
        message = result.status === "expired" ? "The approval code expired." : "Sign-in was declined.";
      }
    } catch (reason) {
      if (challenge !== current) return;
      message = String(reason);
      schedulePoll(10);
    }
  }

  async function openApproval() {
    if (!challenge) return;
    try { await open(challenge.verificationUrl); }
    catch { message = "Open the KimDog approval page in your browser and enter the code shown here."; }
  }

  async function begin() {
    busy = true;
    message = "";
    try {
      await refresh();
      if (profile) return;
      challenge = await invoke<Challenge>("start_account_sign_in");
      deadline = Date.now() + challenge.expiresIn * 1000;
      schedulePoll(challenge.interval);
      await openApproval();
    } catch (reason) { message = String(reason); }
    finally { busy = false; }
  }

  async function clear() {
    busy = true;
    window.clearTimeout(timer);
    challenge = null;
    message = "";
    try {
      await invoke("sign_out_account");
      profile = null;
    } catch (reason) {
      await refresh();
      message = String(reason);
    } finally { busy = false; }
  }
</script>

<svelte:window onpointerdown={dismissOutside} onkeydown={dismissWithEscape}
  onfocus={retryIfUnchecked} ononline={retryIfUnchecked} />

<div class="account-menu" bind:this={dropdown}>
  <button class="account" bind:this={trigger} onclick={() => { expanded = !expanded; retryIfUnchecked(); }}
    aria-label={profile ? "KimDog account menu" : "KimDog account menu, signed out"}
    aria-controls="title-account-actions" aria-expanded={expanded}>
    {#if profile?.picture}
      <img src={profile.picture} alt="" />
    {:else if profile}
      <span class="avatar-fallback" aria-hidden="true">●</span>
    {/if}
    <span class="account-name">{privacy.text(profile?.name) || "Sign in"}</span>
    <span class="chevron" aria-hidden="true"></span>
  </button>
  <div class="account-actions" id="title-account-actions" hidden={!expanded}>
    {#if onSettings}
      <button onclick={() => { expanded = false; onSettings?.(); }}>Settings</button>
    {/if}
    {#if profile}
      <button disabled={busy} onclick={() => { expanded = false; void clear(); }}>Sign out</button>
      {#if message}<p role="status">{message}</p>{/if}
    {:else}
      <button onclick={openAccountDialog}>{challenge ? "Continue sign-in" : "Sign in"}</button>
    {/if}
  </div>
</div>

<dialog bind:this={dialog} aria-labelledby="account-title">
  <h2 id="account-title">KimDog account</h2>
  {#if profile}
    <p>Signed in as {privacy.text(profile.name)}</p>
    <button onclick={clear} disabled={busy}>Sign out</button>
  {:else if challenge}
    <p>Compare this code with the one shown on the KimDog website before approving.</p>
    <strong class="code">{challenge.userCode}</strong>
    <button onclick={openApproval}>Open approval page</button>
    <button onclick={clear} disabled={busy}>Cancel sign-in</button>
  {:else}
    <p>Use your KimDog website account to link this PC.</p>
    <button onclick={begin} disabled={busy}>{busy ? "Connecting…" : "Sign in with browser"}</button>
    {#if message}<button onclick={clear} disabled={busy}>Clear saved sign-in</button>{/if}
  {/if}
  {#if message}<p role="status">{message}</p>{/if}
  <button onclick={() => dialog.close()}>Close</button>
</dialog>

<style>
  .account { display: flex; gap: .4rem; align-items: center; max-width: 10rem; padding-block: 4px; }
  .account-menu { position: relative; min-width: 0; }
  .account-actions:not([hidden]) { position: absolute; inset-inline-end: 0; top: calc(100% + .35rem); z-index: 20; display: grid; min-width: 11rem; padding: .35rem; gap: .25rem; border: 1px solid var(--kmd-stroke); border-radius: var(--radius-sm); background: var(--kmd-surface); box-shadow: 0 .35rem 1rem #0006; }
  .account-actions button { text-align: start; white-space: nowrap; }
  .account-actions p { font-size: .75rem; max-width: 18rem; }
  .chevron { border: solid currentColor; border-width: 0 1px 1px 0; width: .4rem; height: .4rem; transform: translateY(-.12rem) rotate(45deg); flex-shrink: 0; }
  .account-name { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .avatar-fallback { display: grid; place-items: center; flex: 0 0 1.4rem; height: 1.4rem; border-radius: 50%; color: var(--kmd-muted); background: var(--kmd-navigation); }
  img { border-radius: 50%; width: 1.4rem; height: 1.4rem; }
  dialog { color: var(--kmd-text); background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); max-width: 25rem; padding: 1.2rem; margin: auto; }
  dialog::backdrop { background: #0008; }
  p { margin: .6rem 0; }
  .code { display: block; margin-block: .65rem; letter-spacing: .15em; font-size: 1.3rem; }
</style>

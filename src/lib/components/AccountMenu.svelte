<script lang="ts">
  import Icon from "./Icon.svelte";
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-shell";

  type Profile = { name: string; picture: string | null; email?: string };
  type Challenge = { userCode: string; verificationUrl: string; interval: number; expiresIn: number };
  type Poll = { status: "pending" | "denied" | "expired" }
    | { status: "slow_down"; interval: number }
    | { status: "approved"; profile: Profile };

  // `direct` goes straight to signing in, for the first run.
  let { onSettings, wide = false, direct = false }: { onSettings?: () => void; wide?: boolean; direct?: boolean } = $props();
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

  // Enough to tell accounts apart without showing the address on screen.
  const masked = (email: string) => email.replace(/^(.)[^@]*(?=@)/, "$1***");

  const SITE = "https://kimdog-logistics.com";
  async function visit(path: string) {
    expanded = false;
    try { await open(SITE + path); } catch { /* The browser could not be opened. */ }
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
    catch { message = "Open the KimDog Studios approval page in your browser and enter the code shown here."; }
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
  <button class="account" class:wide-row={wide} class:boxed={direct} class:open={expanded} bind:this={trigger}
    onclick={() => { if (direct && !profile) openAccountDialog(); else expanded = !expanded; retryIfUnchecked(); }}
    title={profile ? "Your KimDog Studios Account" : "Sign in to KimDog Studios"}
    aria-label={profile ? "KimDog Studios Account Menu" : "KimDog Studios Account Menu, Signed Out"}
    aria-controls="account-actions" aria-expanded={expanded}>
    <span class="face">{#if profile?.picture}<img src={profile.picture} alt="" />{:else}<Icon name="user" size={22} />{/if}</span>
    {#if wide}
      <span class="named">
        <strong>{profile ? privacy.text(profile.name) : "Sign In"}</strong>
        <small>{profile ? "KimDog Studios" : "Save Your Setups"}</small>
      </span>
    {/if}
  </button>
  <div class="card" id="account-actions" hidden={!expanded}>
    <div class="who">
      <span class="large">
        {#if profile?.picture}<img src={profile.picture} alt="" />{:else}<Icon name="user" size={30} />{/if}
      </span>
      <div>
        <strong>{profile ? privacy.text(profile.name) : "Not Signed In"}</strong>
        {#if profile?.email && !privacy.enabled}<small>{masked(profile.email)}</small>{/if}
        {#if profile}
          <button class="link" onclick={() => visit("/account")}>Account Center <Icon name="external" size={13} /></button>
        {:else}
          <small>Sign in to save setups and settings.</small>
        {/if}
      </div>
    </div>
    <div class="rows">
      {#if profile}
        <button onclick={() => visit("/controller/setups")}><Icon name="cloud" size={16} />My Setups</button>
      {/if}
      {#if onSettings}
        <button onclick={() => { expanded = false; onSettings?.(); }}><Icon name="settings" size={16} />Settings</button>
      {/if}
    </div>
    {#if message && !challenge}<p role="status">{message}</p>{/if}
    {#if profile}
      <button class="wide" disabled={busy} onclick={() => { expanded = false; void clear(); }}><Icon name="sign-out" size={16} />Sign Out</button>
    {:else}
      <button class="wide primary" onclick={openAccountDialog}>{challenge ? "Continue Sign-in" : "Sign In"}</button>
    {/if}
  </div>
</div>

<dialog bind:this={dialog} aria-labelledby="account-title">
  <h2 id="account-title">KimDog Studios Account</h2>
  {#if profile}
    <p>Signed in as {privacy.text(profile.name)}</p>
    <button onclick={clear} disabled={busy}>Sign Out</button>
  {:else if challenge}
    <p>Compare this code with the one shown on the KimDog Studios website before approving.</p>
    <strong class="code">{challenge.userCode}</strong>
    <button onclick={openApproval}>Open Approval Page</button>
    <button onclick={clear} disabled={busy}>Cancel Sign-in</button>
  {:else}
    <p>Use your KimDog Studios website account to link this PC.</p>
    <button onclick={begin} disabled={busy}>{busy ? "Connecting…" : "Sign in with Browser"}</button>
    {#if message}<button onclick={clear} disabled={busy}>Clear Saved Sign-in</button>{/if}
  {/if}
  {#if message}<p role="status">{message}</p>{/if}
  <button onclick={() => dialog.close()}>Close</button>
</dialog>

<style>
  .account-menu { position: relative; }
  .account { display: flex; align-items: center; justify-content: center; gap: 11px; width: 100%; padding: 0; border: 1px solid transparent; border-radius: 14px; background: transparent; box-shadow: none; color: var(--kmd-muted); text-align: start; }
  .face { display: grid; place-items: center; flex: none; width: 46px; height: 46px; overflow: hidden; border: 2px solid var(--kmd-stroke-hover); border-radius: 50%; background: var(--kmd-raised); }
  .account:hover:not(:disabled) .face, .account.open .face { border-color: var(--kmd-accent-1); box-shadow: 0 0 0 3px color-mix(in srgb, var(--kmd-glow) 25%, transparent); }
  /* A row like the sidebar's others, with a face where they have an icon. */
  .account.wide-row { justify-content: flex-start; gap: 7px; padding: 6px; border: 0; border-radius: 8px; }
  .wide-row .face, .account:not(.wide-row) .face { width: 32px; height: 32px; }
  .wide-row:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-ink) 6%, transparent); }
  .wide-row.open, .wide-row.open:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-glow) 18%, transparent); }
  /* On its own, as in the first run, it needs an edge to look like a button. */
  .account.wide-row.boxed { border: 1px solid var(--kmd-stroke); }
  .named { display: grid; flex: 1; min-width: 0; line-height: 1.35; }
  .named strong { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 13px; color: var(--kmd-text); }
  .named small { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 10.5px; }
  img { width: 100%; height: 100%; object-fit: cover; border-radius: 50%; }
  .card:not([hidden]) { position: absolute; z-index: 60; inset-inline-start: calc(100% + 14px); top: 0; display: grid; gap: 12px; width: 310px; padding: 18px; border: 1px solid var(--kmd-stroke-hover); border-radius: 16px; background: linear-gradient(160deg, color-mix(in srgb, var(--kmd-glow) 28%, transparent), transparent 42%), var(--kmd-surface); box-shadow: var(--kmd-pop-shadow); text-align: start; animation: unfold 0.18s ease-out; }
  .who { display: flex; align-items: center; gap: 14px; }
  .who > div { display: grid; justify-items: start; gap: 4px; min-width: 0; }
  .who strong { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 17px; }
  .who small { color: var(--kmd-muted); font-size: 12px; }
  .large { display: grid; place-items: center; flex: none; width: 64px; height: 64px; border: 2px solid var(--kmd-accent-1); border-radius: 50%; color: var(--kmd-muted); background: var(--kmd-raised); }
  .link { display: inline-flex; align-items: center; gap: 4px; padding: 0; border: 0; background: none; box-shadow: none; color: var(--kmd-accent); font-size: 12.5px; }
  .rows { display: grid; gap: 2px; }
  .rows:empty { display: none; }
  .rows button { display: flex; align-items: center; gap: 10px; padding: 9px 10px; border: 0; border-radius: 10px; background: transparent; box-shadow: none; text-align: start; }
  .rows button:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-ink) 6%, transparent); }
  .wide { display: flex; align-items: center; justify-content: center; gap: 8px; }
  .card p { margin: 0; font-size: 12px; color: var(--kmd-muted); }
  @keyframes unfold { from { opacity: 0; transform: translateX(-8px); } }
  @media (prefers-reduced-motion: reduce) { .card:not([hidden]) { animation: none; } }
  dialog { color: var(--kmd-text); background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); max-width: 25rem; padding: 1.2rem; margin: auto; }
  dialog::backdrop { background: #0008; }
  p { margin: .6rem 0; }
  .code { display: block; margin-block: .65rem; letter-spacing: .15em; font-size: 1.3rem; }
</style>

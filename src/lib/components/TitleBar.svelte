<script lang="ts">
  import AccountMenu from "./AccountMenu.svelte";
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open } from "@tauri-apps/plugin-shell";

  let { info, onSettings, onSearch }: {
    info: { platform: string; version: string } | null; onSettings?: () => void; onSearch?: () => void;
  } = $props();

  const window = getCurrentWindow();
  const repo = "https://github.com/NotKimDog/KimDog-Controller";
  let maximized = $state(false);
  let error = $state("");

  async function refreshState() {
    maximized = await window.isMaximized();
  }

  async function run(action: () => Promise<void>) {
    error = "";
    try { await action(); }
    catch (reason) { error = String(reason); }
  }

  onMount(() => {
    void run(refreshState);
    const subscription = window.onResized(() => void run(refreshState));
    return () => { void subscription.then((unlisten) => unlisten(), () => {}); };
  });
</script>

<header class="title-bar" data-tauri-drag-region>
  <div class="identity" data-tauri-drag-region>
    <img src="/kimdog.png" alt="" data-tauri-drag-region />
    <span data-tauri-drag-region>KimDog Controller</span>
    {#if info}
      <span class="build-info" data-tauri-drag-region>
        {#if info.platform === "Windows"}
          <span class="windows-icon" aria-hidden="true" data-tauri-drag-region></span>
        {:else if info.platform === "Linux"}
          <span class="linux-icon" aria-hidden="true" data-tauri-drag-region>🐧</span>
        {/if}
        <span data-tauri-drag-region>{info.platform} · v{info.version}</span>
      </span>
    {/if}
  </div>
  <div class="drag-space" data-tauri-drag-region></div>
  <div class="tools">
    {#if error}<span class="error" role="alert" title={error}>Window action failed</span>{/if}
    {#if onSearch}
      <button class="repository" title="Search pages and presets (Ctrl+K)" onclick={onSearch}>
        <span>Search</span><kbd>Ctrl K</kbd>
      </button>
    {/if}
    <AccountMenu {onSettings} />
    <button class="repository" aria-label="Open the project on GitHub" title="Open the project on GitHub" onclick={() => run(() => open(repo))}>
      <img src="/github-mark.png" alt="" />
      <span>GitHub</span>
    </button>
  </div>
  <div class="caption" role="group" aria-label="Window controls">
    <button title="Minimize" aria-label="Minimize window" onclick={() => run(() => window.minimize())}>
      <span class="minimize" aria-hidden="true"></span>
    </button>
    <button title={maximized ? "Restore" : "Maximize"} aria-label={maximized ? "Restore window" : "Maximize window"}
      onclick={() => run(async () => { if (await window.isMaximized()) await window.unmaximize(); else await window.maximize(); await refreshState(); })}>
      <span class={maximized ? "restore" : "maximize"} aria-hidden="true"></span>
    </button>
    <button class="close-button" title="Close" aria-label="Close window" onclick={() => run(() => window.close())}>
      <span class="close" aria-hidden="true"></span>
    </button>
  </div>
</header>

<style>
  .title-bar {
    display: flex;
    align-items: stretch;
    min-height: 2.5rem;
    flex-shrink: 0;
    background: var(--kmd-navigation);
    border-bottom: 1px solid var(--kmd-stroke);
    user-select: none;
  }
  .identity, .tools, .caption { display: flex; align-items: center; }
  .identity { gap: .6rem; padding-inline: .9rem; font-size: .85rem; font-weight: 700; letter-spacing: 0.3px; white-space: nowrap; }
  .identity img { width: 1.35rem; height: 1.35rem; object-fit: contain; }
  .build-info {
    display: inline-flex;
    align-items: center;
    gap: .4rem;
    border-inline-start: 1px solid var(--kmd-stroke);
    padding-inline-start: .6rem;
    color: var(--kmd-muted);
    font-size: .75rem;
    font-weight: 500;
  }
  .windows-icon {
    width: .8rem;
    height: .8rem;
    color: #00a4ef;
    background:
      linear-gradient(currentColor, currentColor) top left,
      linear-gradient(currentColor, currentColor) top right,
      linear-gradient(currentColor, currentColor) bottom left,
      linear-gradient(currentColor, currentColor) bottom right;
    background-size: calc(50% - .5px) calc(50% - .5px);
    background-repeat: no-repeat;
  }
  .linux-icon { font-size: .9rem; line-height: 1; }
  .drag-space { flex: 1; min-width: 0; }
  .tools { gap: .45rem; margin-inline-end: .65rem; font-size: .8rem; }
  .repository {
    color: inherit;
    background: var(--kmd-raised);
    border: 1px solid var(--kmd-stroke);
    border-radius: var(--radius-sm);
    min-height: 1.8rem;
    padding-inline: .6rem;
    transition: border-color 0.15s ease, background 0.15s ease;
  }

  .repository { display: inline-flex; align-items: center; gap: .4rem; font-weight: 600; }
  .repository img { width: .95rem; height: .95rem; object-fit: contain; }
  kbd { font: inherit; font-size: .68rem; color: var(--kmd-muted); border: 1px solid var(--kmd-stroke); border-radius: 4px; padding: 0 .3rem; }
  .caption { border-inline-start: 1px solid var(--kmd-stroke); }
  .repository:hover { border-color: var(--kmd-accent); }
  .caption button {
    border: 0;
    border-radius: 0;
    padding: 0;
    color: inherit;
    align-self: stretch;
    width: 2.75rem;
    display: grid;
    place-items: center;
    background: transparent;
    transition: background 0.1s ease, color 0.1s ease;
  }
  .caption button:hover { background: var(--kmd-raised); }
  .caption .close-button:hover { background: #e81123; color: white; }
  button:focus-visible { outline: 2px solid var(--kmd-accent); outline-offset: -2px; }
  .minimize { width: .65rem; border-bottom: 1px solid currentColor; }
  .maximize, .restore { width: .65rem; height: .65rem; border: 1px solid currentColor; }
  .restore { position: relative; width: .55rem; height: .55rem; }
  .restore::before { content: ""; position: absolute; inset: -.22rem -.22rem .1rem .1rem; border-top: 1px solid; border-right: 1px solid; }
  .close { position: relative; width: .75rem; height: .75rem; }
  .close::before, .close::after { content: ""; position: absolute; top: 50%; left: 0; width: 100%; border-top: 1px solid; transform: rotate(45deg); }
  .close::after { transform: rotate(-45deg); }
  .error { color: var(--kmd-warning); }
  @media (max-width: 680px) {
    .identity { flex-wrap: wrap; align-content: center; gap: .2rem .45rem; padding-block: .35rem; }
    .build-info { border: 0; padding-inline-start: 0; }
    .repository span { display: none; }
    .caption button { width: 2rem; }
  }
</style>

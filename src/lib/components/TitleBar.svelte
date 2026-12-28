<script lang="ts">
  import Icon from "./Icon.svelte";
  import NotificationBell from "./NotificationBell.svelte";
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open } from "@tauri-apps/plugin-shell";

  let { info, page, onNavigate, onSearch }: {
    info: { platform: string; version: string } | null; page?: string; onNavigate?: (page: string) => void; onSearch?: () => void;
  } = $props();

  const window = getCurrentWindow();
  const repo = "https://github.com/NotKimDog/KimDog-Controller";
  const support = "https://kimdog-logistics.com/support";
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
    <span class="wordmark" data-tauri-drag-region>
      <strong data-tauri-drag-region>KIMDOG</strong>
      <small data-tauri-drag-region>CONTROLLER</small>
    </span>
    {#if info}<span class="version" title="{info.platform} · v{info.version}" data-tauri-drag-region>v{info.version}</span>{/if}
    {#if page}<span class="crumb" data-tauri-drag-region>{page}</span>{/if}
  </div>
  <div class="middle" data-tauri-drag-region>
    {#if onSearch}
      <button class="search" title="Search Pages and Presets (Ctrl+K)" onclick={onSearch}>
        <Icon name="search" size={15} /><span>Search pages and presets</span><kbd>Ctrl K</kbd>
      </button>
    {/if}
  </div>
  <div class="end" data-tauri-drag-region>
  <div class="tools">
    {#if error}<span class="error" role="alert" title={error}>Window action failed</span>{/if}
    <NotificationBell {onNavigate} />
    <button class="tool" aria-label="Help on the KimDog Studios Website" title="Help and Support"
      onclick={() => run(() => open(support))}><Icon name="help" /></button>
    <button class="tool" aria-label="Open the Project on GitHub" title="Open the Project on GitHub"
      onclick={() => run(() => open(repo))}><img src="/github-mark.png" alt="" /></button>
  </div>
  <div class="caption" role="group" aria-label="Window Controls">
    <button title="Minimize" aria-label="Minimize Window" onclick={() => run(() => window.minimize())}>
      <span class="minimize" aria-hidden="true"></span>
    </button>
    <button title={maximized ? "Restore" : "Maximize"} aria-label={maximized ? "Restore Window" : "Maximize Window"}
      onclick={() => run(async () => { if (await window.isMaximized()) await window.unmaximize(); else await window.maximize(); await refreshState(); })}>
      <span class={maximized ? "restore" : "maximize"} aria-hidden="true"></span>
    </button>
    <button class="close-button" title="Close" aria-label="Close Window" onclick={() => run(() => window.close())}>
      <span class="close" aria-hidden="true"></span>
    </button>
  </div>
  </div>
</header>

<style>
  .title-bar { position: relative; z-index: 30; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 30rem) minmax(0, 1fr); align-items: stretch; height: 3.25rem; flex-shrink: 0; background: linear-gradient(90deg, color-mix(in srgb, var(--kmd-glow) 22%, transparent), transparent 34%), var(--kmd-navigation); user-select: none; }
  .title-bar::after { content: ""; position: absolute; inset: auto 0 0; height: 1px; background: linear-gradient(90deg, var(--kmd-accent-1), var(--kmd-stroke) 30%); }
  .identity, .middle, .end, .tools, .caption { display: flex; align-items: center; }
  .middle { justify-content: center; padding-inline: .5rem; }
  .end { justify-content: flex-end; align-items: stretch; }
  .crumb { display: flex; align-items: center; gap: .8rem; min-width: 0; overflow: hidden; margin-inline-start: .35rem; font-size: .85rem; font-weight: 700; text-overflow: ellipsis; }
  .crumb::before { content: ""; width: 1px; height: 1.2rem; background: var(--kmd-stroke-hover); }
  .identity { gap: .7rem; padding-inline: 1.15rem .9rem; white-space: nowrap; }
  .identity img { width: 2rem; height: 2rem; object-fit: contain; filter: drop-shadow(0 0 10px color-mix(in srgb, var(--kmd-glow) 65%, transparent)); }
  .wordmark { display: grid; line-height: 1; }
  .wordmark strong { font-size: 1.05rem; font-weight: 900; letter-spacing: .14em; }
  .wordmark small { margin-top: 3px; font-size: .52rem; font-weight: 700; letter-spacing: .5em; color: var(--kmd-accent); }
  .version { margin-inline-start: .5rem; padding: 2px 9px; border: 1px solid color-mix(in srgb, var(--kmd-glow) 35%, transparent); border-radius: 99px; background: color-mix(in srgb, var(--kmd-glow) 10%, transparent); color: var(--kmd-muted); font-size: .7rem; font-weight: 600; }
  .tools { gap: .3rem; margin-inline-end: .7rem; font-size: .8rem; }
  .search { display: flex; align-items: center; gap: .6rem; width: 100%; height: 34px; padding-inline: .8rem .5rem; border: 1px solid var(--kmd-stroke); border-radius: 99px; background: var(--kmd-raised); box-shadow: none; color: var(--kmd-muted); font-weight: 500; }
  .search span { flex: 1; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; text-align: start; }
  .search:hover:not(:disabled) { border-color: var(--kmd-accent); color: var(--kmd-text); }
  .tool { display: grid; place-items: center; width: 36px; height: 36px; padding: 0; border: 1px solid transparent; border-radius: 10px; background: transparent; box-shadow: none; color: var(--kmd-muted); }
  .tool:hover:not(:disabled) { background: color-mix(in srgb, var(--kmd-glow) 16%, transparent); border-color: transparent; color: var(--kmd-text); }
  .tool img { width: 1.05rem; height: 1.05rem; object-fit: contain; }
  kbd { font: inherit; font-size: .65rem; border: 1px solid var(--kmd-stroke); border-radius: 99px; padding: 1px .45rem; }
  .caption { border-inline-start: 1px solid var(--kmd-stroke); }
  .caption button {
    border: 0;
    border-radius: 0;
    padding: 0;
    color: inherit;
    align-self: stretch;
    width: 3.1rem;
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
  @media (max-width: 1000px) { .crumb, .version { display: none; } }
  @media (max-width: 760px) {
    .title-bar { grid-template-columns: auto minmax(0, 1fr) auto; }
    .wordmark, .search span, .search kbd { display: none; }
    .search { width: auto; padding-inline: .6rem; }
    .caption button { width: 2.2rem; }
  }
</style>

<script lang="ts">
  import { repeat } from "../ui.svelte";
  // A choice of lighting animations, each one playing before it is picked.
  import { onDestroy, tick, type Snippet } from "svelte";
  import Star from "./Star.svelte";
  import { isFavourite, ordered } from "../favourites.svelte";

  type Choice = string | number;
  let { label, title = label, value, items, shape = "bar", frame, onPick, settings, below, onShow, note }: {
    label: string;
    title?: string;
    value: Choice;
    items: { value: Choice; name: string; description: string; random?: boolean }[];
    shape?: "bar" | "caps";
    /** The lights for one choice, this many seconds into its animation. */
    frame: (value: Choice, seconds: number) => Promise<number[][]>;
    onPick: (value: Choice) => void;
    /** Controls for the choice on show. */
    settings?: Snippet<[Choice]>;
    /** A second row of lights shown under the first, such as the buttons. */
    below?: (value: Choice, seconds: number) => Promise<number[][]>;
    /** Sends each frame drawn here to the hardware, without picking anything. */
    onShow?: (pixels: number[][], under: number[][]) => Promise<unknown>;
    note?: string;
  } = $props();

  let second = $state<number[][]>([]);
  let problem = $state("");

  // A click starts the animation from the top.
  function play(next: Choice) {
    looking = next;
    started = performance.now();
    problem = "";
  }

  let search = $state("");
  let filter = $state<"all" | "favourites" | "random">("all");
  const list_ = $derived(`lighting:${title}`);

  let dialog: HTMLDialogElement;
  let list = $state<HTMLElement>();
  let looking = $state<Choice | null>(null);
  let pixels = $state<number[][]>([]);
  let timer: (() => void) | undefined;
  let started = 0;
  let busy = false;

  const matching = $derived(ordered(list_, items.filter((item) =>
    `${item.name} ${item.description}`.toLowerCase().includes(search.trim().toLowerCase()) &&
    (filter === "all" || (filter === "random" ? item.random : isFavourite(list_, item.name)))), (item) => item.name));

  const current = $derived(items.find((item) => item.value === value));
  const shown = $derived(items.find((item) => item.value === looking) ?? current);

  function stop() {
    timer?.();
    timer = undefined;
    looking = null;
    pixels = [];
    second = [];
    problem = "";
  }
  onDestroy(stop);

  function preview(next: Choice) {
    if (looking === next) return;
    looking = next;
    started = performance.now();
    problem = "";
  }

  async function draw() {
    if (busy || looking === null) return;
    busy = true;
    const choice = looking;
    try {
      const seconds = (performance.now() - started) / 1000;
      const [next, under] = await Promise.all([frame(choice, seconds), below?.(choice, seconds) ?? []]);
      if (looking !== choice) return;
      pixels = next;
      second = under;
      try { await onShow?.(next, under); problem = ""; }
      catch (reason) { problem = String(reason); }
    } catch {
      pixels = [];
      second = [];
    } finally {
      busy = false;
    }
  }

  async function show() {
    search = "";
    filter = "all";
    play(value);
    dialog.showModal();
    timer = repeat(draw, 40);
    await tick();
    list?.querySelector<HTMLButtonElement>("[aria-pressed=true]")?.focus();
  }

  function pick(next: Choice) {
    onPick(next);
    dialog.close();
  }
</script>

<button class="current" aria-haspopup="dialog" aria-label={`${label}: ${current?.name ?? value}. Change`} onclick={show}>
  <span><strong>{current?.name ?? value}</strong>{#if current?.description}<small>{current.description}</small>{/if}</span>
  <em class="change">Change</em>
</button>

<dialog bind:this={dialog} aria-label={title} onclose={stop}>
  <header>
    <h2>{title}</h2>
    <button onclick={() => dialog.close()}>Close</button>
  </header>
  <div class="body">
    <nav>
      <input type="search" placeholder="Search Animations" aria-label="Search Animations" bind:value={search}
        onkeydown={(event) => { if (event.key === "Enter" && matching.length) preview(matching[0].value); }} />
      <div class="filters" role="group" aria-label="Show">
        <button aria-pressed={filter === "all"} onclick={() => filter = "all"}>All {items.length}</button>
        <button aria-pressed={filter === "favourites"} onclick={() => filter = "favourites"}>★ Favourites</button>
        {#if items.some((item) => item.random)}
          <button aria-pressed={filter === "random"} onclick={() => filter = "random"}>Random Colours</button>
        {/if}
      </div>
    <ul bind:this={list}>
      {#each matching as item (item.value)}
        <li>
          <span class="corner"><Star list={list_} name={item.name} /></span>
          <button class:looking={looking === item.value} aria-pressed={looking === item.value}
            onclick={() => play(item.value)} onfocus={() => preview(item.value)} ondblclick={() => pick(item.value)}>
            <strong>{item.name}{#if item.value === value}<em>In use</em>{/if}</strong>
            <span>{item.description}</span>
          </button>
        </li>
      {:else}
        <li class="none">{filter === "favourites" && !search ? "No favourites yet. Press a star to add one." : "Nothing matches."}</li>
      {/each}
    </ul>
    </nav>
    <section>
      <div class="screen" class:caps={shape === "caps"} aria-label="Live Preview">
        {#each pixels as pixel}<i style:--led={`rgb(${pixel.join(",")})`}></i>{/each}
      </div>
      {#if second.length}
        <div class="screen under" aria-label="Button Preview">
          {#each second as pixel}<i style:--led={`rgb(${pixel.join(",")})`}></i>{/each}
        </div>
      {/if}
      {#if problem}<p role="status">{problem}</p>{:else if note}<p>{note}</p>{/if}
      {#if shown}
        <h3>{shown.name}</h3>
        <p>{shown.description}</p>
        <button class="primary" disabled={shown.value === value} onclick={() => pick(shown.value)}>
          {shown.value === value ? "In Use" : "Use This"}
        </button>
        {#if settings}<div class="settings">{@render settings(shown.value)}</div>{/if}
      {/if}
    </section>
  </div>
</dialog>

<style>
  .current { display: flex; align-self: stretch; align-items: center; justify-content: space-between; gap: 14px; width: 100%; padding: 14px 16px; text-align: start; border: 1px solid color-mix(in srgb, var(--kmd-glow) 40%, transparent); background: color-mix(in srgb, var(--kmd-glow) 10%, transparent); }
  .current > span { display: grid; gap: 4px; min-width: 0; }
  .current strong { font-size: 18px; }
  .current small { color: var(--kmd-muted); font-size: 12px; font-weight: 400; white-space: normal; }
  .current .change { flex: none; background: var(--ember); color: var(--kmd-accent-ink); padding: 4px 12px; font-size: 11.5px; }
  dialog { width: min(980px, calc(100vw - 40px)); max-height: calc(100vh - 80px); padding: 0; margin: auto; color: var(--kmd-text); background: var(--panel); border: 1px solid var(--kmd-stroke); border-radius: 14px; }
  dialog[open] { display: flex; flex-direction: column; animation: open 0.22s cubic-bezier(0.2, 0.7, 0.2, 1); }
  dialog::backdrop { background: #000b; }
  @keyframes open { from { opacity: 0; transform: translateY(12px) scale(0.98); } }
  header { display: flex; justify-content: space-between; align-items: center; padding: 16px 20px; border-bottom: 1px solid var(--kmd-stroke); }
  h2 { font-size: 17px; }
  .body { display: grid; grid-template-columns: 320px minmax(0, 1fr); min-height: 0; height: min(640px, calc(100vh - 170px)); }
  nav { display: flex; flex-direction: column; gap: 8px; min-height: 0; padding: 10px 0 0; border-right: 1px solid var(--kmd-stroke); }
  nav input { margin: 0 10px; }
  .filters { display: flex; flex-wrap: wrap; gap: 4px; padding: 0 10px; }
  .filters button { padding: 4px 10px; font-size: 11.5px; border-radius: 99px; background: transparent; box-shadow: none; color: var(--kmd-muted); }
  .filters button[aria-pressed="true"] { background: var(--ember); border-color: transparent; color: var(--kmd-accent-ink); }
  ul { flex: 1; min-height: 0; list-style: none; margin: 0; padding: 4px 8px 8px; overflow-y: auto; }
  li { position: relative; }
  .none { padding: 14px; font-size: 12.5px; color: var(--kmd-muted); }
  li > button { display: grid; gap: 3px; width: 100%; padding: 10px 38px 10px 12px; text-align: start; background: transparent; border: 1px solid transparent; box-shadow: none; border-radius: 10px; }
  li > button.looking { background: color-mix(in srgb, var(--kmd-glow) 16%, transparent); border-color: var(--kmd-accent); }
  .corner { position: absolute; z-index: 1; top: 8px; right: 6px; }
  .settings { align-self: stretch; display: grid; gap: 12px; margin-top: 6px; padding-top: 14px; border-top: 1px solid var(--kmd-stroke); }
  .settings :global(label) { display: flex; align-items: center; justify-content: space-between; gap: 14px; font-size: 13.5px; }
  .settings :global(input[type="range"]) { width: min(280px, 60%); margin-inline-start: auto; }
  li strong { display: flex; align-items: center; justify-content: space-between; gap: 8px; font-size: 13.5px; }
  li span { font-size: 12px; font-weight: 400; color: var(--kmd-muted); white-space: normal; }
  em { font-style: normal; font-size: 10.5px; padding: 1px 8px; border-radius: 99px; background: var(--kmd-live-subtle); color: var(--kmd-live); }
  section { display: flex; flex-direction: column; align-items: flex-start; gap: 12px; padding: 22px; overflow-y: auto; }
  .screen { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); align-items: center; gap: 10px; align-self: stretch; min-height: 200px; padding: 24px; border-radius: 14px; background: #040508; box-shadow: inset 0 0 0 1px var(--kmd-stroke); margin-bottom: 6px; }
  .screen i { justify-self: center; width: 100%; max-width: 40px; height: 26px; border-radius: 8px; background: var(--led); box-shadow: 0 0 22px -2px var(--led); }
  .screen.under { min-height: 0; padding: 18px 24px; gap: 6px; }
  .screen.under i { height: 20px; }
  .screen.caps { grid-auto-flow: row; grid-template-columns: repeat(7, minmax(0, 1fr)); }
  .screen.caps i { width: 44px; height: 44px; max-width: 100%; border-radius: 50%; border: 3px solid #05060a; }
  p { color: var(--kmd-muted); }
  @media (max-width: 800px) { .body { grid-template-columns: minmax(0, 1fr); height: auto; overflow-y: auto; } ul { max-height: 260px; } }
</style>

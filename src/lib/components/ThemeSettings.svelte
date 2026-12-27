<script lang="ts">
  // Choosing a theme, and making your own.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { ACCENTS, DEFAULT_ACCENT, FONTS, THEMES, WEIGHTS, applyAppearance, contrast, previewTheme, setThemes, type CustomTheme } from "../appearance";

  let { theme, accent, weight, font, onSet }: {
    theme: string; accent: string; weight: string; font: string;
    onSet: (key: "theme" | "accent" | "text_weight" | "font", value: string) => Promise<void>;
  } = $props();

  const COLOURS: [keyof CustomTheme, string][] = [
    ["background", "Background"], ["sidebar", "Sidebar and Title Bar"], ["cards", "Cards"],
    ["text", "Text"], ["muted", "Quieter Text"], ["accent", "Accent"],
  ];

  let mine = $state<CustomTheme[]>([]);
  let draft = $state<CustomTheme | null>(null);
  let account = $state("");
  let error = $state("");
  const own = $derived(theme.startsWith("custom:"));
  const hard = $derived(!!draft && (contrast(draft.text, draft.cards) < 4 || contrast(draft.text, draft.background) < 4));

  onMount(() => {
    void invoke<CustomTheme[]>("get_themes").then((themes) => { mine = themes; setThemes(themes); }).catch((reason) => error = String(reason));
    void invoke<{ name: string } | null>("account_profile").then((profile) => account = profile?.name ?? "").catch(() => {});
    // Leaving with the maker open puts the chosen look back.
    return () => previewTheme(null);
  });

  function make() {
    draft = {
      id: crypto.randomUUID(), name: "My Theme", author: account || localStorage.getItem("presetAuthor") || "",
      background: "#07080b", sidebar: "#0a0b10", cards: "#151823", text: "#ffffff", muted: "#929bb0",
      accent: accent || DEFAULT_ACCENT, radius: 18,
    };
  }

  $effect(() => { if (draft) previewTheme($state.snapshot(draft)); });

  function close() {
    draft = null;
    previewTheme(null);
  }

  async function store(next: CustomTheme[]) {
    error = "";
    try {
      await invoke("save_themes", { themes: next });
      mine = next;
      setThemes(next);
      return true;
    } catch (reason) { error = String(reason); return false; }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!draft) return;
    const made = { ...$state.snapshot(draft), name: draft.name.trim(), author: draft.author.trim() };
    const others = mine.filter((item) => item.id !== made.id);
    if (!await store([...others, made])) return;
    draft = null;
    previewTheme(null);
    await onSet("theme", `custom:${made.id}`);
    applyAppearance(`custom:${made.id}`, accent, weight, font);
  }

  async function remove(item: CustomTheme) {
    if (!window.confirm(`Delete the theme "${item.name}"?`)) return;
    if (await store(mine.filter((other) => other.id !== item.id)) && theme === `custom:${item.id}`) await onSet("theme", "dark");
  }
</script>

<section class="card">
  <h2>Theme</h2>
  <p>Saved on this PC and with your account.</p>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <ul class="themes">
    {#each THEMES as [id, title, hint] (id)}
      <li class:on={theme === id}>
        <button type="button" aria-pressed={theme === id} onclick={() => { close(); void onSet("theme", id); }}>
          <i class="preview {id}" aria-hidden="true"></i><b>{title}</b><small>{hint}</small><em>by KimDog Studios</em>
        </button>
      </li>
    {/each}
    {#each mine as item (item.id)}
      <li class:on={theme === `custom:${item.id}`}>
        <button type="button" aria-pressed={theme === `custom:${item.id}`} onclick={() => { close(); void onSet("theme", `custom:${item.id}`); }}>
          <i class="preview" aria-hidden="true" style:background={`linear-gradient(90deg, ${item.sidebar} 28%, ${item.background} 28% 62%, ${item.cards} 62% 86%, ${item.accent} 86%)`}></i>
          <b>{item.name}</b><em>by {item.author}</em>
        </button>
        <div class="actions">
          <button type="button" onclick={() => draft = { ...item }}>Edit</button>
          <button type="button" onclick={() => remove(item)}>Delete</button>
        </div>
      </li>
    {/each}
    <li><button type="button" class="new" onclick={make}><b>+ Make Your Own</b><small>Every colour, your way</small></button></li>
  </ul>
</section>

{#if draft}
  <form class="card maker" onsubmit={save}>
    <h2>Theme Maker</h2>
    <p>The app changes as you pick, so you see it before you save.</p>
    <div class="fields">
      <label>Theme Name <input required maxlength="40" bind:value={draft.name} /></label>
      <label>Made By <input required maxlength="40" bind:value={draft.author} placeholder="Your Name" /></label>
      {#each COLOURS as [key, title] (key)}
        <label class="colour">{title}<input type="color" bind:value={draft[key]} /></label>
      {/each}
      <label>Corner rounding: {draft.radius}px <input type="range" min="0" max="30" bind:value={draft.radius} /></label>
    </div>
    {#if hard}<p class="warning">The text is hard to read against that background.</p>{/if}
    <div class="actions">
      <button type="button" onclick={close}>Cancel</button>
      <button class="primary" disabled={!draft.name.trim() || !draft.author.trim()}>Save Theme</button>
    </div>
  </form>
{/if}

{#if !own && !draft}
  <section class="card">
    <h2>Accent Colour</h2>
    <p>Buttons, highlights and sliders. Wheel lights are not changed.</p>
    <div class="accents" role="group" aria-label="Accent Colour">
      {#each ACCENTS as [colour, title] (colour)}
        <button type="button" style:--swatch={colour} {title} aria-label={title}
          aria-pressed={(accent || DEFAULT_ACCENT) === colour} onclick={() => void onSet("accent", colour)}></button>
      {/each}
      <label class="pick">Your Own
        <input type="color" value={accent || DEFAULT_ACCENT}
          oninput={(event) => applyAppearance(theme, event.currentTarget.value, weight, font)}
          onchange={(event) => void onSet("accent", event.currentTarget.value)} />
      </label>
    </div>
  </section>
{/if}

<section class="card">
  <h2>Text</h2>
  <p>The font, and how heavy the writing is.</p>
  <div class="fonts" role="group" aria-label="Font">
    {#each FONTS as [id, title, hint] (id)}
      <button type="button" data-sample={id} aria-pressed={(font || "geist") === id} onclick={() => void onSet("font", id)}>
        <b aria-hidden="true">Aa 123</b><span>{title}</span><small>{hint}</small>
      </button>
    {/each}
  </div>
  <div class="weights" role="group" aria-label="Text Weight">
    {#each WEIGHTS as [id, title] (id)}
      <button type="button" aria-pressed={(weight || "normal") === id} onclick={() => void onSet("text_weight", id)}>{title}</button>
    {/each}
  </div>
</section>

<style>
  .fonts { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 8px; }
  .fonts button { display: grid; justify-items: start; gap: 2px; min-width: 190px; padding: 12px 14px; text-align: start; }
  .fonts button[aria-pressed="true"] { border-color: var(--kmd-accent); box-shadow: inset 0 0 0 1px var(--kmd-accent); }
  .fonts small { color: var(--kmd-muted); font-size: 11.5px; }
  /* Each card is written in its own font, whichever is in use. */
  .fonts b { font-size: 22px; }
  .fonts [data-sample="geist"] :is(b, span) { font-family: "Geist", sans-serif; }
  .fonts [data-sample="mono"] :is(b, span) { font-family: "Geist Mono", monospace; }
  .fonts [data-sample="system"] :is(b, span) { font-family: "Segoe UI", system-ui, sans-serif; }
  p, small { color: var(--kmd-muted); font-size: 12.5px; }
  p { margin: 2px 0 12px; }
  .themes { list-style: none; display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 10px; }
  li { display: grid; gap: 6px; align-content: start; }
  li > button { display: grid; justify-items: start; align-content: start; gap: 4px; height: 100%; padding: 10px; text-align: start; }
  li.on > button { border-color: var(--kmd-accent); box-shadow: 0 0 0 2px var(--kmd-accent-subtle); }
  em { font-size: 11px; font-style: normal; color: var(--kmd-accent); }
  .new { justify-items: center; align-content: center; min-height: 120px; border-style: dashed; text-align: center; }
  .preview { width: 100%; height: 54px; border-radius: 8px; border: 1px solid var(--kmd-stroke); }
  .preview.dark { background: linear-gradient(90deg, #0a0b10 28%, #171a24 28%); }
  .preview.light { background: linear-gradient(90deg, #dfe2ec 28%, #ffffff 28%); }
  .preview.oled { background: #000000; }
  .preview.system { background: linear-gradient(115deg, #171a24 50%, #ffffff 50%); }
  .fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 12px; margin-bottom: 12px; }
  label { display: grid; gap: 6px; font-size: 13px; }
  .colour, .pick { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  input[type="color"] { width: 54px; height: 32px; padding: 2px; }
  .actions { display: flex; justify-content: flex-end; gap: 6px; }
  .actions button { font-size: 12px; }
  .accents, .weights { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .accents button { width: 34px; height: 34px; padding: 0; border-radius: 50%; background: var(--swatch); }
  .accents button:hover:not(:disabled) { background: var(--swatch); }
  .accents button[aria-pressed="true"] { outline: 2px solid var(--kmd-text); outline-offset: 2px; }
  .weights button[aria-pressed="true"] { border-color: var(--kmd-accent); box-shadow: 0 0 0 2px var(--kmd-accent-subtle); }
  .warning, .error { color: var(--kmd-warning); }
</style>

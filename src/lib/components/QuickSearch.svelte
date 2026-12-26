<script lang="ts">
  // Ctrl+K: jump to any page or switch preset without hunting for it.
  import { tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { ordered } from "../favourites.svelte";

  type Page = { id: string; label: string };
  type Preset = { id: string; name: string };
  type Result = { key: string; label: string; hint: string; run: () => void | Promise<void> };
  let { pages, onNavigate }: { pages: Page[]; onNavigate: (id: string) => void } = $props();

  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let list: HTMLUListElement;
  let query = $state("");
  let presets = $state<Preset[]>([]);
  let active = $state("");
  let index = $state(0);
  let error = $state("");

  const results = $derived.by(() => {
    const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const all: Result[] = [
      ...pages.map((page) => ({ key: `page:${page.id}`, label: page.label, hint: "Page", run: () => onNavigate(page.id) })),
      ...ordered("presets", presets, (preset) => preset.name).map((preset) => ({
        key: `preset:${preset.id}`, label: preset.name,
        hint: preset.id === active ? "Preset · in use" : "Use preset",
        run: async () => { await invoke("set_active_profile", { profileId: preset.id }); },
      })),
    ];
    return all.filter((result) => words.every((word) => `${result.label} ${result.hint}`.toLowerCase().includes(word)));
  });

  export async function open() {
    if (dialog.open || document.querySelector("dialog[open]")) return;
    query = ""; index = 0; error = "";
    dialog.showModal();
    input.focus();
    try {
      const found = await invoke<{ profiles: Preset[]; effective_profile: string }>("get_presets");
      presets = found.profiles;
      active = found.effective_profile;
    } catch { presets = []; }
  }

  async function choose(result: Result | undefined) {
    if (!result) return;
    try {
      await result.run();
      dialog.close();
    } catch (reason) { error = String(reason); }
  }

  async function keys(event: KeyboardEvent) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      index = results.length ? (index + step + results.length) % results.length : 0;
      await tick();
      list.querySelector(".on")?.scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter") {
      event.preventDefault();
      await choose(results[index]);
    }
  }
</script>

<dialog bind:this={dialog} aria-label="Quick search" onclick={(event) => { if (event.target === dialog) dialog.close(); }}>
  <input bind:this={input} type="search" bind:value={query} oninput={() => (index = 0)} onkeydown={keys}
    placeholder="Search pages and presets…" aria-label="Search pages and presets" />
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <ul bind:this={list}>
    {#each results as result, at (result.key)}
      <li><button type="button" class:on={at === index} onclick={() => choose(result)} onpointermove={() => (index = at)}>
        <span>{result.label}</span><small>{result.hint}</small>
      </button></li>
    {:else}<li class="none">Nothing matches “{query}”.</li>{/each}
  </ul>
  <p class="help">↑ ↓ to move · Enter to open · Esc to close · Ctrl+1–9 jumps along the sidebar</p>
</dialog>

<style>
  dialog { width: min(34rem, 92vw); margin: 12vh auto auto; padding: 12px; color: var(--kmd-text); background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); box-shadow: var(--shadow); }
  dialog::backdrop { background: #0008; }
  input { width: 100%; }
  ul { list-style: none; margin: 10px 0 0; padding: 0; max-height: 50vh; overflow-y: auto; display: grid; gap: 2px; }
  li button { width: 100%; display: flex; justify-content: space-between; gap: 12px; text-align: start; background: transparent; border-color: transparent; }
  li button.on { background: var(--kmd-raised); border-color: var(--kmd-accent); }
  small, .none, .help { color: var(--kmd-muted); }
  .none { padding: 10px; }
  .help { font-size: .75rem; margin: 10px 0 0; }
  .error { color: var(--kmd-warning); }
</style>

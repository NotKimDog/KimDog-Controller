<script lang="ts">
  // Shown once after the app has been updated: everything since the version last seen.
  import changelog from "../changelog.json";

  type Entry = { version: string; date: string; notes: string[] };
  let { version }: { version: string } = $props();

  const KEY = "seenVersion";
  const all = changelog as Entry[];
  let closed = $state(false);

  // Version text may carry a stage, such as 0.1.1-ea.
  let current = $derived(version.split("-")[0]);
  let fresh = $derived.by(() => {
    const seen = localStorage.getItem(KEY);
    if (seen === current) return [];
    const from = all.findIndex((entry) => entry.version === current);
    if (from < 0) return [];
    const to = all.findIndex((entry) => entry.version === seen);
    return all.slice(from, to > from ? to : from + 1);
  });

  function close() {
    localStorage.setItem(KEY, current);
    closed = true;
  }
  const open = (dialog: HTMLDialogElement) => dialog.showModal();
</script>

{#if fresh.length && !closed}
  <dialog use:open onclose={close} aria-labelledby="whats-new">
    <h2 id="whats-new">What's new</h2>
    {#each fresh as entry (entry.version)}
      <h3>Version {entry.version} <small>{new Date(entry.date).toLocaleDateString("en-GB")}</small></h3>
      <ul>{#each entry.notes as note (note)}<li>{note}</li>{/each}</ul>
    {/each}
    <button class="primary" onclick={close}>Got it</button>
  </dialog>
{/if}

<style>
  dialog { margin: auto; width: min(560px, 92vw); max-height: 80vh; overflow-y: auto; padding: 26px 28px; border: 1px solid var(--kmd-stroke-hover); border-radius: 18px; background: var(--kmd-surface); color: var(--kmd-text); }
  dialog::backdrop { background: rgba(0, 0, 0, 0.65); }
  h2 { margin: 0 0 6px; }
  h3 { margin: 16px 0 6px; font-size: 14px; color: var(--kmd-accent); }
  h3 small { color: var(--kmd-muted); font-weight: 400; }
  ul { margin: 0 0 14px; padding-left: 18px; line-height: 1.7; }
</style>

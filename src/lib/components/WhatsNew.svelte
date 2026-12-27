<script lang="ts">
  // Shown once after the app has been updated: everything since the version last seen.
  import changelog from "../changelog.json";
  import Icon from "./Icon.svelte";
  import { notify } from "../notifications.svelte";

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

  // A picture for each note, from what it talks about. The first match wins.
  const topics: [RegExp, string][] = [
    [/share|link/i, "share"],
    [/vjoy|driver/i, "plug"],
    [/tray/i, "tray"],
    [/settings/i, "settings"],
    [/telemetry|dashboard/i, "game-telemetry"],
    [/update/i, "refresh"],
    [/button/i, "mapping"],
    [/account|cloud|website/i, "cloud"],
  ];
  const LABEL = /^(New|Improved|Bug Fix): /;
  const icon = (note: string) => topics.find(([pattern]) => pattern.test(note))?.[1] ?? "bolt";
  const day = (date: string) =>
    new Date(date).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });

  function close() {
    localStorage.setItem(KEY, current);
    notify({ id: `updated:${current}`, icon: "bolt", title: `Updated to ${current}`, text: "What changed is listed under Updates", page: "settings" });
    closed = true;
  }
  const open = (dialog: HTMLDialogElement) => dialog.showModal();
</script>

{#if fresh.length && !closed}
  <dialog use:open onclose={close} aria-labelledby="whats-new">
    <header>
      <span class="badge"><Icon name="bolt" size={26} /></span>
      <div>
        <h2 id="whats-new">What's new</h2>
        <p>KimDog Controller has been updated to <strong>{current}</strong></p>
      </div>
    </header>

    <div class="notes">
      {#each fresh as entry (entry.version)}
        <h3>Version {entry.version} <small>{day(entry.date)}</small></h3>
        <ul>
          {#each entry.notes as note, index (note)}
            <li style:animation-delay="{Math.min(index, 10) * 45}ms">
              <span><Icon name={icon(note)} size={17} /></span>
              <p>{#if LABEL.test(note)}<strong>{note.match(LABEL)![0]}</strong>{/if}{note.replace(LABEL, "")}</p>
            </li>
          {/each}
        </ul>
      {/each}
    </div>

    <footer>
      <small>You can read this again in Settings, under Updates.</small>
      <!-- svelte-ignore a11y_autofocus -->
      <button class="primary" autofocus onclick={close}>Got it</button>
    </footer>
  </dialog>
{/if}

<style>
  dialog { margin: auto; width: min(600px, 92vw); max-height: 92vh; padding: 0; overflow: hidden; border: 1px solid var(--kmd-stroke-hover); border-radius: 20px; background: var(--kmd-surface); color: var(--kmd-text); box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6); outline: none; }
  dialog[open] { display: flex; flex-direction: column; animation: rise 0.28s ease-out; }
  dialog::backdrop { background: color-mix(in srgb, var(--kmd-sink) 70%, transparent); }
  header { display: flex; align-items: center; gap: 16px; padding: 18px 28px; border-bottom: 1px solid var(--kmd-stroke-hover); background: linear-gradient(135deg, color-mix(in srgb, var(--kmd-glow) 28%, transparent), transparent 70%); }
  .badge { display: grid; place-items: center; flex: none; width: 52px; height: 52px; border-radius: 16px; background: linear-gradient(135deg, var(--kmd-accent-1), var(--kmd-accent-3)); color: #fff; box-shadow: 0 8px 24px color-mix(in srgb, var(--kmd-glow) 45%, transparent); }
  h2 { margin: 0; font-size: 22px; }
  header p { margin: 4px 0 0; color: var(--kmd-muted); font-size: 13px; }
  header strong { color: var(--kmd-text); }
  .notes { flex: 1; min-height: 0; overflow-y: auto; padding: 6px 28px 14px; }
  h3 { margin: 12px 0 8px; font-size: 11px; letter-spacing: 0.14em; text-transform: uppercase; color: var(--kmd-accent); }
  h3 small { margin-left: 8px; letter-spacing: 0; text-transform: none; color: var(--kmd-muted); font-weight: 400; }
  ul { display: grid; gap: 5px; margin: 0; padding: 0; list-style: none; }
  li { display: flex; align-items: center; gap: 12px; padding: 6px 12px; border: 1px solid color-mix(in srgb, var(--kmd-ink) 6%, transparent); border-radius: 12px; background: color-mix(in srgb, var(--kmd-ink) 3%, transparent); font-size: 13.5px; line-height: 1.5; animation: rise 0.3s ease-out backwards; }
  li span { display: grid; place-items: center; flex: none; width: 32px; height: 32px; border-radius: 10px; background: color-mix(in srgb, var(--kmd-glow) 16%, transparent); color: var(--kmd-accent); }
  li p { margin: 0; }
  footer { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 12px 28px; border-top: 1px solid var(--kmd-stroke-hover); }
  footer small { color: var(--kmd-muted); }
  footer button { min-width: 110px; }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
  @media (prefers-reduced-motion: reduce) { dialog[open], li { animation: none; } }
</style>

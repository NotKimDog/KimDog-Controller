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
    [/shifter/i, "shifter"],
    [/pedal|brake/i, "pedals"],
    [/bluetooth|device manager|wheel base/i, "wheelbase"],
    [/paddle|rim|wheel/i, "steering-wheel"],
    [/about/i, "info"],
    [/share|link/i, "share"],
    [/vjoy|driver/i, "plug"],
    [/tray/i, "tray"],
    [/light|colour|theme/i, "ambient"],
    [/settings/i, "settings"],
    [/telemetry|dashboard/i, "game-telemetry"],
    [/update/i, "refresh"],
    [/button/i, "mapping"],
    [/account|cloud|website/i, "cloud"],
    [/home/i, "overview"],
  ];
  const icon = (note: string) => topics.find(([pattern]) => pattern.test(note))?.[1] ?? "bolt";

  // Notes start with their label. Older ones have none and come last.
  const KINDS = [
    { prefix: "New: ", title: "New", colour: "var(--kmd-accent)" },
    { prefix: "Improved: ", title: "Improved", colour: "#3ea8ff" },
    { prefix: "Bug Fix: ", title: "Bug fixes", colour: "#2fd28a" },
    { prefix: "", title: "Also changed", colour: "var(--kmd-muted)" },
  ];
  const kindOf = (note: string) => KINDS.find((kind) => note.startsWith(kind.prefix))!;
  const grouped = (notes: string[]) => KINDS
    .map((kind) => ({ ...kind, notes: notes.filter((note) => kindOf(note) === kind).map((note) => note.slice(kind.prefix.length)) }))
    .filter((group) => group.notes.length);
  const totals = $derived(grouped(fresh.flatMap((entry) => entry.notes)));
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
      <span class="badge"><Icon name="bolt" size={28} /></span>
      <div>
        <h2 id="whats-new">What's new</h2>
        <p>KimDog Controller has been updated to <strong>{current}</strong></p>
      </div>
      <ul class="totals">
        {#each totals as group (group.title)}
          <li style:--kind={group.colour}><b>{group.notes.length}</b>{group.title}</li>
        {/each}
      </ul>
    </header>

    <div class="notes">
      {#each fresh as entry (entry.version)}
        <h3>Version {entry.version} <small>{day(entry.date)}</small></h3>
        {#each grouped(entry.notes) as group (group.title)}
          <section style:--kind={group.colour}>
            <h4>{group.title}</h4>
            <ul>
              {#each group.notes as note, index (note)}
                <li style:animation-delay="{Math.min(index, 10) * 45}ms">
                  <span><Icon name={icon(note)} size={18} /></span>
                  <p>{note}</p>
                </li>
              {/each}
            </ul>
          </section>
        {/each}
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
  dialog { margin: auto; width: min(680px, 92vw); max-height: min(820px, 92vh); padding: 0; overflow: hidden; border: 1px solid var(--kmd-stroke-hover); border-radius: 22px; background: var(--kmd-surface); color: var(--kmd-text); box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6), 0 0 60px color-mix(in srgb, var(--kmd-glow) 18%, transparent); outline: none; }
  dialog[open] { display: flex; flex-direction: column; animation: rise 0.28s ease-out; }
  dialog::backdrop { background: color-mix(in srgb, var(--kmd-sink) 70%, transparent); }
  header { display: flex; align-items: center; flex-wrap: wrap; gap: 16px; padding: 22px 28px; border-bottom: 1px solid var(--kmd-stroke-hover); background: radial-gradient(120% 160% at 0% 0%, color-mix(in srgb, var(--kmd-glow) 38%, transparent), transparent 62%); }
  .badge { display: grid; place-items: center; flex: none; width: 56px; height: 56px; border-radius: 17px; background: linear-gradient(135deg, var(--kmd-accent-1), var(--kmd-accent-3)); color: #fff; box-shadow: 0 8px 24px color-mix(in srgb, var(--kmd-glow) 45%, transparent); }
  h2 { margin: 0; font-size: 24px; }
  header p { margin: 4px 0 0; color: var(--kmd-muted); font-size: 13px; }
  header strong { color: var(--kmd-text); }
  ul { display: grid; gap: 6px; margin: 0; padding: 0; list-style: none; }
  .totals { display: flex; flex-wrap: wrap; gap: 6px; margin-left: auto; }
  .totals li { display: flex; align-items: center; gap: 6px; padding: 4px 11px; border-radius: 999px; font-size: 12px; color: var(--kind); background: color-mix(in srgb, var(--kind) 14%, transparent); border: 1px solid color-mix(in srgb, var(--kind) 35%, transparent); }
  .notes { flex: 1; min-height: 0; overflow-y: auto; padding: 6px 28px 18px; }
  h3 { margin: 14px 0 4px; font-size: 11px; letter-spacing: 0.14em; text-transform: uppercase; color: var(--kmd-muted); }
  h3 small { margin-left: 8px; letter-spacing: 0; text-transform: none; font-weight: 400; }
  h4 { display: flex; align-items: center; gap: 10px; margin: 14px 0 8px; font-size: 13px; color: var(--kind); }
  h4::after { content: ""; flex: 1; height: 1px; background: linear-gradient(90deg, color-mix(in srgb, var(--kind) 45%, transparent), transparent); }
  section li { display: flex; align-items: center; gap: 13px; padding: 10px 14px; border: 1px solid color-mix(in srgb, var(--kind) 30%, transparent); border-left: 3px solid var(--kind); border-radius: 13px; background: linear-gradient(90deg, color-mix(in srgb, var(--kind) 15%, transparent), color-mix(in srgb, var(--kind) 4%, transparent)); font-size: 13.5px; line-height: 1.55; animation: rise 0.3s ease-out backwards; transition: border-color 0.15s, box-shadow 0.15s; }
  section li:hover { border-color: var(--kind); box-shadow: 0 0 18px color-mix(in srgb, var(--kind) 25%, transparent); }
  section li span { display: grid; place-items: center; flex: none; width: 34px; height: 34px; border-radius: 10px; background: color-mix(in srgb, var(--kind) 22%, transparent); color: var(--kind); }
  li p { margin: 0; }
  footer { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 14px 28px; border-top: 1px solid var(--kmd-stroke-hover); }
  footer small { color: var(--kmd-muted); }
  footer button { min-width: 130px; }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
  @media (prefers-reduced-motion: reduce) { dialog[open], section li { animation: none; } }
</style>

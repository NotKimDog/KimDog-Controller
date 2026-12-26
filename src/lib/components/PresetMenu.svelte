<script lang="ts">
  // A pop-up picker for the presets that fit this base: search, star, delete,
  // see what one would change before using it, and edit its name and games.
  import { invoke } from "@tauri-apps/api/core";
  import { isFavourite, ordered, toggleFavourite } from "../favourites.svelte";
  import { privacy } from "../privacy.svelte";
  import artwork from "../game-artwork.json";
  import Icon from "./Icon.svelte";
  import Star from "./Star.svelte";
  import VerifiedTick from "./VerifiedTick.svelte";

  export type Preset = {
    id: string; name: string; description: string; category: string; automatic_import: boolean; moza: unknown;
    author: string | null; own: boolean; tags: string[];
  };
  let { presets, selected, active, bindings, deleted, busy, deviceId, me, account, onPick, onDelete, onRestore, onRename, onBind }: {
    presets: Preset[]; selected: string; active: string | undefined; deleted: number; busy: boolean; deviceId: string;
    /** Which wheel base preset each game is bound to. */
    bindings: Record<string, string>;
    onBind: (id: string, games: string[]) => Promise<void>;
    /** The signed-in or last used author name. */
    me: string;
    /** The signed-in name only. */
    account: string;
    onPick: (id: string) => void; onDelete: (preset: Preset) => void; onRestore: () => void;
    onRename: (id: string, name: string, author: string) => Promise<void>;
  } = $props();

  type Values = Record<string, number>;
  let dialog: HTMLDialogElement;
  let search = $state("");
  let filter = $state<"all" | "favourites" | "mine">("all");
  let looking = $state("");
  let preview = $state<Values | null>(null);
  let inUse = $state<Values | null>(null);
  let error = $state("");
  let editing = $state(false);
  let games = $state<string[]>([]);
  let gameSearch = $state("");
  let ticked = $state<string[]>([]);
  let newName = $state("");
  let newAuthor = $state("");

  const images: Record<string, { file: string }> = artwork;
  const cdn = "https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/games/";
  // The same matching the backend uses: marks and launcher suffixes ignored.
  const gameKey = (name: string) => name.trim().replace(/\(CM\)$/, "").replace(/[^\p{L}\p{N}]/gu, "").toLowerCase();
  const boundTo = (id: string) => Object.keys(bindings).filter((game) => bindings[game] === id).sort();
  const madeFor = (preset: Preset, game: string) => preset.tags.some((tag) => gameKey(tag) === gameKey(game));
  const holder = (game: string, id: string) =>
    bindings[game] && bindings[game] !== id ? presets.find((preset) => preset.id === bindings[game])?.name : undefined;
  const shownGames = $derived(ordered("games", games.filter((game) => gameKey(game).includes(gameKey(gameSearch))), (game) => game));
  const MOZA = "Moza Racing";
  const BUILT_IN = ["default", "race", "night", "off"];
  // Made here, signed with your name, or an unofficial one named after you.
  const mine = (preset: Preset) => !BUILT_IN.includes(preset.id) && (!preset.automatic_import
    || (!!me && (preset.author === me || (preset.own && !preset.author && preset.name.toLowerCase().includes(me.toLowerCase())))));
  const author = (preset: Preset) => {
    if (BUILT_IN.includes(preset.id)) return "KimDog";
    const named = preset.author ?? (mine(preset) ? me || "You" : preset.own ? "Community" : MOZA);
    return named.toUpperCase() === "MOZA" ? MOZA : named;
  };
  // Typing a name earns no tick: it has to be an official preset, or KimDog signed in.
  const verified = (preset: Preset) => {
    const who = author(preset);
    if (who === MOZA) return !preset.own && preset.automatic_import;
    return who === "KimDog" && (BUILT_IN.includes(preset.id) || (account === "KimDog" && mine(preset)));
  };

  const shown = $derived(ordered("presets", presets.filter((preset) =>
    (filter === "all" || (filter === "mine" ? mine(preset) : isFavourite("presets", preset.name.trim())))
    && `${preset.name} ${author(preset)}`.toLowerCase().includes(search.trim().toLowerCase())), (preset) => preset.name));
  const current = $derived(presets.find((preset) => preset.id === selected));
  const viewed = $derived(presets.find((preset) => preset.id === looking));

  const SUMMARY: [string, string, string, number][] = [
    ["maximumSteeringAngle", "Steering range", "°", 2700],
    ["gameForceFeedbackStrength", "Game force feedback", "%", 100],
    ["maximumTorque", "Torque limit", "%", 100],
    ["gameForceFeedbackFilter", "Smoothing", "%", 100],
    ["maximumSteeringSpeed", "Wheel speed", "%", 200],
    ["mechanicalDamper", "Natural damping", "%", 100],
    ["mechanicalFriction", "Natural friction", "%", 100],
    ["naturalInertiaV2", "Natural inertia", "%", 500],
    ["mechanicalSpringStrength", "Wheel spring", "%", 100],
    ["speedDependentDamping", "Speed damping", "%", 100],
  ];
  const BANDS = [10, 15, 25, 40, 60, 100];
  const line = (values: Values) => ["0,100",
    ...[1, 2, 3, 4].map((n) => `${values[`ffbCurveX${n}`]},${100 - values[`ffbCurveY${n}`]}`),
    `100,${100 - values.ffbCurveY5}`].join(" ");
  const differs = (key: string) => !!inUse && !!preview && looking !== selected && inUse[key] !== preview[key];
  const changes = $derived(preview && inUse && looking !== selected
    ? Object.keys(preview).filter((key) => inUse![key] !== preview![key]).length : 0);

  async function values(profileId: string) {
    return (await invoke<{ values: Values }>("get_wheelbase_settings", { profileId, deviceId })).values;
  }

  async function look(id: string) {
    looking = id; error = ""; editing = false;
    try {
      const found = await values(id);
      if (looking === id) preview = found;
    } catch (reason) { preview = null; error = String(reason); }
  }

  function open() {
    search = "";
    dialog.showModal();
    void look(selected);
    values(selected).then((found) => inUse = found, () => inUse = null);
  }

  function use(id: string) {
    dialog.close();
    onPick(id);
  }

  const shownAuthor = (preset: Preset) => author(preset) === "You" ? "" : author(preset);

  async function startEdit(preset: Preset) {
    newName = preset.name;
    newAuthor = shownAuthor(preset);
    ticked = boundTo(preset.id);
    gameSearch = "";
    editing = true;
    try {
      const config = await invoke<{ games: { name: string }[] }>("get_game_config");
      games = [...new Set(config.games.map((game) => game.name.trim()))];
    } catch (reason) { error = String(reason); }
  }

  function tick(game: string, on: boolean) {
    ticked = on ? [...ticked, game] : ticked.filter((other) => other !== game);
  }

  async function saveEdit(preset: Preset) {
    error = "";
    const id = preset.id;
    const renamed = newName.trim() !== preset.name.trim() || newAuthor.trim() !== shownAuthor(preset);
    const rebound = [...ticked].sort().join("\n") !== boundTo(id).join("\n");
    try {
      if (renamed) await rename(id);
      if (rebound) await onBind(id, $state.snapshot(ticked));
      editing = false;
    } catch (reason) { error = String(reason); }
  }

  async function rename(id: string) {
    const old = presets.find((preset) => preset.id === id)?.name.trim() ?? "";
    const starred = isFavourite("presets", old);
    // Another preset of the same name keeps its own star.
    const shared = presets.some((preset) => preset.id !== id && preset.name.trim() === old);
    const to = newName.trim();
    await onRename(id, newName, newAuthor);
    // Favourites are remembered by name, so the star moves with it.
    if (starred && to !== old) {
      if (!isFavourite("presets", to)) toggleFavourite("presets", to);
      if (!shared) toggleFavourite("presets", old);
    }
  }

  // A deleted preset cannot stay on show.
  $effect(() => {
    if (looking && dialog?.open && !presets.some((preset) => preset.id === looking)) void look(selected);
  });
</script>

{#snippet by(preset: Preset)}
  <span class="by">By {privacy.text(author(preset))}{#if verified(preset)}<VerifiedTick who={privacy.text(author(preset))} />{/if}</span>
{/snippet}

<button class="current" disabled={busy} onclick={open} aria-haspopup="dialog">
  <span><small>Preset</small><b>{current?.name ?? "Choose a preset"}</b></span><span aria-hidden="true">▾</span>
</button>

<dialog bind:this={dialog} aria-label="Wheel base presets">
  <div class="top">
    {#if editing && viewed}<h2>Edit preset <small>{viewed.name}</small></h2>
    {:else}<h2>Presets for this base <small>{shown.length} of {presets.length}</small></h2>{/if}
    <button class="tool" onclick={() => dialog.close()} aria-label="Close">✕</button>
  </div>
  <div class="tools" hidden={editing}>
    <input type="search" placeholder="Search by name or author" aria-label="Search presets" bind:value={search} />
    {#each [["all", "All"], ["favourites", "★ Favourites"], ["mine", "Yours"]] as const as [value, label] (value)}
      <button class="filter" aria-pressed={filter === value} onclick={() => filter = value}>{label}</button>
    {/each}
  </div>

  <div class="body" class:editing>
    <ul hidden={editing}>
      {#each shown as preset (preset.id)}
        <li class:looking={preset.id === looking}>
          <Star list="presets" name={preset.name} />
          <button class="pick" onclick={() => look(preset.id)} ondblclick={() => use(preset.id)}>
            <span class="name">{preset.name}{#if preset.id === active}<em>Active</em>{/if}</span>
            {@render by(preset)}
            {#if boundTo(preset.id).length}<span class="bound" title={boundTo(preset.id).join(", ")}>Follows {boundTo(preset.id).join(", ")}</span>{/if}
          </button>
          {#if !BUILT_IN.includes(preset.id)}
            <button class="tool hover" disabled={busy} aria-label={`Edit ${preset.name}`} title="Name, author and games"
              onclick={() => { void look(preset.id); void startEdit(preset); }}><Icon name="pencil" size={16} /></button>
            <button class="tool hover delete" disabled={busy} aria-label={`Delete ${preset.name}`} title="Delete preset" onclick={() => onDelete(preset)}><Icon name="trash" size={16} /></button>
          {/if}
        </li>
      {:else}
        <li class="none">{filter === "favourites" && !search ? "No favourites yet. Press a star to add one." : "Nothing matches."}</li>
      {/each}
    </ul>

    <section class="preview">
      <div class="scroll">
        {#if error}<p class="error" role="alert">{privacy.text(error)}</p>{/if}
        {#if viewed && preview}
          {#if editing}
            <form id="edit-preset" onsubmit={(event) => { event.preventDefault(); void saveEdit(viewed); }}>
              <div class="pair">
                <label>Name <input required maxlength="128" bind:value={newName} /></label>
                <label>Author <input maxlength="64" bind:value={newAuthor} /></label>
              </div>
              <div>
                <h3>Game binding</h3>
                <p>With Follow game on, the base switches to this preset when a ticked game starts. A game holds one preset.</p>
              </div>
              <input type="search" placeholder="Search games" aria-label="Search games" bind:value={gameSearch} />
              <div class="games">
                {#each shownGames as game (game)}
                  {@const other = holder(game, viewed.id)}
                  <label class="game" class:ticked={ticked.includes(game)} title={other ? `${game}: now on ${other}` : game}>
                    <input type="checkbox" checked={ticked.includes(game)} onchange={(event) => tick(game, event.currentTarget.checked)} />
                    <span class="art" aria-hidden="true">{game[0]}{#if images[game]}<img src={cdn + images[game].file} loading="lazy" decoding="async" referrerpolicy="no-referrer" alt="" onerror={(event) => (event.currentTarget as HTMLImageElement).remove()} />{/if}</span>
                    <span class="title"><b>{game}</b>
                      {#if other}<small class="taken">On {other}</small>{:else if madeFor(viewed, game)}<small>Made for it</small>{/if}
                    </span>
                  </label>
                {:else}<p>No games match.</p>{/each}
              </div>
            </form>
          {:else}
          <div>
            <h3>{viewed.name}</h3>
            {@render by(viewed)}
            {#if viewed.description}<p>{viewed.description}</p>{/if}
            {#if boundTo(viewed.id).length}<p>Bound to {boundTo(viewed.id).join(", ")}</p>{/if}
          </div>

          <div class="charts">
            <figure>
              <svg viewBox="-2 -2 104 104" aria-label="Force feedback curve">
                {#each [0, 25, 50, 75, 100] as at (at)}<path class="grid" d="M{at} 0 V100 M0 {at} H100" />{/each}
                {#if differs("ffbCurveY1") || differs("ffbCurveY2") || differs("ffbCurveY3") || differs("ffbCurveY4")}
                  <polyline class="was" points={line(inUse!)} />
                {/if}
                <polygon points="{line(preview)} 100,100" />
                <polyline points={line(preview)} />
              </svg>
              <figcaption>Force curve</figcaption>
            </figure>
            <figure>
              <div class="bars">
                {#each BANDS as hz, index (hz)}
                  <span title={`${hz} Hz: ${preview[`equalizerGain${index + 1}`]}%`} class:changed={differs(`equalizerGain${index + 1}`)}>
                    <i style:height={`${preview[`equalizerGain${index + 1}`] / 4}%`}></i><small>{hz}</small></span>
                {/each}
              </div>
              <figcaption>Equaliser (Hz)</figcaption>
            </figure>
          </div>

          <dl>
            {#each SUMMARY as [key, label, unit, max] (key)}
              <div class:changed={differs(key)}>
                <dt>{label}</dt>
                <dd>{preview[key]}{unit}{#if differs(key)}<small>was {inUse![key]}{unit}</small>{/if}</dd>
                <i style:width={`${Math.min(100, preview[key] / max * 100)}%`}></i>
              </div>
            {/each}
          </dl>
          {/if}
        {:else}<p>Pick a preset to see what it holds.</p>{/if}
      </div>

      {#if viewed && preview && editing}
        <footer>
          <small>{ticked.length} {ticked.length === 1 ? "game" : "games"} ticked</small>
          <div class="row">
            <button type="button" onclick={() => editing = false}>Cancel</button>
            <button class="primary" form="edit-preset" disabled={busy || !newName.trim()}>Save</button>
          </div>
        </footer>
      {:else if viewed && preview}
        <footer>
          <small>{viewed.id === selected ? "This preset is on the base." : changes ? `${changes} settings would change` : "Same settings as now"}</small>
          <button class="primary" disabled={busy || viewed.id === selected} onclick={() => use(viewed.id)}>{viewed.id === selected ? "In use" : "Use this preset"}</button>
        </footer>
      {/if}
    </section>
  </div>
  {#if deleted && !editing}<button class="restore" disabled={busy} onclick={onRestore}>Restore deleted {MOZA} presets</button>{/if}
</dialog>

<style>
  .current { display: flex; align-items: center; justify-content: space-between; gap: 14px; min-width: 280px; text-align: start; }
  .current span:first-child { display: grid; }
  small { color: var(--kmd-muted); font-size: 11px; font-weight: 400; }
  dialog { margin: auto; width: min(1080px, 94vw); height: min(780px, 90vh); padding: 18px; border: 1px solid var(--kmd-stroke); border-radius: 16px; background: var(--kmd-surface); color: var(--kmd-text); }
  dialog[open] { display: flex; flex-direction: column; gap: 12px; }
  dialog::backdrop { background: #090c16cc; }
  .top, .tools, .row { display: flex; align-items: center; gap: 8px; }
  .top { justify-content: space-between; }
  h2 { font-size: 17px; }
  h3 { font-size: 18px; margin-bottom: 4px; }
  .tools[hidden], ul[hidden] { display: none; }
  .body.editing { grid-template-columns: minmax(0, 1fr); }
  .tools input { flex: 1; min-width: 0; }
  .filter { white-space: nowrap; font-size: 12px; }
  .filter[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 0.85fr) minmax(0, 1.15fr); gap: 14px; }
  ul { list-style: none; margin: 0; padding: 0 4px 0 0; overflow-y: auto; display: grid; gap: 6px; align-content: start; }
  li { display: flex; align-items: center; gap: 2px; padding: 0 6px 0 2px; border: 1px solid var(--kmd-stroke); border-radius: 10px; background: color-mix(in srgb, var(--kmd-ink) 1.8%, transparent); }
  li.looking { border-color: var(--kmd-accent); background: var(--kmd-raised); }
  .pick { flex: 1; min-width: 0; display: grid; justify-items: start; gap: 3px; text-align: start; background: transparent; border: 0; box-shadow: none; padding: 9px 6px; }
  .pick:hover:not(:disabled) { background: transparent; }
  .name { display: flex; align-items: center; gap: 8px; max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  em { font-style: normal; font-size: 10px; font-weight: 700; text-transform: uppercase; color: var(--kmd-live); border: 1px solid currentColor; border-radius: 99px; padding: 0 6px; }
  .by { display: inline-flex; align-items: center; gap: 4px; color: var(--kmd-muted); font-size: 12px; font-weight: 400; }
  .tool { display: grid; place-items: center; flex-shrink: 0; width: 30px; height: 30px; min-width: 0; min-height: 0; padding: 0; background: transparent; border: 1px solid transparent; box-shadow: none; color: var(--kmd-muted); }
  .tool:hover:not(:disabled) { color: var(--kmd-accent); border-color: var(--kmd-stroke); background: var(--kmd-raised); }
  .hover { opacity: 0; }
  li:hover .hover, li.looking .hover, .hover:focus-visible { opacity: 1; }
  .delete:hover:not(:disabled) { color: #ff5470; }
  .none { padding: 12px; color: var(--kmd-muted); font-size: 13px; }
  .preview { display: flex; flex-direction: column; min-height: 0; border: 1px solid var(--kmd-stroke); border-radius: 12px; background: color-mix(in srgb, var(--kmd-sink) 18%, transparent); }
  .scroll { flex: 1; overflow-y: auto; padding: 16px; display: grid; gap: 14px; align-content: start; }
  footer { display: flex; justify-content: space-between; align-items: center; gap: 10px; padding: 12px 16px; border-top: 1px solid var(--kmd-stroke); }
  p { color: var(--kmd-muted); font-size: 13px; margin-top: 6px; }
  .error { color: var(--kmd-warning); }
  .charts { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  figure { margin: 0; display: grid; justify-items: center; align-content: space-between; gap: 6px; padding: 10px; border: 1px solid var(--kmd-stroke); border-radius: 10px; }
  figcaption { font-size: 11px; color: var(--kmd-muted); }
  svg { width: 100%; max-width: 170px; aspect-ratio: 1; }
  .grid { fill: none; stroke: color-mix(in srgb, var(--kmd-ink) 7%, transparent); stroke-width: 0.8; }
  polygon { fill: color-mix(in srgb, var(--kmd-glow) 16%, transparent); }
  polyline { fill: none; stroke: var(--kmd-accent); stroke-width: 2.5; }
  .was { stroke: var(--kmd-muted); stroke-width: 1.5; stroke-dasharray: 4 3; }
  .bars { display: flex; gap: 8px; height: 170px; align-self: stretch; justify-content: center; }
  .bars span { display: flex; flex-direction: column; justify-content: end; align-items: center; gap: 4px; width: 22px; }
  .bars i { display: block; width: 12px; min-height: 2px; border-radius: 4px; background: var(--ember); }
  .bars .changed small { color: var(--kmd-warning); }
  dl { margin: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  dl div { position: relative; display: grid; gap: 2px; padding: 8px 10px 12px; border: 1px solid var(--kmd-stroke); border-radius: 8px; overflow: hidden; }
  dl div.changed { border-color: var(--kmd-warning); }
  dt { color: var(--kmd-muted); font-size: 11px; }
  dd { margin: 0; display: flex; justify-content: space-between; align-items: baseline; font-size: 16px; font-weight: 700; font-family: var(--font-numeric); }
  dl i { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--ember); }
  form { display: grid; gap: 8px; }
  form label { display: grid; gap: 4px; font-size: 12px; }
  .restore { font-size: 12px; align-self: start; }
  .bound { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--kmd-accent); font-size: 11px; font-weight: 400; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .games { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 10px; }
  form .game { display: flex; align-items: center; gap: 12px; min-width: 0; min-height: 68px; padding: 10px 12px; border: 1px solid var(--kmd-stroke); border-radius: 8px; cursor: pointer; }
  form .game.ticked { border-color: var(--kmd-accent); background: var(--kmd-raised); }
  .game input { flex-shrink: 0; }
  .art { position: relative; display: grid; place-items: center; flex-shrink: 0; width: 46px; height: 46px; overflow: hidden; border-radius: 6px; background: var(--kmd-raised); color: var(--kmd-muted); }
  .art img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .title { display: grid; gap: 2px; min-width: 0; }
  .title b { font-size: 13px; font-weight: 500; line-height: 1.3; overflow-wrap: anywhere; }
  .taken { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; }
  .taken { color: var(--kmd-warning); }
  @media (max-width: 760px) { .body { grid-template-columns: 1fr; } .charts { grid-template-columns: 1fr; } }
</style>

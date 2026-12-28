<script lang="ts">
  import Star from "../components/Star.svelte";
  import { ordered } from "../favourites.svelte";
  import Spinner from "../components/Spinner.svelte";
  import { privacy } from "../privacy.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Category = "wheelbase" | "steering_wheel" | "pedals" | "lighting" | "meter" | "farming_control_panel" | "vibration_module";
  const categories: Record<Category, string> = {
    wheelbase: "Wheel Base", steering_wheel: "Steering Wheel", pedals: "Pedals",
    lighting: "Lighting · Ambient RGB", meter: "Meter", farming_control_panel: "Farming Control Panel",
    vibration_module: "Vibration Module",
  };
  const mozaCategories: Record<string, Category> = {
    Motor: "wheelbase", "Steering Wheel": "steering_wheel", Pedals: "pedals", Meter: "meter",
    "Farming Control Panel": "farming_control_panel", "Vibration Module": "vibration_module",
  };
  type Profile = {
    id: string; name: string; description: string; rpm_enabled: boolean;
    flags_enabled: boolean; brightness: number; colour: string; games: string[];
    category: Category;
    automatic_import: boolean;
    moza?: { id: string; name: string; deviceType: string; devices: string[] };
  };
  type Presets = {
    profiles: Profile[]; manual_profile: string; effective_profile: string;
    manual_by_category: Partial<Record<Category, string>>; active_by_category: Partial<Record<Category, string>>;
    follow_game: boolean; running_games: string[]; assignments_by_category: Partial<Record<Category, Record<string, string>>>;
    folder: string; error: string | null;
  };
  type Game = { name: string; program: string; rank: number };
  type MozaBase = { id: string; name: string; device_type: string; devices: string[]; imported: boolean };
  type Draft = {
    id: string | null; name: string; notes: string; brightness: number;
    colour: string; rpmEnabled: boolean; flagsEnabled: boolean; games: string[];
    gameDefault: boolean; mozaId: string | null; category: Category;
  };

  let presets = $state<Presets | null>(null);
  let catalog = $state<MozaBase[]>([]);
  let catalogLoading = $state(false);
  let importWarnings = $state<string[]>([]);
  let games = $state<Game[]>([]);
  let draft = $state<Draft | null>(null);
  let editor: HTMLDialogElement;
  let gameQuery = $state("");
  let baseQuery = $state("");
  let loading = $state(true);
  let saving = $state(false);
  let choosingBase = $state(false);
  let error = $state("");
  let editorError = $state("");
  let catalogError = $state("");
  let gameError = $state("");
  let confirmDelete = $state("");
  let presetQuery = $state("");
  let categoryFilter = $state("");
  let visibleCount = $state(24);
  let importInput: HTMLInputElement;

  const builtinIds = ["default", "race", "night", "off"];
  const importedCount = $derived(presets?.profiles.filter((profile) => profile.automatic_import).length ?? 0);
  const filtered = $derived(ordered("presets", (presets?.profiles ?? []).filter((profile) =>
    (!categoryFilter || categoryFilter === profile.category) &&
    (!presetQuery || [profile.name, ...profile.moza?.devices ?? []].join(" ").toLowerCase().includes(presetQuery.trim().toLowerCase()))
  ), (profile) => profile.name));
  const visibleGames = $derived(ordered("games", games.filter((game) =>
    !gameQuery || (game.name + " " + game.program).toLowerCase().includes(gameQuery.toLowerCase())
    || draft?.games.includes(game.name)), (game) => game.name));
  const visibleBases = $derived(ordered("bases", catalog.filter((base) =>
    !baseQuery || (base.name + " " + base.device_type + " " + base.devices.join(" ")).toLowerCase().includes(baseQuery.toLowerCase())
    || draft?.mozaId === base.id), (base) => base.name));
  const replacements = $derived(draft?.gameDefault ? draft.games.filter((game) => {
    const assigned = presets?.assignments_by_category[draft!.category]?.[game];
    return assigned && assigned !== draft?.id;
  }) ?? [] : []);

  onMount(() => {
    void refresh();
    const interval = window.setInterval(() => {
      if (!saving && !editor.open) void refreshStatus();
    }, 2000);
    return () => window.clearInterval(interval);
  });

  async function refresh() {
    try { await refreshStatus(); }
    finally { loading = false; }
  }

  async function refreshStatus() {
    try { presets = await invoke<Presets>("get_presets"); }
    catch (reason) { error = String(reason); }
  }

  async function readGames() {
    gameError = "";
    try { games = (await invoke<{ games: Game[] }>("get_game_config")).games; }
    catch (reason) { gameError = String(reason); }
  }

  async function readCatalog() {
    if (catalogLoading) return;
    catalogLoading = true;
    catalogError = "";
    try {
      const data = await invoke<{ bases: MozaBase[]; warnings: string[] }>("list_moza_bases");
      catalog = data.bases;
      importWarnings = data.warnings;
    } catch (reason) {
      catalogError = String(reason);
    } finally {
      catalogLoading = false;
    }
  }

  async function run(operation: () => Promise<unknown>, fromEditor = false) {
    if (saving) return false;
    saving = true;
    error = "";
    editorError = "";
    try {
      await operation();
      await refreshStatus();
      return true;
    } catch (reason) {
      if (fromEditor) editorError = String(reason);
      else error = String(reason);
      return false;
    } finally {
      saving = false;
    }
  }

  function openEditor(profile?: Profile) {
    const editing = profile && !builtinIds.includes(profile.id);
    const source = profile ?? presets?.profiles.find((item) => item.id === presets?.effective_profile);
    draft = {
      id: editing ? profile.id : null,
      name: editing ? profile.name : "",
      notes: editing ? profile.description : "",
      brightness: source?.brightness ?? 80,
      colour: source?.colour ?? "#22c55e",
      rpmEnabled: source?.rpm_enabled ?? true,
      flagsEnabled: source?.flags_enabled ?? true,
      games: editing ? [...profile.games] : [],
      gameDefault: !editing || profile.games.some((name) => presets?.assignments_by_category[profile.category]?.[name] === profile.id),
      mozaId: source?.moza?.id ?? null,
      category: source?.category ?? "steering_wheel",
    };
    editorError = "";
    gameQuery = "";
    baseQuery = "";
    editor.showModal();
    void readGames();
    void readCatalog();
  }

  async function chooseBase(id: string) {
    if (!draft) return;
    if (!id) { draft.mozaId = null; return; }

    choosingBase = true;
    editorError = "";
    try {
      const base = await invoke<Profile>("get_moza_lighting_defaults", { id });
      if (!draft) return;
      draft.mozaId = id;
      const deviceType = catalog.find((option) => option.id === id)?.device_type;
      if (!draft.id && deviceType && mozaCategories[deviceType]) draft.category = mozaCategories[deviceType];
      if (!draft.name.trim()) draft.name = base.name;
      draft.brightness = base.brightness;
      draft.colour = base.colour;
      draft.rpmEnabled = base.rpm_enabled;
    } catch (reason) {
      editorError = String(reason);
    } finally {
      choosingBase = false;
    }
  }

  function toggleGame(name: string, checked: boolean) {
    if (!draft) return;
    draft.games = checked ? [...draft.games, name] : draft.games.filter((game) => game !== name);
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!draft) return;
    const data = $state.snapshot(draft);
    if (await run(() => invoke("save_preset", { draft: data }), true)) editor.close();
  }

  async function importPreset() {
    const files = Array.from(importInput.files ?? []);
    if (!files.length) return;
    importInput.value = "";
    if (await run(async () => {
      for (const file of files) {
        if (file.size > 8 * 1024 * 1024) throw new Error(file.name + " exceeds 8 MiB.");
        await invoke("import_moza_preset", { bytes: Array.from(new Uint8Array(await file.arrayBuffer())) });
      }
    }, editor.open)) {
      await readCatalog();
      if (!editor.open) openEditor();
    }
  }
</script>

{#if saving}<Spinner floating label="Saving…" />{/if}

<div class="page">
  <header class="page-header">
    <div><h1>Profiles</h1><p class="sub">Save presets and choose which games use them.</p></div>
    <div class="actions">
      <button class="btn" onclick={() => importInput.click()} disabled={saving}>Import MOZA Preset</button>
      <button class="btn primary" onclick={() => openEditor()} disabled={loading || saving || !!presets?.error}>Save Preset</button>
    </div>
  </header>

  <input type="file" accept=".mzpreset" multiple hidden bind:this={importInput} onchange={importPreset} />
  {#if error || presets?.error}<p class="error" role="alert">{privacy.text(error || presets?.error)}</p>{/if}
  {#if loading}
    <Spinner label="Loading…" />
  {:else if presets}
    <div class="card follow">
      <div>
        <label class="name"><input type="checkbox" checked={presets.follow_game} disabled={saving || !!presets.error}
          onchange={(event) => {
            const checkbox = event.currentTarget;
            void run(() => invoke("set_follow_game", { enabled: checkbox.checked }))
              .then((saved) => { if (!saved) checkbox.checked = !!presets?.follow_game; });
          }} /> Follow Game</label>
        <p class="desc">Load the game’s default preset when its executable is detected.</p>
      </div>
      <p class="meta">{presets.running_games.join(", ") || "No Configured Game Running"}</p>
    </div>
    <div class="library-tools">
      <label>Find a Preset <input type="search" bind:value={presetQuery} oninput={() => visibleCount = 24} /></label>
      <label>Category
        <select bind:value={categoryFilter} onchange={() => visibleCount = 24}>
          <option value="">All Categories</option>
          {#each Object.entries(categories) as [key, label]}<option value={key}>{label}</option>{/each}
        </select>
      </label>
      <p class="meta">{importedCount} compatible MOZA presets</p>
    </div>
    <div class="list">
      {#each filtered.slice(0, visibleCount) as profile (profile.id)}
        {@const active = presets.active_by_category[profile.category] === profile.id || presets.effective_profile === profile.id}
        {@const manual = (presets.manual_by_category[profile.category] ?? presets.manual_profile) === profile.id}
        <article class="card profile" class:active>
          <div>
            <div class="name"><Star list="presets" name={profile.name} />{profile.name}</div>
            <p class="meta">{categories[profile.category]}</p>
            {#if profile.description}<p class="desc notes">{profile.description}</p>{/if}
            <p class="meta">Brightness {profile.brightness}%</p>
            {#if profile.moza}<p class="meta">MOZA base · {profile.moza.name} · {profile.moza.devices.join(", ") || profile.moza.deviceType}</p>{/if}
            {#if profile.games.length}<p class="meta">{profile.games.map((game) => presets?.assignments_by_category[profile.category]?.[game] === profile.id ? game + " (default)" : game).join(", ")}</p>{/if}
          </div>
          <div class="actions">
            {#if active}<span class="badge">Active</span>{/if}
            <button class="btn" onclick={() => run(() => invoke("set_active_profile", { profileId: profile.id }))}
              disabled={saving || manual || !!presets.error}>
              {manual ? "Manual Preset" : "Use Manually"}
            </button>
            {#if !builtinIds.includes(profile.id)}
              <button class="btn" onclick={() => openEditor(profile)} disabled={saving || !!presets.error}>Edit</button>
              {#if confirmDelete === profile.id}
                <button class="btn" onclick={() => run(() => invoke("delete_preset", { id: profile.id }))} disabled={saving}>Confirm Delete</button>
                <button class="btn" onclick={() => confirmDelete = ""}>Cancel</button>
              {:else}
                <button class="btn" onclick={() => confirmDelete = profile.id} disabled={saving || !!presets.error}>Delete</button>
              {/if}
            {/if}
          </div>
        </article>
      {:else}
        <p class="muted">No presets match this filter.</p>
      {/each}
    </div>
    {#if filtered.length > visibleCount}
      <button class="btn more" onclick={() => visibleCount += 24}>Show More Presets</button>
    {/if}
    <p class="folder">Presets folder · {privacy.path(presets.folder)}</p>
  {/if}
</div>

<dialog bind:this={editor} aria-labelledby="preset-title" oncancel={(event) => { if (saving || choosingBase) event.preventDefault(); }}>
  {#if draft}
    <form onsubmit={save}>
      <header class="dialog-header">
        <h2 id="preset-title">{draft.id ? "Edit Preset" : "Save Preset"}</h2>
        <button type="button" class="btn" onclick={() => editor.close()} disabled={saving || choosingBase} aria-label="Close Preset Editor">×</button>
      </header>
      <label class="field">Preset Name<input required maxlength="128" bind:value={draft.name} /></label>
      <label class="field">Preset Category
        <select bind:value={draft.category} disabled={!!draft.id}>
          {#each Object.entries(categories) as [id, label]}
            <option value={id}>{label}</option>
          {/each}
        </select>
      </label>
      <fieldset>
        <legend>MOZA Preset Base</legend>
        <div class="base-row">
          <input type="search" aria-label="Filter MOZA Bases" placeholder="Filter by Preset or Model" bind:value={baseQuery} />
          <button type="button" class="btn" onclick={() => importInput.click()} disabled={saving || choosingBase}>Import .mzpreset</button>
          <button type="button" class="btn" onclick={readCatalog} disabled={catalogLoading}>Refresh</button>
        </div>
        <select aria-label="MOZA Preset Base" value={draft.mozaId ?? ""} disabled={saving || choosingBase}
          onchange={(event) => chooseBase(event.currentTarget.value)}>
          <option value="">KimDog Controller Lighting Only</option>
          {#if draft.mozaId && !catalog.some((base) => base.id === draft?.mozaId)}
            <option value={draft.mozaId}>Saved MOZA Base</option>
          {/if}
          {#each visibleBases as base (base.id)}
            <option value={base.id}>{base.imported ? "Imported · " : ""}{base.name} · {base.devices.join(", ") || base.device_type}</option>
          {/each}
        </select>
        {#if catalogLoading}<Spinner label="Loading MOZA preset bases…" />
        {:else if catalogError}<p class="error" role="alert">{privacy.text(catalogError)}</p>
        {:else}<p class="meta">{catalog.length} MOZA preset bases available</p>{/if}
        {#if importWarnings.length}<details><summary>{importWarnings.length} preset files could not be read</summary>{#each importWarnings as warning}<p class="meta">{privacy.text(warning)}</p>{/each}</details>{/if}
      </fieldset>
      <fieldset>
        <legend>{draft.category === "lighting" ? "Ambient Lighting" : "Steering Wheel Lights"}</legend>
        <div class="lighting">
          <label>Brightness <input type="number" min="0" max="100" required bind:value={draft.brightness} /> %</label>
          <label>Colour <input type="color" bind:value={draft.colour} /></label>
        </div>
      </fieldset>
      <fieldset>
        <legend>Bind Games · {draft.games.length} selected</legend>
        <input type="search" aria-label="Filter Games" placeholder="Filter Games" bind:value={gameQuery} />
        {#if gameError}<p class="error" role="alert">{privacy.text(gameError)}</p>{/if}
        <div class="games">
          {#each visibleGames as game (game.rank + ":" + game.name)}
            <label class="game" title={game.program || "No Executable Configured"}>
              <input type="checkbox" checked={draft.games.includes(game.name)} disabled={!game.program && !draft.games.includes(game.name)}
                onchange={(event) => toggleGame(game.name, event.currentTarget.checked)} />
              <span>{game.name}</span>
            </label>
          {/each}
          {#each draft.games.filter((name) => !games.some((game) => game.name === name)) as name}
            <label class="game"><input type="checkbox" checked onchange={(event) => toggleGame(name, event.currentTarget.checked)} />{name}</label>
          {/each}
        </div>
        <label><input type="checkbox" bind:checked={draft.gameDefault} /> Set as Game Default Preset</label>
        {#if replacements.length}<p class="meta">This replaces the game default for {replacements.join(", ")}.</p>{/if}
      </fieldset>
      <label class="field">Preset Notes<textarea maxlength="1000" rows="3" bind:value={draft.notes}></textarea></label>
      {#if editorError}<p class="error" role="alert">{privacy.text(editorError)}</p>{/if}
      <footer class="actions">
        <button type="button" class="btn" onclick={() => editor.close()} disabled={saving || choosingBase}>Cancel</button>
        <button class="btn primary" type="submit" disabled={saving || choosingBase || !draft.name.trim()}>Save</button>
      </footer>
    </form>
  {/if}
</dialog>

<style>
  .page-header, .dialog-header { display: flex; align-items: start; justify-content: space-between; gap: 16px; }
  .page-header { margin-bottom: 20px; }
  h2 { font-size: 20px; font-weight: 600; }
  .sub, .desc, .meta, .muted, .folder { color: var(--kmd-muted); }
  .sub, .desc, .meta { margin-top: 4px; }
  .meta, .folder { font-size: 12px; }
  .folder { margin-top: 16px; overflow-wrap: anywhere; }
  .notes { white-space: pre-line; overflow-wrap: anywhere; }
  .error { color: var(--kmd-warning); margin-block: 8px; }
  .list { display: grid; gap: 10px; }
  .library-tools { display:flex; flex-wrap:wrap; align-items:center; gap:12px; margin-bottom:14px; }
  .library-tools select { width:auto; }
  .library-tools label { display:flex; align-items:center; gap:7px; }
  .more { margin-top:12px; }
  .card { display: flex; justify-content: space-between; gap: 14px; align-items: center; padding: 16px 18px; background: var(--kmd-surface); border: 1px solid var(--kmd-stroke); border-radius: var(--radius); }
  .card.active { border-color: var(--kmd-accent); background: var(--kmd-selection); }
  .follow { margin-bottom: 16px; }
  .name { font-weight: 600; }
  .actions, .base-row, .lighting { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .profile .actions { justify-content: end; flex-shrink: 0; max-width: 56%; }
  .btn { white-space: nowrap; }
  .badge { color: var(--kmd-accent); font-size: 12px; }
  dialog { margin: auto; width: min(720px, calc(100% - 28px)); max-height: calc(100% - 28px); padding: 20px; border: 1px solid var(--kmd-stroke); border-radius: var(--radius); background: var(--kmd-surface); color: var(--kmd-text); }
  dialog::backdrop { background: #090c16b8; }
  form { display: grid; gap: 14px; }
  .field, fieldset { display: grid; gap: 8px; }
  fieldset { padding: 10px 12px; border: 1px solid var(--kmd-stroke); border-radius: 8px; min-width: 0; }
  legend { padding-inline: 6px; color: var(--kmd-text); }
  input[type="checkbox"] { vertical-align: middle; }
  input[type="number"] { width: 80px; }
  select { width: 100%; }
  .lighting { column-gap: 18px; }
  .games { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); max-height: 160px; overflow-y: auto; gap: 6px 14px; }
  .game { display: flex; align-items: start; gap: 6px; font-size: 13px; }
  .game input { flex-shrink: 0; margin-top: 2px; }
  footer { justify-content: end; }
</style>

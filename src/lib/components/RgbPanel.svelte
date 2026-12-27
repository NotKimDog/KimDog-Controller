<script lang="ts">
  import { typed } from "../typed-value";
  import { repeat } from "../ui.svelte";
  import Spinner from "./Spinner.svelte";
  import { onMount } from "svelte";
  import WheelButtons, { type Buttons } from "./WheelButtons.svelte";
  import EffectsPanel from "./EffectsPanel.svelte";
  import EffectPicker from "./EffectPicker.svelte";
  import * as info from "../effect-info";
  import Star from "./Star.svelte";
  import { ordered } from "../favourites.svelte";
  import type { Rule } from "../lighting";
  import type { Settings, Options } from "../lighting";
  import { invoke } from "@tauri-apps/api/core";
  type View = {settings:Settings;effects:string[];startup:string[];status:string};
  let { ambient, hardwareAvailable = true }: { ambient: boolean; hardwareAvailable?: boolean } = $props();
  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let profiles = $state<{ id:string; name:string; settings:Settings }[]>([]);
  let presetId = $state("");
  let presetName = $state("");
  let pixels = $state<number[][]>([]);
  let error = $state("");
  let message = $state("");
  let saving = $state(false);
  let playing = $state(true);
  let previewVersion = 0;
  let bootStart = $state<number | null>(null);
  let ambientPreviewCount = $state<number | undefined>(6);
  let previewRpm = $state<number | null>(null);
  let previewStart = 0;
  let pending = false;
  let tab = $state("Standby");
  let options = $state<Options | null>(null);
  let previewSignal = $state<string | null>(null);
  // Which indicator the animation menu is showing.
  let menuSide = $state("left");
  let previewEffect = $state<string | null>(null);
  // The game or truck whose effects are being edited; empty for the shared ones.
  let effectSet = $state("");
  const setRules = $derived(effectSet ? draft?.effect_sets[effectSet] : undefined);
  // Button colours appear only once the wheel reports that it has them.
  let buttons = $state<Buttons | null>(null);
  let buttonsChecked = false;
  let buttonsBusy = false;
  let buttonsRim = $state<string>();
  let buttonPixels = $state<number[][]>([]);
  // Each rim keeps its own startup. Without a rim, the general choice is shown.
  const own = $derived({
    startup: (buttonsRim && draft?.rim_startups[buttonsRim]?.startup) || draft?.startup || "",
  });
  const tabs = $derived([
    ["Standby", "Idle Effect"], ["Startup", "Startup"], ["RPM & Limiter", "RPM & Redline"], ["Indicators", "Indicators"],
    ...(ambient ? [] : [["Effects", "Telemetry Effects"]]),
    ["LED Colours", ambient ? "Light Colours" : "RPM Colours"],
    ...(ambient ? [["Bluetooth Devices", "Bluetooth Devices"]] : []),
    ...(buttons ? [["Buttons", "Buttons"]] : []),
  ]);
  // Compare by value: the order of keys changes when a preset is loaded.
  const stable = (value: object) => JSON.stringify(value, (_, item) => item && typeof item === "object" && !Array.isArray(item)
    ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b))) : item);
  const dirty = $derived(!!draft && !!view && stable(draft) !== stable(view.settings));

  async function findButtons() {
    if (ambient || buttonsBusy) return;
    buttonsBusy = true;
    try {
      // Ask again whenever a different wheel appears on the base.
      const devices = await invoke<{ kind: string; model: string }[]>("list_devices");
      const rim = devices.find((device) => device.kind === "wheel")?.model;
      if (rim !== buttonsRim) {
        buttonsRim = rim;
        buttonsChecked = false;
        buttons = null;
        if (tab === "Buttons") tab = "Standby";
      }
      if (buttonsChecked) return;
      buttons = await invoke<Buttons | null>("get_wheel_buttons");
      buttonsChecked = true;
    } catch {
      // No wheel yet, or another tool holds the port: try again later.
    } finally { buttonsBusy = false; }
  }

  onMount(() => {
    previewStart = performance.now();
    void load();
    void loadProfiles();
    const statusTimer = repeat(load, 1500);
    const previewTimer = repeat(preview, 40);
    void loadOptions();
    const optionsTimer = repeat(() => { if (tab === "Effects") void loadOptions(); }, 1500);
    void findButtons();
    const buttonTimer = repeat(findButtons, 2000);
    return () => { statusTimer?.(); previewTimer?.(); buttonTimer?.(); optionsTimer?.(); };
  });

  async function load() {
    try { view = await invoke<View>("get_rgb",{ambient}); draft ??= {...view.settings}; }
    catch (reason) { error = String(reason); }
  }

  async function loadOptions() {
    try { options = await invoke<Options>("get_rgb_options"); }
    catch (reason) { error = String(reason); }
  }

  async function preview() {
    if (!draft || pending || !playing) return;
    pending = true;
    const now = performance.now();
    try {
      const version = previewVersion;
      // Trying the startup is a preview too; otherwise the bar shows your own brightness.
      const settings = { ...$state.snapshot(draft), ...own, ...(bootStart !== null ? FULL : {}) };
      const seconds = (now-(bootStart ?? previewStart))/1000;
      // The buttons are only shown beside the bar while a startup is being tried.
      buttonPixels = bootStart !== null && buttons
        ? await invoke<number[][]>("preview_buttons", { settings, seconds, colours: $state.snapshot(buttons.colours), boot: true })
        : [];
      if (previewEffect && setRules) settings.telemetry_effects = $state.snapshot(setRules);
      const frame = await invoke<number[][]>("preview_rgb", {settings, boot: bootStart !== null,
        seconds, ambient,
        count: ambient ? Math.min(32, Math.max(1, Math.round(ambientPreviewCount ?? 6))) : 10, previewRpm, previewSignal, previewEffect});
      if (playing && version === previewVersion) pixels = frame;
    } catch (reason) { error = String(reason); }
    finally { pending = false; }
  }

  // Changes made in the animation menus are saved and sent straight away. Only
  // those changes: anything else unsaved on the page stays unsaved.
  let applying = Promise.resolve();
  function apply(change: Partial<Settings>, replay = false) {
    if (!draft) return;
    Object.assign(draft, change);
    const wanted = structuredClone(change);
    applying = applying.then(async () => {
      if (!view || !draft) return;
      error = "";
      try {
        const settings = { ...$state.snapshot(view.settings), ...wanted, enabled: draft.enabled };
        const live = settings.enabled && hardwareAvailable;
        await invoke("save_rgb", { settings, ambient, replay: replay && live });
        view.settings = settings;
        await load();
        message = live ? "Applied." : "Saved. Turn on “Send to wheel” to see it.";
      } catch (reason) { error = String(reason); }
    });
  }
  // Applies a setting that a control has already put into the draft.
  const keep = (key: keyof Settings) => apply({ [key]: $state.snapshot(draft!)[key] } as Partial<Settings>);

  const named = (names: string[], about: Record<string, string>, random: string[] = []) =>
    names.map((name) => ({ value: name, name, description: about[name] ?? "", random: random.includes(name) }));
  const numbered = (names: string[], about: Record<string, string>) =>
    names.map((name, index) => ({ value: index, name, description: about[name] ?? "" }));

  // Previews are always at full brightness, so a choice is easy to judge.
  const FULL = { brightness: 100, startup_brightness: 100, indicator_brightness: 100, flash_intensity: 1 };

  // One frame of a choice, using everything else as it is set now.
  function lights(change: Partial<Settings>, seconds: number, extra: Record<string, unknown> = {}) {
    return invoke<number[][]>("preview_rgb", {
      settings: { ...$state.snapshot(draft!), ...change, ...FULL }, seconds, ambient, boot: false,
      count: ambient ? Math.min(32, Math.max(1, Math.round(ambientPreviewCount ?? 6))) : 10,
      previewRpm: null, previewSignal: null, previewEffect: null, ...extra,
    });
  }

  // Startup animations play once, so the preview starts each one over.
  function startupLength(name: string) {
    const custom = name === "Custom Startup Sequence"
      ? [...(draft?.startup_sequence.matchAll(/@\s*(\d+)/g) ?? [])].reduce((total, step) => total + Number(step[1]) / 1000, 0)
      : null;
    const seconds = custom ?? (name === "Classic Boot" ? 2.15 : name === "Gentle RGB startup" ? 3.4 : 2);
    // Then the half second of green, amber or red.
    return seconds / (draft?.startup_speed || 1) + (name === "No Animation" ? 0 : 0.5);
  }

  const buttonStartupFrame = (value: string | number, seconds: number) =>
    invoke<number[][]>("preview_buttons", {
      settings: { ...$state.snapshot(draft!), startup: String(value), ...FULL },
      seconds: seconds % startupLength(String(value)), colours: $state.snapshot(buttons!.colours), boot: true,
    });

  // Menus show on the wheel what they draw. The room lights have no wheel.
  const onWheel = $derived(ambient ? undefined
    : (rim: number[][], buttons: number[][]) => invoke("show_on_wheel", { rim: rim.length ? rim : null, buttons: buttons.length ? buttons : null }));
  const WHEEL_NOTE = "This is playing on your wheel too. Nothing changes until you choose it.";

  function pickStartup(change: Partial<typeof own>) {
    if (!draft) return;
    const next = { ...own, ...change };
    apply(buttonsRim ? { rim_startups: { ...$state.snapshot(draft.rim_startups), [buttonsRim]: next } } : change, true);
  }

  const idleFrame = (value: string | number, seconds: number) =>
    lights({ effect: String(value), telemetry: false, repeat: true }, seconds);
  const startupFrame = (value: string | number, seconds: number) =>
    lights({ startup: String(value), telemetry: false, effect: "LED Off" }, seconds % startupLength(String(value)), { boot: true });
  const limiterFrame = (value: string | number, seconds: number) =>
    lights({ redline_style: Number(value), redline_flash: true, telemetry: true }, seconds, { previewRpm: draft!.max_rpm });
  const indicatorFrame = (value: string | number, seconds: number) =>
    lights({ indicator_animation: Number(value) }, seconds, { previewSignal: menuSide });
  const patternFrame = (rule: Rule, pattern: string, seconds: number) =>
    lights({ telemetry_effects: [{ ...$state.snapshot(rule), pattern }] }, seconds, { previewEffect: rule.effect });

  async function loadProfiles() {
    try { profiles = await invoke("list_rgb_profiles", {ambient}); }
    catch (reason) { error = String(reason); }
  }

  function pickProfile(id: string) {
    presetId = id;
    const profile = profiles.find((item) => item.id === id);
    presetName = profile?.name ?? "";
    if (profile && draft) {
      draft = {
        ...structuredClone($state.snapshot(profile.settings)),
        // Games and trucks you have set up stay, whichever preset is loaded.
        effect_sets: $state.snapshot(draft.effect_sets),
        enabled: draft.enabled,
        devices: draft.devices,
        auto_connect_lights: draft.auto_connect_lights,
        follow_rig_preset: draft.follow_rig_preset,
        rim_startups: $state.snapshot(draft.rim_startups),
      };
      resetPreview();
    }
  }

  function resetPreview() {
    previewVersion += 1;
    playing = true;
    previewRpm = null;
    previewSignal = null;
    previewEffect = null;
    bootStart = null;
    previewStart = performance.now();
  }

  async function reloadSaved() {
    if (saving) return;
    saving = true;
    error = "";
    message = "";
    try {
      const saved = await invoke<View>("get_rgb", { ambient });
      view = saved;
      draft = saved.settings;
      presetId = "";
      presetName = "";
      resetPreview();
      message = "Reloaded saved lighting settings.";
    } catch (reason) {
      error = String(reason);
    } finally { saving = false; }
  }

  async function saveProfile(copy = false) {
    if (!draft || !presetName.trim() || saving) return;
    error = "";
    message = "";
    saving = true;
    try {
      presetId = await invoke<string>("save_rgb_profile", {ambient, id:copy ? null : presetId || null, name:presetName, settings:$state.snapshot(draft)});
      await loadProfiles();
      message = ambient ? "Saved the preset in Lighting." : "Saved the preset in Steering Wheel.";
    } catch (reason) { error = String(reason); }
    finally { saving = false; }
  }

  async function save(replay: boolean, usePreset = false) {
    if (!draft || saving || (replay && !hardwareAvailable)) return;
    error = "";
    message = "";
    saving = true;
    try {
      const settings = $state.snapshot(draft);
      if (usePreset) settings.follow_rig_preset = false;
      await invoke("save_rgb", { settings, ambient, replay });
      draft.follow_rig_preset = settings.follow_rig_preset;
      await load();
      message = replay ? "Saved and queued startup on connected lights." :
        usePreset ? "Preset applied to lighting settings." : "Lighting settings saved.";
    } catch (reason) { error = String(reason); }
    finally { saving = false; }
  }
</script>

{#if saving}<Spinner floating label="Saving…" />{/if}

{#snippet slider(label: string, key: "speed" | "brightness" | "startup_speed" | "startup_brightness" | "flash_speed" | "button_speed", min: number, max: number, step: number)}
  <label>{label}
    <input type="range" {min} {max} {step} bind:value={draft![key]} style="--fill:{(draft![key] - min) / (max - min) * 100}%" onchange={() => keep(key)} />
  </label>
{/snippet}
{#snippet swatch(label: string, key: "primary" | "secondary" | "startup_primary" | "startup_secondary" | "redline_colour")}
  <label>{label} <input type="color" bind:value={draft![key]} onchange={() => keep(key)} /></label>
{/snippet}
{#snippet toggle(label: string, key: "random_colours" | "reverse")}
  <label>{label} <input type="checkbox" bind:checked={draft![key]} onchange={() => keep(key)} /></label>
{/snippet}

{#snippet idleSettings(choice: string | number)}
  {@const random = !!options?.random_effects.includes(String(choice))}
  {#if random}{@render toggle("Random Colours Each Cycle", "random_colours")}{/if}
  {#if !random || !draft!.random_colours}
    {@render swatch("Primary Colour", "primary")}
    {@render swatch("Secondary Colour", "secondary")}
  {/if}
  {@render slider("Speed", "speed", 0.1, 5, 0.1)}
  {@render slider("Brightness", "brightness", 0, 100, 1)}
  {@render toggle("Reverse Direction", "reverse")}
  {#if choice === "Comet" || choice === "Meteor"}
    <label>Tail Length <input type="number" min="1" max="10" bind:value={draft!.trail} onchange={() => keep("trail")} /></label>
  {/if}
{/snippet}

{#snippet startupSettings(_choice: string | number)}
  {@render swatch("Primary Colour", "startup_primary")}
  {@render swatch("Secondary Colour", "startup_secondary")}
  {@render slider("Speed", "startup_speed", 0.1, 5, 0.1)}
  {@render slider("Brightness", "startup_brightness", 0, 100, 1)}
{/snippet}

{#snippet limiterSettings(choice: string | number)}
  {#if choice === 1}{@render swatch("Flash Colour", "redline_colour")}{/if}
  {@render slider("Flash Speed", "flash_speed", 0.25, 3, 0.25)}
{/snippet}

{#snippet indicatorSettings(_choice: string | number)}
  <div class="sides" role="group" aria-label="Side to Preview">
    <span>Show</span>
    {#each [["left", "◀ Left"], ["right", "Right ▶"], ["hazard", "Both (Hazards)"]] as [side, label] (side)}
      <button class:chosen={menuSide === side} aria-pressed={menuSide === side} onclick={() => menuSide = side}>{label}</button>
    {/each}
  </div>
  <label>LEDs per Side <input type="range" min="1" max="5" bind:value={draft!.indicator_leds} style="--fill:{(draft!.indicator_leds - 1) * 25}%" onchange={() => keep("indicator_leds")} /></label>
  <label>Outside to Centre <input type="checkbox" bind:checked={draft!.indicator_outside_in} onchange={() => keep("indicator_outside_in")} /></label>
{/snippet}

<div class="studio">
  {#if view && draft}
    <section class="stage">
      <div class="stage-head">
        <span class="pill" class:live={draft.enabled && hardwareAvailable} role="status">{hardwareAvailable ? view.status : "Preview Only on This System"}</span>
        <div class="stage-actions">
          {#if ambient}
            <label class="count">Lights <input type="number" min="1" max="32" step="1" bind:value={ambientPreviewCount}
              oninput={() => previewVersion += 1} /></label>
          {/if}
          <button onclick={() => {
            if (playing) { previewVersion += 1; playing = false; } else { resetPreview(); }
          }}>{playing ? "Pause Preview" : "Resume Preview"}</button>
          <label class="power">Send To {ambient ? "lights" : "wheel"} <input type="checkbox" bind:checked={draft.enabled} disabled={!hardwareAvailable} /></label>
        </div>
      </div>
      <div class="bar" aria-label="Lighting Preview">
        {#each pixels as pixel}<span style:--led={`rgb(${pixel.join(",")})`}></span>{/each}
      </div>
      {#if buttonPixels.length}
        <div class="bar" aria-label="Button Preview">
          {#each buttonPixels as pixel}<span style:--led={`rgb(${pixel.join(",")})`}></span>{/each}
        </div>
      {/if}
    </section>

    <nav aria-label="Lighting Sections" class="segments">
      {#each tabs as [name, label]}<button class:chosen={tab === name} aria-pressed={tab === name} onclick={() => { tab = name; resetPreview(); }}>{label}</button>{/each}
    </nav>

    {#if tab === "Buttons" && buttons && options}
      {#key buttons.model}
        <WheelButtons {buttons} {options} {apply} bind:draft={() => draft!, (value) => (draft = value)} onSaved={(saved) => (buttons = saved)} />
      {/key}
    {:else}
      <div class="columns">
        <section class="card">
          {#if tab === "Standby"}
          <div class="rows">
            <EffectPicker label="Effect" title="Idle Effect" onShow={onWheel} note={ambient ? undefined : WHEEL_NOTE} value={draft.effect} items={named(view.effects, info.IDLE, options?.random_effects)} frame={idleFrame} settings={idleSettings} onPick={(value) => apply({ effect: String(value) })} />
            <label>Primary <input type="color" bind:value={draft.primary} /></label>
            <label>Secondary <input type="color" bind:value={draft.secondary} /></label>
            <label>Brightness <input type="range" min="0" max="100" bind:value={draft.brightness} style="--fill:{draft.brightness}%" /><span use:typed>{draft.brightness}%</span></label>
            <label>Speed <input type="range" min=".1" max="5" step=".1" bind:value={draft.speed} style="--fill:{(draft.speed - 0.1) / 4.9 * 100}%"/><span use:typed>{draft.speed.toFixed(1)}×</span></label>
            <label>Intensity <input type="range" min="0" max="1" step=".05" bind:value={draft.intensity} style="--fill:{draft.intensity * 100}%"/></label>
            <label>Trail <input type="number" min="1" max="10" bind:value={draft.trail}/></label>
            <label><input type="checkbox" bind:checked={draft.reverse}/> Reverse</label>
            <label><input type="checkbox" bind:checked={draft.repeat}/> Repeat</label>
            <button onclick={resetPreview}>Preview Standby</button>
          </div>
          {:else if tab === "Startup"}
          <div class="rows">
            <EffectPicker label="Animation" title="Startup Animation" value={own.startup} items={named(view.startup, info.STARTUP)} frame={startupFrame} below={buttons ? buttonStartupFrame : undefined}
              onShow={onWheel} note={ambient ? undefined : WHEEL_NOTE} />
            <small>{buttonsRim ? `Saved for your ${buttonsRim} wheel. The lights${buttons ? " And Buttons" : ""} play it together, then hold green when all is well, amber or red if not.` : "It ends green when all is well, amber or red if not."}</small>
            <label>Primary <input type="color" bind:value={draft.startup_primary} /></label>
            <label>Secondary <input type="color" bind:value={draft.startup_secondary} /></label>
            <label>Brightness <input type="range" min="0" max="100" bind:value={draft.startup_brightness} style="--fill:{draft.startup_brightness}%"/><span use:typed>{draft.startup_brightness}%</span></label>
            <label>Speed <input type="range" min=".1" max="5" step=".1" bind:value={draft.startup_speed} style="--fill:{(draft.startup_speed - 0.1) / 4.9 * 100}%"/></label>
            {#if own.startup === "Custom Startup Sequence"}<label>Sequence <textarea rows="3" bind:value={draft.startup_sequence} aria-label="Custom startup sequence"></textarea></label>{/if}
            {#if ambient}<label><input type="checkbox" bind:checked={draft.synchronize_startup}/> Synchronize with Wheel Startup</label>{/if}
            <button onclick={() => { resetPreview(); bootStart = performance.now(); }}>Preview Startup</button>
            <button onclick={() => save(true)} disabled={saving || !draft.enabled || !hardwareAvailable}>Save and Play on Hardware</button>
            {#if hardwareAvailable && !draft.enabled}<small>Enable hardware RGB output to play the animation on your lights.</small>{/if}
          </div>
          {:else if tab === "RPM & Limiter"}
          <div class="rows">
            <label><input type="checkbox" bind:checked={draft.telemetry}/> Switch to Telemetry in Supported Games</label>
            <label>Idle RPM <input type="number" min="0" max="49999" bind:value={draft.idle_rpm}/></label>
            <label>Fallback Maximum RPM <input type="number" min="500" max="50000" bind:value={draft.max_rpm}/></label>
            <label><input type="checkbox" bind:checked={draft.redline_flash}/> Flash at Redline</label>
            {#if draft.redline_flash}
              {#if options}
                <EffectPicker label="Flash Style" title="Redline Flash" onShow={onWheel} note={ambient ? undefined : WHEEL_NOTE} value={draft.redline_style} items={numbered(options.limiters, info.LIMITERS)} frame={limiterFrame} settings={limiterSettings} onPick={(value) => apply({ redline_style: Number(value) })} />
              {/if}
              {#if draft.redline_style === 1}<label>Flash Colour <input type="color" bind:value={draft.redline_colour}/></label>{/if}
              <label>Flash Speed <input type="range" min=".25" max="3" step=".25" bind:value={draft.flash_speed} style="--fill:{(draft.flash_speed - 0.25) / 2.75 * 100}%"/><span use:typed>{draft.flash_speed.toFixed(2)}×</span></label>
              <label>Flash Brightness <input type="range" min="0" max="1" step=".05" bind:value={draft.flash_intensity} style="--fill:{draft.flash_intensity * 100}%"/><span use:typed={100}>{Math.round(draft.flash_intensity * 100)}%</span></label>
              <label>Flash Threshold <input type="number" min="1" max="100" bind:value={draft.redline_percent}/> %</label>
              <small>Percentage of live engine max RPM. Uses the fallback if the game omits it.</small>
              <button disabled={!draft.telemetry} onclick={() => {
                if (!draft) return;
                resetPreview();
                previewRpm = Math.ceil(draft.max_rpm * draft.redline_percent / 100);
                previewStart = performance.now();
              }}>Preview Redline Flash</button>
              {#if !draft.telemetry}<small>Enable telemetry to preview the redline flash.</small>{/if}
            {/if}
    
          </div>
          {:else if tab === "Indicators"}
          <div class="rows">
            <label><input type="checkbox" bind:checked={draft.indicators}/> Show Game Turn Indicators</label>
            <label>Indicator Brightness <input type="range" min="0" max="100" bind:value={draft.indicator_brightness} style="--fill:{draft.indicator_brightness}%"/><span use:typed>{draft.indicator_brightness}%</span></label>
            <label><input type="checkbox" bind:checked={draft.indicator_priority}/> Indicators Take Priority Over RPM and Redline</label>
            {#if !ambient && options}
              <EffectPicker label="Animation" title="Indicator Animation" onShow={onWheel} note={ambient ? undefined : WHEEL_NOTE} value={draft.indicator_animation} items={numbered(options.indicators, info.INDICATORS)} frame={indicatorFrame} settings={indicatorSettings} onPick={(value) => apply({ indicator_animation: Number(value) })} />
              <label>LEDs per Side <input type="range" min="1" max="5" bind:value={draft.indicator_leds} style="--fill:{(draft.indicator_leds - 1) * 25}%"/><span use:typed>{draft.indicator_leds}</span></label>
              <label>Direction <select bind:value={draft.indicator_outside_in}><option value={false}>Centre to Outside</option><option value={true}>Outside to Centre</option></select></label>
              {#if draft.indicator_animation !== 0}
                <label>Animation Length <input type="range" min="100" max="450" step="10" bind:value={draft.indicator_duration_ms} style="--fill:{(draft.indicator_duration_ms - 100) / 3.5}%"/><span use:typed>{draft.indicator_duration_ms} ms</span></label>
                <label><input type="checkbox" bind:checked={draft.indicator_adaptive}/> Match the Truck’s Own Blink Length</label>
                <label><input type="checkbox" bind:checked={draft.indicator_end_flash}/> Flash the Whole Side at the End</label>
              {/if}
            {/if}
            <div class="previews">
              {#each [["left", "Preview Left"], ["right", "Preview Right"], ["hazard", "Preview Hazards"]] as [side, label]}
                <button class:chosen={previewSignal === side} onclick={() => { const next = previewSignal === side ? null : side; resetPreview(); previewSignal = next; }}>{label}</button>
              {/each}
            </div>
            <small>ATS and ETS2 provide live indicator timing. {ambient ? "Priority keeps the strip dark between flashes." : "Priority reserves the signalling side. The other side still shows RPM."}</small>
          </div>
          {:else if tab === "Effects" && options}
            <EffectsPanel onShow={onWheel} bind:editing={effectSet} bind:sets={draft.effect_sets}
              bind:rules={() => setRules ?? draft!.telemetry_effects, (next) => { if (setRules) draft!.effect_sets[effectSet] = next; else draft!.telemetry_effects = next; }}
              bind:previewing={previewEffect} {options} buttonColours={buttons?.colours ?? []} telemetryOn={draft.telemetry} {patternFrame} {apply} />
          {:else if tab === "Bluetooth Devices"}
          <div class="rows">
              <label><input type="checkbox" bind:checked={draft.auto_connect_lights} disabled={!hardwareAvailable}/> Auto-Connect Compatible Bluetooth Lights</label>
              <label>Extra Bluetooth Addresses
                <textarea rows="3" bind:value={draft.devices} disabled={!hardwareAvailable} placeholder="AA:BB:CC:DD:EE:FF"></textarea>
              </label>
          </div>
          {:else}
          <div class="rows">
            <div class="palette">{#each draft.wheel_palette as _, index}<label>LED {index + 1}<input type="color" bind:value={draft.wheel_palette[index]} /></label>{/each}</div>
            <label><input type="checkbox" bind:checked={draft.palette_in_standby}/> Use Palette in Static Standby</label>
            <label><input type="checkbox" bind:checked={draft.palette_in_telemetry}/> Use Palette for the Live RPM Bar</label>
          </div>
          {/if}
        </section>

        <aside class="card presets">
          <h2>Presets</h2>
          <label class="stack">Saved Preset
            <select value={presetId} onchange={(event)=>pickProfile(event.currentTarget.value)}>
              <option value="">New Preset</option>
              {#each ordered("presets", profiles, (profile) => profile.name) as profile (profile.id)}<option value={profile.id}>{profile.name}</option>{/each}
            </select>
          </label>
          {#if presetId && presetName}<div class="favourite-preset"><Star list="presets" name={profiles.find((item) => item.id === presetId)?.name ?? presetName} /> Favourite preset</div>{/if}
          <label class="stack">Name <input maxlength="128" placeholder="My Preset" bind:value={presetName} /></label>
          <button onclick={() => saveProfile()} disabled={saving || !presetName.trim()}>{presetId ? "Update Preset" : "Save as Preset"}</button>
          {#if presetId}
            <button onclick={() => saveProfile(true)} disabled={saving || !presetName.trim()}>Save as Copy</button>
            <button onclick={() => save(false, true)} disabled={saving}>Apply Preset</button>
          {/if}
          <label class="follow"><input type="checkbox" bind:checked={draft.follow_rig_preset} />
            <span>Follow the Rig Preset’s {ambient ? "ambient lighting" : "wheel colours"}</span>
          </label>
        </aside>
      </div>
    {/if}

      <footer class="savebar">
        <span class:dirty role="status">{message || (dirty ? "Unsaved changes" : "All Changes Saved")}</span>
        <button onclick={reloadSaved} disabled={saving || !dirty}>Discard</button>
        <button class="primary" onclick={() => save(false)} disabled={saving || !dirty}>Save Changes</button>
      </footer>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>
<style>
  .sides { display: flex; align-items: center; gap: 8px; }
  .sides span { margin-inline-end: auto; font-size: 13.5px; }
  .sides button.chosen { border-color: transparent; background: linear-gradient(135deg, var(--kmd-accent-1), var(--kmd-accent-3)); color: #fff; }
  .studio { display: grid; gap: 16px; }
  .stage { padding: 16px 20px 26px; border-radius: var(--radius-lg); border: 1px solid var(--kmd-stroke); background: radial-gradient(70% 120% at 50% 110%, color-mix(in srgb, var(--kmd-glow) 12%, transparent), transparent 70%), var(--panel); box-shadow: var(--shadow); display: grid; gap: 22px; }
  .stage-head, .stage-actions { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 12px; }
  .stage-head .pill { white-space: normal; }
  .count input { width: 72px; }
  .count, .power { color: var(--kmd-muted); }
  .bar { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 10px; padding: 18px 22px; border-radius: 99px; background: #040508; box-shadow: inset 0 0 0 1px var(--kmd-stroke); min-height: 60px; }
  .bar span { justify-self: center; width: 100%; max-width: 44px; height: 24px; border-radius: 8px; background: var(--led); box-shadow: 0 0 20px -2px var(--led); }
  .segments { justify-self: start; display: flex; flex-wrap: wrap; gap: 4px; padding: 4px; border-radius: 14px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); border: 1px solid var(--kmd-stroke); }
  .segments button { background: transparent; border-color: transparent; box-shadow: none; color: var(--kmd-muted); padding: 7px 16px; }
  .segments button.chosen { background: var(--ember); color: var(--kmd-accent-ink); }
  .columns { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 16px; align-items: start; }
  @media (max-width: 1120px) { .columns { grid-template-columns: minmax(0, 1fr); } }
  .rows { display: grid; }
  .rows > * { min-height: 52px; border-bottom: 1px solid var(--kmd-stroke); }
  .rows > *:last-child { border-bottom: 0; }
  .rows > small { display: flex; align-items: center; color: var(--kmd-muted); }
  .rows > button { justify-self: start; align-self: center; min-height: 0; margin-top: 12px; border-bottom: 1px solid var(--kmd-stroke); }
  label { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .rows input[type="range"] { width: min(300px, 55%); margin-inline-start: auto; }
  .rows input[type="range"]:last-child { margin-inline-end: calc(3.5em + 12px); }
  .rows input[type="range"] + span { min-width: 3.5em; text-align: end; font-family: var(--font-numeric); }
  .rows input[type="number"] { width: 100px; margin-inline-start: auto; }
  .rows textarea { width: 55%; resize: vertical; margin-block: 8px; }
  .rows select { min-width: 200px; max-width: 60%; }
  .palette { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 12px; padding-block: 12px; }
  .palette label { flex-direction: column; justify-content: center; gap: 6px; font-size: 12px; color: var(--kmd-muted); }
  .palette input { width: 100%; height: 46px; }
  .presets { display: grid; gap: 12px; }
  .favourite-preset { display: flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--kmd-muted); }
  .stack { flex-direction: column; align-items: stretch; gap: 6px; font-size: 12.5px; color: var(--kmd-muted); }
  .stack select, .stack input { width: 100%; max-width: 100%; font-size: 14px; color: var(--kmd-text); }
  .follow { justify-content: flex-start; margin-top: 6px; padding-top: 14px; border-top: 1px solid var(--kmd-stroke); font-size: 12.5px; color: var(--kmd-muted); }
  .savebar { position: sticky; bottom: 0; z-index: 2; display: flex; align-items: center; gap: 10px; padding: 12px 16px; border-radius: var(--radius); border: 1px solid var(--kmd-stroke); background: rgba(13, 15, 21, 0.94); backdrop-filter: blur(10px); }
  .savebar span { flex: 1; color: var(--kmd-muted); font-size: 12.5px; }
  .savebar span.dirty { color: var(--kmd-warning); }
  .previews { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .previews button.chosen { background: var(--ember); color: var(--kmd-accent-ink); }
  .error { color: var(--kmd-warning); }
</style>

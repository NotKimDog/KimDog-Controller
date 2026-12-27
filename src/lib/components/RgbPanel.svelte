<script lang="ts">
  import { typed } from "../typed-value";
  import { repeat } from "../ui.svelte";
  import Spinner from "./Spinner.svelte";
  import { onMount } from "svelte";
  import WheelButtons, { type Buttons } from "./WheelButtons.svelte";
  import { rig } from "../rig-cache.svelte";
  import EffectsPanel from "./EffectsPanel.svelte";
  import EffectPicker from "./EffectPicker.svelte";
  import * as info from "../effect-info";
  import Star from "./Star.svelte";
  import RgbBridge from "./RgbBridge.svelte";
  import { ordered } from "../favourites.svelte";
  import type { Rule } from "../lighting";
  import type { Settings, Options } from "../lighting";
  import { invoke } from "@tauri-apps/api/core";
  type View = {settings:Settings;effects:string[];startup:string[];status:string;lights:number};
  let { ambient, hardwareAvailable = true }: { ambient: boolean; hardwareAvailable?: boolean } = $props();
  let view = $state<View | null>(null);
  let draft = $state<Settings | null>(null);
  let profiles = $state<{ id:string; name:string; settings:Settings }[]>([]);
  let presetId = $state("");
  let presetName = $state("");
  let pixels = $state<number[][]>([]);
  let error = $state("");
  // Why a preview could not be shown on the hardware.
  let tryProblem = $state("");
  let message = $state("");
  let saving = $state(false);
  let playing = $state(true);
  let previewVersion = 0;
  let bootStart = $state<number | null>(null);
  let ambientPreviewCount = $state<number | undefined>(6);
  // As many lights as are connected; the number typed only when none are.
  const roomCount = $derived(view?.lights || Math.min(32, Math.max(1, Math.round(ambientPreviewCount ?? 6))));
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
  // Read at startup, so they are here as the page opens; asked once more below.
  // svelte-ignore state_referenced_locally
  let buttons = $state<Buttons | null>(ambient ? null : structuredClone($state.snapshot(rig.buttons)));
  let buttonsChecked = false;
  let buttonsBusy = false;
  // svelte-ignore state_referenced_locally
  let buttonsRim = $state<string | undefined>(ambient ? undefined : rig.buttonsRim);
  let buttonPixels = $state<number[][]>([]);
  // Each rim keeps its own startup. Without a rim, the general choice is shown.
  const own = $derived({
    startup: (buttonsRim && draft?.rim_startups[buttonsRim]?.startup) || draft?.startup || "",
  });
  // Name, title, what it covers and its icon.
  const tabs = $derived([
    ["Standby", "Idle Effect", "While nothing is running", "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM19 16v5M16.500 18.500h5"],
    ["Startup", "Startup", "When the lights come on", "M12 3v9M7 6.500a8 8 0 1 0 10 0"],
    ["RPM & Limiter", "RPM & Redline", "Revs and the flash", "M4 17a8 8 0 1 1 16 0M12 17l4-6"],
    ["Indicators", "Indicators", "Turn signals", "M9 6l-6 6 6 6zM15 6l6 6-6 6z"],
    ...(ambient ? [] : [["Effects", "Telemetry Effects", "Flags, warnings and lamps", "M13 3L5 13h6l-1 8 8-11h-6z"]]),
    ["LED Colours", ambient ? "Light Colours" : "RPM Colours", "A colour for each light", "M12 3c4 5 6 8 6 11a6 6 0 0 1-12 0c0-3 2-6 6-11z"],
    ...(ambient ? [["Bluetooth Devices", "Bluetooth Devices", "Strips, here or on a server", "M7 8l10 8-5 5V3l5 5L7 16"]] : []),
    ...(buttons ? [["Buttons", "Buttons", "Colours and animation", "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z"]] : []),
  ]);
  const QUICK = ["#FF2D3D", "#FF7A00", "#FFD400", "#22D060", "#00DDFF", "#2F6BFF", "#8B5CF6", "#FF2FB0", "#FFFFFF"];
  // Only these effects draw with the second colour.
  const TWO_COLOUR = ["Alternating", "Colour Wipe", "Custom Gradient", "Colour drift", "Alternating fade"];
  // Compare by value: the order of keys changes when a preset is loaded.
  const stable = (value: object) => JSON.stringify(value, (_, item) => item && typeof item === "object" && !Array.isArray(item)
    ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b))) : item);
  const dirty = $derived(!!draft && !!view && stable(draft) !== stable(view.settings));

  // The room lights take every change as it is made, so there is nothing to
  // press. A dragged slider is sent a few times a second on the way.
  let sent = "";
  let liveTimer: number | undefined;
  const wanted = $derived(draft ? stable(draft) : "");
  function saveLive() {
    window.clearTimeout(liveTimer);
    liveTimer = undefined;
    applying = applying.then(async () => {
      if (!draft || !view) return;
      const settings = $state.snapshot(draft);
      const next = stable(settings);
      if (next === sent || next === stable(view.settings)) return;
      sent = next;
      try {
        await invoke("save_rgb", { settings, ambient, replay: false });
        view.settings = settings;
        error = "";
      } catch (reason) { sent = ""; error = String(reason); }
    });
  }
  $effect(() => {
    if (ambient && wanted && dirty && liveTimer === undefined) liveTimer = window.setTimeout(saveLive, 150);
  });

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
      const found = await invoke<Buttons | null>("get_wheel_buttons");
      // Left alone when nothing changed, so an edit under way is not reset.
      if (JSON.stringify(found) !== JSON.stringify($state.snapshot(buttons))) buttons = found;
      rig.buttons = found;
      rig.buttonsRim = rim;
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
    return () => {
      statusTimer?.(); previewTimer?.(); buttonTimer?.(); optionsTimer?.();
      // Leaving the page must not lose the last change.
      if (liveTimer !== undefined) saveLive();
    };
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
      const caps = buttons
        ? await invoke<number[][]>("preview_buttons", { settings, seconds, colours: $state.snapshot(buttons.colours), boot: bootStart !== null })
        : [];
      if (previewEffect && setRules) settings.telemetry_effects = $state.snapshot(setRules);
      const frame = await invoke<number[][]>("preview_rgb", {settings, boot: bootStart !== null,
        seconds, ambient,
        count: ambient ? roomCount : 10, previewRpm, previewSignal, previewEffect});
      if (playing && version === previewVersion) {
        pixels = frame;
        buttonPixels = caps;
        // Something being tried out plays on the hardware as well as here.
        const starting = bootStart !== null && now - bootStart < (startupLength(own.startup) + 1) * 1000;
        const flashing = previewRpm !== null && now - previewStart < 6000;
        if (starting || flashing || previewSignal !== null) {
          await onWheel(frame, starting ? caps : []).then(() => tryProblem = "", (reason) => tryProblem = String(reason));
        }
      }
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
      count: ambient ? roomCount : 10,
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

  // Menus show on the hardware what they draw.
  const onWheel = $derived(ambient
    ? (frame: number[][]) => invoke("show_on_lights", { frame })
    : (rim: number[][], buttons: number[][]) => invoke("show_on_wheel", { rim: rim.length ? rim : null, buttons: buttons.length ? buttons : null }));
  const WHEEL_NOTE = $derived(`This is playing on your ${ambient ? "lights" : "wheel"} too. Nothing changes until you choose it.`);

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
    tryProblem = "";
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

{#snippet colour(label: string, key: "primary" | "secondary" | "startup_primary" | "startup_secondary" | "redline_colour")}
  <div class="colour" role="group" aria-label={label}>
    <span>{label}</span>
    <div class="dots">
      {#each QUICK as hex (hex)}
        <button style:--dot={hex} class:on={draft![key].toUpperCase() === hex} aria-label={`${label} ${hex}`} title={hex} onclick={() => draft![key] = hex}></button>
      {/each}
      <input type="color" aria-label={`Custom ${label.toLowerCase()}`} title="Any colour" bind:value={draft![key]} />
    </div>
  </div>
{/snippet}

{#snippet option(label: string, about: string, checked: boolean, set: (on: boolean) => void, disabled = false)}
  <label class="toggle">
    <span><strong>{label}</strong>{#if about}<small>{about}</small>{/if}</span>
    <input type="checkbox" {checked} {disabled} onchange={(event) => set(event.currentTarget.checked)} />
  </label>
{/snippet}

{#snippet level(label: string, value: number, min: number, max: number, step: number, shown: string, set: (value: number) => void, scale = 1)}
  <label class="level">
    <span>{label}</span>
    <b use:typed={scale}>{shown}</b>
    <input type="range" {min} {max} {step} {value} style="--fill:{(value - min) / (max - min) * 100}%" oninput={(event) => set(Number(event.currentTarget.value))} />
  </label>
{/snippet}

<div class="studio">
  {#if view && draft}
    <section class="stage" class:room={ambient}>
      <div class="stage-head">
        <span class="pill" class:live={draft.enabled && hardwareAvailable && !/unavailable/i.test(view.status)} class:warn={/unavailable/i.test(view.status)} role="status">{hardwareAvailable ? view.status : "Preview Only on This System"}</span>
        <div class="stage-actions">
          {#if ambient && !view.lights}
            <label class="count">Lights <input type="number" min="1" max="32" step="1" bind:value={ambientPreviewCount}
              oninput={() => previewVersion += 1} /></label>
          {/if}
          <button onclick={() => {
            if (playing) { previewVersion += 1; playing = false; } else { resetPreview(); }
          }}>{playing ? "Pause Preview" : "Resume Preview"}</button>
          <label class="power">Send to {ambient ? "Lights" : "Wheel"} <input type="checkbox" bind:checked={draft.enabled} disabled={!hardwareAvailable} /></label>
        </div>
      </div>

      {#if ambient}
        <div class="scene" aria-label="Lighting Preview">
          <div class="wall" aria-hidden="true">
            {#each pixels as pixel}<span style:--led={`rgb(${pixel.join(",")})`}></span>{/each}
          </div>
          <div class="monitor" aria-hidden="true"></div>
          <div class="strip">
            {#each pixels as pixel}<span style:--led={`rgb(${pixel.join(",")})`}></span>{/each}
          </div>
        </div>
      {:else}
        <div class="dash" aria-label="Lighting Preview">
          <div class="revs">
            {#each pixels as pixel}<span style:--led={`rgb(${pixel.join(",")})`}></span>{/each}
          </div>
          {#if buttonPixels.length}
            <div class="caps" aria-label="Button Preview">
              {#each buttonPixels as pixel}<i style:--led={`rgb(${pixel.join(",")})`}></i>{/each}
            </div>
          {/if}
        </div>
      {/if}
    </section>

    <div class="workspace" class:wide={tab === "Buttons"}>
      <nav aria-label="Lighting Sections" class="rail">
        {#each tabs as [name, label, about, icon] (name)}
          <button class:chosen={tab === name} aria-pressed={tab === name} onclick={() => { tab = name; resetPreview(); }}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d={icon} /></svg>
            <span><strong>{label}</strong><small>{about}</small></span>
          </button>
        {/each}
      </nav>

      <div class="content">
        {#if tab === "Buttons" && buttons && options}
          <div class="cards buttons-grid">
            {#key buttons.model}
              <WheelButtons {buttons} {options} {apply} bind:draft={() => draft!, (value) => (draft = value)} onSaved={(saved) => (buttons = rig.buttons = saved)} />
            {/key}
          </div>
        {:else if tab === "Standby"}
          <div class="cards">
            <section class="card">
              <h2>Effect</h2>
              <EffectPicker label="Effect" title="Idle Effect" onShow={onWheel} note={WHEEL_NOTE} value={draft.effect} items={named(view.effects, info.IDLE, options?.random_effects)} frame={idleFrame} settings={idleSettings} onPick={(value) => apply({ effect: String(value) })} />
              <button onclick={resetPreview}>Play From the Start</button>
            </section>
            <section class="card">
              <h2>Colours</h2>
              {@render colour("Primary", "primary")}
              {#if TWO_COLOUR.includes(draft.effect)}{@render colour("Secondary", "secondary")}{/if}
              {#if options?.random_effects.includes(draft.effect) && draft.random_colours}<p class="note">Random colours are on for this effect, so these are not used.</p>{/if}
            </section>
            <section class="card">
              <h2>Motion and Brightness</h2>
              {@render level("Brightness", draft.brightness, 0, 100, 1, `${draft.brightness}%`, (value) => draft!.brightness = value)}
              {#if !["Static", "LED Off"].includes(draft.effect)}
                {@render level("Speed", draft.speed, 0.1, 5, 0.1, `${draft.speed.toFixed(1)}×`, (value) => draft!.speed = value)}
                {@render level("Effect Strength", draft.intensity, 0, 1, 0.05, `${Math.round(draft.intensity * 100)}%`, (value) => draft!.intensity = value, 100)}
              {/if}
              {#if draft.effect === "Comet" || draft.effect === "Meteor"}
                {@render level("Tail Length", draft.trail, 1, 10, 1, `${draft.trail}`, (value) => draft!.trail = value)}
              {/if}
              {@render option("Reverse Direction", "Runs the effect the other way.", draft.reverse, (on) => draft!.reverse = on)}
              {@render option("Repeat", "Off plays it for a few seconds, then holds.", draft.repeat, (on) => draft!.repeat = on)}
            </section>
          </div>
        {:else if tab === "Startup"}
          <div class="cards">
            <section class="card">
              <h2>Animation</h2>
              <EffectPicker label="Animation" title="Startup Animation" value={own.startup} items={named(view.startup, info.STARTUP)} frame={startupFrame} below={buttons ? buttonStartupFrame : undefined}
                settings={startupSettings} onPick={(value) => pickStartup({ startup: String(value) })}
                onShow={onWheel} note={WHEEL_NOTE} />
              <p class="note">{buttonsRim ? `Saved for your ${buttonsRim} wheel. The lights${buttons ? " and buttons" : ""} play it together, then hold green when all is well, amber or red if not.` : "It ends green when all is well, amber or red if not."}</p>
              {#if own.startup === "Custom Startup Sequence"}<label class="area">Sequence <textarea rows="3" bind:value={draft.startup_sequence} aria-label="Custom startup sequence"></textarea></label>{/if}
              {#if ambient}{@render option("Start With the Wheel", "Plays at the same time as the wheel’s startup.", draft.synchronize_startup, (on) => draft!.synchronize_startup = on)}{/if}
              <div class="actions">
                <button onclick={() => { resetPreview(); bootStart = performance.now(); }}>Preview Startup</button>
                <button class="primary" onclick={() => save(true)} disabled={saving || !draft.enabled || !hardwareAvailable}>Save and Play on Hardware</button>
              </div>
              {#if hardwareAvailable && !draft.enabled}<p class="note">Turn on “Send to {ambient ? "Lights" : "Wheel"}” above to play it on your lights.</p>{/if}
            </section>
            <section class="card">
              <h2>Colours</h2>
              {@render colour("Primary", "startup_primary")}
              {@render colour("Secondary", "startup_secondary")}
            </section>
            <section class="card">
              <h2>Speed and Brightness</h2>
              {@render level("Brightness", draft.startup_brightness, 0, 100, 1, `${draft.startup_brightness}%`, (value) => draft!.startup_brightness = value)}
              {@render level("Speed", draft.startup_speed, 0.1, 5, 0.1, `${draft.startup_speed.toFixed(1)}×`, (value) => draft!.startup_speed = value)}
            </section>
          </div>
        {:else if tab === "RPM & Limiter"}
          <div class="cards">
            <section class="card">
              <h2>Rev Lights</h2>
              {@render option("Follow the Game", "Switches to revs in supported games.", draft.telemetry, (on) => draft!.telemetry = on)}
              <label class="entry">Idle RPM <input type="number" min="0" max="49999" bind:value={draft.idle_rpm}/></label>
              <label class="entry">Fallback Maximum RPM <input type="number" min="500" max="50000" bind:value={draft.max_rpm}/></label>
              <p class="note">The fallback is only used when a game does not send the engine’s maximum.</p>
            </section>
            <section class="card">
              <h2>Redline Flash</h2>
              {@render option("Flash at Redline", "", draft.redline_flash, (on) => draft!.redline_flash = on)}
              {#if draft.redline_flash}
                {#if options}
                  <EffectPicker label="Flash Style" title="Redline Flash" onShow={onWheel} note={WHEEL_NOTE} value={draft.redline_style} items={numbered(options.limiters, info.LIMITERS)} frame={limiterFrame} settings={limiterSettings} onPick={(value) => apply({ redline_style: Number(value) })} />
                {/if}
                {#if draft.redline_style === 1}{@render colour("Flash Colour", "redline_colour")}{/if}
                {@render level("Flash Speed", draft.flash_speed, 0.25, 3, 0.25, `${draft.flash_speed.toFixed(2)}×`, (value) => draft!.flash_speed = value)}
                {@render level("Flash Brightness", draft.flash_intensity, 0, 1, 0.05, `${Math.round(draft.flash_intensity * 100)}%`, (value) => draft!.flash_intensity = value, 100)}
                {@render level("Flash From", draft.redline_percent, 1, 100, 1, `${draft.redline_percent}%`, (value) => draft!.redline_percent = value)}
                <button disabled={!draft.telemetry} onclick={() => {
                  if (!draft) return;
                  resetPreview();
                  previewRpm = Math.ceil(draft.max_rpm * draft.redline_percent / 100);
                  previewStart = performance.now();
                }}>Preview Redline Flash</button>
                {#if !draft.telemetry}<p class="note">Turn on “Follow the Game” to preview the flash.</p>{/if}
              {/if}
            </section>
          </div>
        {:else if tab === "Indicators"}
          <div class="cards">
            <section class="card">
              <h2>Turn Signals</h2>
              {@render option("Show Game Indicators", "", draft.indicators, (on) => draft!.indicators = on)}
              {@render option("Indicators First", ambient ? "Keeps the strip dark between flashes." : "Reserves the signalling side. The other side still shows revs.", draft.indicator_priority, (on) => draft!.indicator_priority = on)}
              {@render level("Brightness", draft.indicator_brightness, 0, 100, 1, `${draft.indicator_brightness}%`, (value) => draft!.indicator_brightness = value)}
              <div class="actions">
                {#each [["left", "Preview Left"], ["right", "Preview Right"], ["hazard", "Preview Hazards"]] as [side, label] (side)}
                  <button class:chosen={previewSignal === side} onclick={() => { const next = previewSignal === side ? null : side; resetPreview(); previewSignal = next; }}>{label}</button>
                {/each}
              </div>
              <p class="note">ATS and ETS2 send live indicator timing.</p>
            </section>
            {#if !ambient && options}
              <section class="card">
                <h2>Animation</h2>
                <EffectPicker label="Animation" title="Indicator Animation" onShow={onWheel} note={WHEEL_NOTE} value={draft.indicator_animation} items={numbered(options.indicators, info.INDICATORS)} frame={indicatorFrame} settings={indicatorSettings} onPick={(value) => apply({ indicator_animation: Number(value) })} />
                {@render level("LEDs per Side", draft.indicator_leds, 1, 5, 1, `${draft.indicator_leds}`, (value) => draft!.indicator_leds = value)}
                <label class="entry">Direction <select bind:value={draft.indicator_outside_in}><option value={false}>Centre to Outside</option><option value={true}>Outside to Centre</option></select></label>
                {#if draft.indicator_animation !== 0}
                  {@render level("Animation Length", draft.indicator_duration_ms, 100, 450, 10, `${draft.indicator_duration_ms} ms`, (value) => draft!.indicator_duration_ms = value)}
                  {@render option("Match the Truck’s Blink", "Uses the truck’s own blink length.", draft.indicator_adaptive, (on) => draft!.indicator_adaptive = on)}
                  {@render option("Flash at the End", "Flashes the whole side as it finishes.", draft.indicator_end_flash, (on) => draft!.indicator_end_flash = on)}
                {/if}
              </section>
            {/if}
          </div>
        {:else if tab === "Effects" && options}
          <section class="card">
            <EffectsPanel onShow={onWheel} bind:editing={effectSet} bind:sets={draft.effect_sets}
              bind:rules={() => setRules ?? draft!.telemetry_effects, (next) => { if (setRules) draft!.effect_sets[effectSet] = next; else draft!.telemetry_effects = next; }}
              bind:previewing={previewEffect} {options} buttonColours={buttons?.colours ?? []} telemetryOn={draft.telemetry} {patternFrame} {apply} />
          </section>
        {:else if tab === "Bluetooth Devices"}
          <div class="cards">
            <RgbBridge />
            <section class="card">
              <h2>This PC’s Bluetooth</h2>
              {@render option("Connect Automatically", "Joins compatible Bluetooth lights when it finds them.", draft.auto_connect_lights, (on) => draft!.auto_connect_lights = on, !hardwareAvailable)}
              <label class="area">Extra Bluetooth Addresses
                <textarea rows="4" bind:value={draft.devices} disabled={!hardwareAvailable} placeholder="AA:BB:CC:DD:EE:FF"></textarea>
              </label>
            </section>
          </div>
        {:else}
          <section class="card">
            <h2>{ambient ? "Light Colours" : "RPM Colours"}</h2>
            <div class="palette">
              {#each draft.wheel_palette as hex, index}
                <label style:--led={hex}><input type="color" bind:value={draft.wheel_palette[index]} />LED {index + 1}</label>
              {/each}
            </div>
            {@render option("Use in Static Idle", "The Static effect shows these colours.", draft.palette_in_standby, (on) => draft!.palette_in_standby = on)}
            {@render option("Use for Rev Lights", "The live RPM bar uses these colours.", draft.palette_in_telemetry, (on) => draft!.palette_in_telemetry = on)}
          </section>
        {/if}
      </div>

      {#if tab !== "Buttons"}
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
          {@render option(`Follow the Rig Preset`, `Takes its ${ambient ? "ambient lighting" : "wheel colours"}.`, draft.follow_rig_preset, (on) => draft!.follow_rig_preset = on)}
        </aside>
      {/if}
    </div>

    {#if message || (dirty && !ambient)}
      <footer class="savebar">
        <span class:dirty={dirty && !ambient} role="status">{message || "Unsaved changes"}</span>
        {#if !ambient}
          <button onclick={reloadSaved} disabled={saving || !dirty}>Discard</button>
          <button class="primary" onclick={() => save(false)} disabled={saving || !dirty}>Save Changes</button>
        {/if}
      </footer>
    {/if}
  {/if}
  {#if error || tryProblem}<p class="error" role="alert">{error || tryProblem}</p>{/if}
</div>

<style>
  .sides { display: flex; align-items: center; gap: 8px; }
  .sides span { margin-inline-end: auto; font-size: 13.5px; }
  .sides button.chosen { border-color: transparent; background: linear-gradient(135deg, var(--kmd-accent-1), var(--kmd-accent-3)); color: #fff; }
  .studio { display: flex; flex: 1; flex-direction: column; gap: 10px; min-width: 0; }

  /* The preview: a dash for the wheel, a lit room for the strips. */
  .stage { display: grid; gap: 14px; padding: 14px 16px 18px; border-radius: 12px; background: radial-gradient(60% 110% at 50% 115%, color-mix(in srgb, var(--kmd-glow) 14%, transparent), transparent 70%), color-mix(in srgb, var(--kmd-ink) 4%, transparent); }
  .stage-head, .stage-actions { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 12px; }
  .stage-head .pill { white-space: normal; }
  .count, .power { display: flex; align-items: center; gap: 10px; color: var(--kmd-muted); }
  .count input { width: 72px; }
  .dash { justify-self: center; display: grid; gap: 18px; width: min(820px, 100%); padding: 18px 34px 22px; border: 1px solid rgba(255, 255, 255, 0.09); border-radius: 34px 34px 90px 90px; background: linear-gradient(180deg, #171a22, #06070a); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.07), 0 24px 40px -24px #000; }
  .revs { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 8px; min-height: 46px; align-items: center; padding: 0 14px; border-radius: 14px; background: #020305; }
  .revs span { height: 20px; border-radius: 6px; background: var(--led); box-shadow: 0 0 22px 0 var(--led); }
  .caps { display: flex; flex-wrap: wrap; justify-content: center; gap: 14px; }
  .caps i { width: 34px; height: 34px; border-radius: 50%; border: 3px solid #05060a; background: var(--led); box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.14), 0 0 20px -2px var(--led), inset 0 5px 8px rgba(255, 255, 255, 0.22); }
  .scene { position: relative; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; height: 190px; overflow: hidden; border-radius: 12px; background: #040508; }
  .wall, .strip { display: flex; align-self: stretch; }
  .wall { position: absolute; inset: 0; }
  .wall span { flex: 1; background: radial-gradient(75% 90% at 50% 100%, var(--led), transparent 72%); opacity: 0.6; mix-blend-mode: screen; transform: scaleX(1.8); }
  .monitor { position: relative; width: min(330px, 46%); height: 128px; margin-bottom: 22px; border: 3px solid #1b1e27; border-radius: 8px; background: linear-gradient(160deg, #12141b, #07080b 60%); box-shadow: 0 0 30px #000a; }
  .monitor::after { content: ""; position: absolute; left: 50%; top: 100%; width: 70px; height: 20px; transform: translateX(-50%); background: #14161d; clip-path: polygon(30% 0, 70% 0, 100% 100%, 0 100%); }
  .strip { position: relative; gap: 6px; padding: 0 18px 8px; }
  .strip span { flex: 1; height: 8px; border-radius: 99px; background: var(--led); box-shadow: 0 0 16px 1px var(--led); }

  /* Sections down the left, settings in the middle, presets on the right. */
  .workspace { display: grid; flex: 1; grid-template-columns: 236px minmax(0, 1fr) 290px; gap: 10px; align-items: stretch; }
  .workspace.wide { grid-template-columns: 236px minmax(0, 1fr); }
  .rail, .content, .presets { min-width: 0; }
  .rail { display: flex; flex-direction: column; gap: 4px; padding: 6px; border-radius: 8px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); }
  .rail button { display: flex; align-items: center; gap: 12px; padding: 10px 12px; text-align: start; background: transparent; border: 1px solid transparent; box-shadow: none; }
  .rail button span { display: grid; min-width: 0; }
  .rail strong { font-size: 13.5px; }
  .rail small { color: var(--kmd-muted); font-size: 11.5px; font-weight: 400; white-space: normal; }
  .rail svg { flex: none; width: 20px; height: 20px; fill: none; stroke: var(--kmd-muted); stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
  .rail button.chosen { border-color: color-mix(in srgb, var(--kmd-glow) 45%, transparent); background: color-mix(in srgb, var(--kmd-glow) 14%, transparent); }
  .rail button.chosen svg { stroke: var(--kmd-accent); }
  .content { display: grid; }
  .cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr)); gap: 10px; align-items: stretch; }
  .buttons-grid { grid-template-columns: repeat(auto-fit, minmax(min(100%, 520px), 1fr)); }
  .card { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .card h2 { font-size: 15px; padding-bottom: 10px; border-bottom: 1px solid var(--kmd-stroke); }
  .card > button { align-self: flex-start; }
  .note { color: var(--kmd-muted); font-size: 12.5px; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .actions button.chosen { background: var(--ember); color: var(--kmd-accent-ink); }

  .level { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 8px 12px; align-items: center; }
  .level b { font-family: var(--font-numeric); color: var(--kmd-accent); text-align: end; }
  .level input { grid-column: 1 / -1; width: 100%; margin: 0; }
  .toggle { display: flex; align-items: center; justify-content: space-between; gap: 14px; }
  .toggle span { display: grid; gap: 2px; min-width: 0; }
  .toggle strong { font-weight: 600; }
  .toggle small { color: var(--kmd-muted); font-size: 12px; }
  .toggle input { flex: none; }
  .entry { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .entry input { width: 110px; }
  .area { display: grid; gap: 6px; }
  .area textarea { width: 100%; resize: vertical; }
  .colour { display: grid; gap: 8px; }
  .dots { display: flex; flex-wrap: wrap; align-items: center; gap: 9px; }
  .dots button { width: 28px; height: 28px; padding: 0; border-radius: 50%; border: 2px solid transparent; background: var(--dot); }
  .dots button:hover:not(:disabled) { background: var(--dot); transform: scale(1.12); }
  .dots button.on { border-color: var(--kmd-surface); box-shadow: 0 0 0 2px var(--kmd-ink), 0 0 14px var(--dot); }
  .dots input { width: 46px; height: 30px; padding: 2px; }

  .palette { display: grid; grid-template-columns: repeat(auto-fit, minmax(74px, 1fr)); gap: 12px; }
  .palette label { display: grid; justify-items: center; gap: 6px; font-size: 12px; color: var(--kmd-muted); }
  .palette input { width: 100%; height: 74px; border-radius: 12px; box-shadow: 0 0 22px -6px var(--led); }

  .stack { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--kmd-muted); }
  .stack select, .stack input { width: 100%; font-size: 14px; color: var(--kmd-text); }
  .presets > button { align-self: stretch; }
  .presets .toggle { padding-top: 14px; border-top: 1px solid var(--kmd-stroke); }
  .favourite-preset { display: flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--kmd-muted); }
  .savebar { position: sticky; bottom: 0; z-index: 2; display: flex; align-items: center; gap: 10px; padding: 11px 16px; border-radius: 10px; border: 1px solid var(--kmd-stroke); background: var(--kmd-navigation); }
  .savebar span { flex: 1; color: var(--kmd-muted); font-size: 12.5px; }
  .savebar span.dirty { color: var(--kmd-warning); }
  .error { color: var(--kmd-warning); }

  @media (max-width: 1280px) {
    .workspace, .workspace.wide { grid-template-columns: 200px minmax(0, 1fr); }
    .presets { grid-column: 2; }
  }
  @media (max-width: 820px) {
    .workspace, .workspace.wide { grid-template-columns: minmax(0, 1fr); }
    .presets { grid-column: 1; }
    .rail { flex-direction: row; flex-wrap: wrap; }
    .rail small { display: none; }
  }
</style>

<script lang="ts">
  import { briefly } from "../briefly.svelte";
  import { forget, keyOf } from "../device-status.svelte";
  import { typed } from "../typed-value";
  import DeviceHeader from "../components/DeviceHeader.svelte";
  import Spinner from "../components/Spinner.svelte";
  import DeviceSettings from "../components/DeviceSettings.svelte";
  import WheelControls from "../components/WheelControls.svelte";
  import { settingsRead } from "../rig-cache.svelte";
  import Equaliser from "../components/Equaliser.svelte";
  import InfoTip from "../components/InfoTip.svelte";
  import ForceCurve from "../components/ForceCurve.svelte";
  import LiveWheel from "../components/LiveWheel.svelte";
  import PresetMenu, { type Preset } from "../components/PresetMenu.svelte";
  import Vibration from "../components/Vibration.svelte";
  import { baseTemperatures, bandOf, type BaseHealth } from "../temperatures";
  import { degreesOf, speedOf, temperature, temperatureUnit, units as shownUnits } from "../units.svelte";
  import { every, ui } from "../ui.svelte";
  import { privacy } from "../privacy.svelte";
  import { keep, recall } from "../page-cache";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type ApplyStatus = { state: string; message: string };
  type Base = { id: string; name: string; model: string; port: string | null; kind: string; manufacturer: string; firmware?: string | null };
  type Control = { key: string; label: string; min: number; max: number; unit: string; group: string };
  type Settings = { controls: Control[]; profile_id: string; profile_name: string; values: Record<string, number>; can_update: boolean };
  type Presets = {
    profiles: Preset[]; follow_game: boolean; deleted: number; active_by_category: Record<string, string>;
    assignments_by_category: Record<string, Record<string, string>>;
    followed: { id: string; game: string; reason: "binding" | "favourite" | "moza" } | null;
  };
  const REASONS = { binding: "your game binding", favourite: "your favourite", moza: "Moza Racing's preset" };

  const TABS = [["basic", "Basic"], ["curve", "Curve & Equaliser"], ["vibration", "Vibration"], ["base", "Base Settings"]] as const;
  // What the base itself accepts, where that is narrower than a preset can hold.
  const LIMITS: Record<string, [number, number]> = {
    maximumSteeringAngle: [90, 2700], maximumGameSteeringAngle: [90, 2700],
    maximumTorque: [50, 100], naturalInertiaV2: [100, 500],
  };
  const SOFT_STOP: [string, number][] = [["Soft", 56], ["Middle", 78], ["Hard", 100]];
  const RANGES = ["maximumSteeringAngle", "maximumGameSteeringAngle"];
  // What MOZA rates each base for, in newton metres.
  const PEAK_TORQUE: Record<string, number> = { R3: 3.9, R5: 5.5, R9: 9, R12: 12, R16: 16, R21: 21, R25: 25 };
  // The sliders that are a share of that.
  const IN_TORQUE = ["gameForceFeedbackStrength", "maximumTorque"];
  // Left off the Base settings tab, as the other tabs show them.
  const ELSEWHERE = /^(softStrength|softStiffness|softRetain|temperatureStrategy|protection|protectionMode|wheelInertia|forceFeedback|road|interpolation|eq\d|curve.*|game(?!Compat).*)$/;
  // Kept on the base, shown in the column each belongs to.
  const BESIDE: Record<string, string[]> = {
    softLimitStrength: ["temperatureStrategy", "softStiffness", "softRetain"],
    Safety: ["forceFeedback", "protection", "protectionMode", "wheelInertia"],
  };
  type OnBase = {
    key: string; label: string; min: number; max: number; step: number; unit: string;
    choices: { label: string; value: number }[]; value: number | null; warning: string | null;
  };

  type Kept = { devices: Base[]; baseId: string; settings: Settings | null; presets: Presets | null; health: BaseHealth | null };
  const last = recall<Kept>("wheelbase");

  let devices = $state<Base[]>(last?.devices ?? []);
  let bases = $derived(devices.filter((item) => item.kind === "wheelbase"));
  let rim = $derived(devices.find((item) => item.kind === "wheel"));
  let baseId = $state(last?.baseId ?? "");
  let base = $derived(bases.find((item) => item.id === baseId) ?? bases[0]);
  let moza = $derived(base?.manufacturer === "MOZA");
  // Nothing for a base whose model is not known, rather than a guess.
  let peak = $derived(moza ? PEAK_TORQUE[base?.name.match(/\bR\d+\b/)?.[0] ?? ""] : undefined);
  let settings = $state<Settings | null>(last?.settings ?? null);
  let presets = $state<Presets | null>(last?.presets ?? null);
  let values = $state<Record<string, number>>({ ...last?.settings?.values });
  let health = $state<BaseHealth | null>(last?.health ?? null);
  let hardware = $state<ApplyStatus | null>(null);
  let tab = $state<(typeof TABS)[number][0]>("basic");
  let saving = $state(false);
  let loading = $state(!last);
  let error = $state("");
  let message = $state("");
  briefly(() => message, () => message = "");
  let live = $state("");
  let name = $state("");
  let author = $state("");
  // The signed-in display name, or whatever was typed last time.
  let me = $state(localStorage.getItem("presetAuthor") ?? "");
  let account = $state("");
  let saveDialog: HTMLDialogElement;
  let modified = $derived(settings && Object.keys(values).some((key) => values[key] !== settings?.values[key]));
  // The base's own presets, plus whatever is selected so it never disappears.
  let listed = $derived(presets?.profiles.filter((profile) =>
    profile.category === "wheelbase" || profile.id === settings?.profile_id) ?? []);
  let temperatures = $derived(baseTemperatures(health));
  let followed = $derived(presets?.followed ?? null);

  $effect(() => keep<Kept>("wheelbase", { devices, baseId, settings, presets, health }));

  // These are kept on the base, not in presets, so they are read and written by themselves.
  let onBase = $state<OnBase[]>([]);
  const shownBase = $derived(moza && (tab === "basic" || tab === "curve") ? base?.id : undefined);
  $effect(() => { if (shownBase) void readBase(shownBase); });

  async function readBase(id: string) {
    const known = settingsRead[id]?.settings;
    if (known) onBase = structuredClone(known) as OnBase[];
    try { onBase = (await invoke<{ settings: OnBase[] }>("read_device_settings", { id })).settings; }
    catch (reason) { onBase = []; error = String(reason); }
  }

  // Follows changes made elsewhere, such as in MOZA's phone app. It borrows the port the wheel's
  // lights use, so it rests during a game and while the window is not being looked at.
  let following = false;
  // A preset just loaded or saved takes a moment to reach the base.
  let quietUntil = 0;
  // The last reading. Only a change seen happening is saved, never a difference that was already there.
  let seen: Record<string, number> | null = null;

  async function followBase() {
    const id = shownBase;
    const busy = () => saving || loading || sending || saveDialog.open || Date.now() < quietUntil || hardware?.state === "applying";
    // After a break there is nothing to compare with, so start again.
    if (ui.gaming || ui.hidden || document.hidden) { seen = null; return; }
    if (following || !id || busy() || document.querySelector("dialog[open]")) return;
    following = true;
    try {
      const found = await invoke<Record<string, number>>("read_wheelbase_live", { deviceId: id });
      const settingsNow = await invoke<{ settings: OnBase[] }>("read_device_settings", { id });
      // Anything done here while the base was answering wins.
      if (busy() || id !== shownBase || !sent) return;
      onBase = settingsNow.settings;
      const before = seen;
      const untouched = !modified;
      const elsewhere: Record<string, number> = {};
      seen = found;
      for (const [key, value] of Object.entries(found)) {
        // Still on its way to the base, or only rounded differently by it.
        if (values[key] === undefined || values[key] !== sent[key] || Math.abs(values[key] - value) <= (RANGES.includes(key) ? 1 : 0)) continue;
        sent[key] = value;
        values[key] = value;
        if (!before || before[key] === undefined || before[key] === value) fromBase[key] = value;
        if (before && before[key] !== undefined && before[key] !== value) elsewhere[key] = value;
      }
      // The base already holds these, so they are only saved. Edits of your own are left for you to save.
      if (untouched && settings?.can_update && Object.keys(elsewhere).length) await keepFromBase(elsewhere);
    } catch { seen = null; /* Pit House or another tool has the port: try again shortly. */ }
    finally { following = false; }
  }

  async function write(setting: OnBase, value: number) {
    const id = base!.id;
    // A refused or cancelled change puts the control back to what the base holds.
    if (setting.warning && !window.confirm(setting.warning)) { await readBase(id); return; }
    await run(async () => {
      try {
        setting.value = await invoke<number>("write_device_setting", { id, key: setting.key, value });
        message = `${setting.label} saved on the base.`;
      } catch (reason) { await readBase(id); throw reason; }
    });
  }

  // What the base was last sent, so only real changes go to it.
  let sent: Record<string, number> | null = null;
  let timer = 0;
  let sending = false;

  $effect(() => {
    $state.snapshot(values);
    window.clearTimeout(timer);
    timer = window.setTimeout(push, 250);
  });

  async function push() {
    if (!sent || !moza || !base) return;
    if (sending || saving) { timer = window.setTimeout(push, 250); return; }
    const changed = Object.fromEntries(Object.entries($state.snapshot(values)).filter(([key, value]) => sent![key] !== value));
    if (!Object.keys(changed).length) return;
    sending = true; live = "Sending to the base…"; error = "";
    try {
      const skipped = await invoke<string[]>("set_wheelbase_live", { deviceId: base.id, values: changed });
      live = skipped.length ? `The base did not take: ${skipped.join(", ")}` : "On the base";
    } catch (reason) { error = String(reason); live = ""; }
    // A refused value is not retried until it is moved again.
    sent = { ...sent, ...changed };
    sending = false;
  }

  onMount(() => {
    void initialize();
    const stop = every(2500, () => { if (!saving && !loading && !saveDialog.open) void refresh(); });
    const follow = every(3000, followBase);
    return () => { stop(); follow(); window.clearTimeout(timer); void autoSave(); };
  });

  async function initialize() {
    try {
      devices = await invoke<Base[]>(last ? "list_devices" : "scan_devices");
      await refreshPresets();
      await load();
      health = await invoke<BaseHealth | null>("get_base_health");
    } catch (reason) { error = String(reason); }
    finally { loading = false; }
    try {
      account = (await invoke<{ name: string } | null>("account_profile"))?.name ?? "";
      me = account || me;
    } catch { /* Signed out or offline: the name can be typed. */ }
  }

  async function keepFromBase(changed: Record<string, number>) {
    const next = { ...settings!.values, ...changed };
    try {
      await invoke("save_wheelbase_settings", { profileId: settings!.profile_id, deviceId: base?.id ?? "", values: next });
      settings!.values = next;
      message = `Saved the change made on the base to ${settings!.profile_name}.`;
      await refreshPresets();
    } catch (reason) { error = String(reason); }
  }

  async function refresh() {
    try {
      hardware = await invoke<ApplyStatus>("get_wheelbase_apply_status");
      health = await invoke<BaseHealth | null>("get_base_health");
      const previous = base?.id;
      const wasActive = presets?.active_by_category.wheelbase;
      devices = await invoke<Base[]>("list_devices");
      await refreshPresets();
      if (previous !== base?.id) {
        message = modified ? "The connected base changed. Unsaved adjustments were cleared." : "";
        await load();
      } else if (wasActive !== presets?.active_by_category.wheelbase) {
        // Follow game switched presets: show what is on the base now.
        message = modified ? "Follow game switched presets. Unsaved adjustments were cleared." : "";
        await load();
      }
    } catch (reason) { error = String(reason); }
  }

  async function refreshPresets() {
    presets = await invoke<Presets>("get_presets", { deviceId: base?.id ?? "" });
  }

  // Values taken from the base without being seen to change there. They are not written to the preset.
  let fromBase: Record<string, number> = {};
  let saveTimer = 0;
  let autoSaving = false;
  $effect(() => {
    $state.snapshot(values);
    window.clearTimeout(saveTimer);
    saveTimer = window.setTimeout(autoSave, 800);
  });

  async function autoSave() {
    window.clearTimeout(saveTimer);
    if (!settings?.can_update || !base) return;
    if (saving || loading || autoSaving) { saveTimer = window.setTimeout(autoSave, 500); return; }
    const profile = settings;
    const next: Record<string, number> = $state.snapshot(values);
    for (const [key, value] of Object.entries(fromBase)) if (next[key] === value) next[key] = profile.values[key];
    if (!Object.keys(next).some((key) => next[key] !== profile.values[key])) return;
    autoSaving = true;
    try {
      await invoke("save_wheelbase_settings", { profileId: profile.profile_id, deviceId: base.id, values: next });
      if (settings?.profile_id === profile.profile_id) settings.values = next;
      await refreshPresets();
    } catch (reason) { error = String(reason); }
    finally { autoSaving = false; }
  }

  // Only a built-in preset can be left with changes that would be lost.
  const discard = () => !modified || settings?.can_update || window.confirm("This built-in preset cannot be changed. Leave without using Save as New?");

  async function load(profileId?: string) {
    error = ""; live = "";
    try {
      const result = await invoke<Settings>("get_wheelbase_settings", { profileId, deviceId: base?.id ?? "" });
      quietUntil = Date.now() + 4000;
      seen = null;
      sent = { ...result.values };
      if (result.profile_id !== settings?.profile_id) { opened = { ...result.values }; fromBase = {}; }
      settings = result;
      values = { ...result.values };
    } catch (reason) { error = String(reason); }
  }

  async function pedalsOnly() {
    if (!base || !window.confirm(`Use ${base.name} just for its pedals? KimDog Controller will stop treating it as a wheel base. You can change it back on the Pedals page.`)) return;
    try {
      await invoke("set_pedals_only", { id: base.id, pedalsOnly: true });
      // Or it would stay on the bottom bar as an unplugged base.
      if (bases.filter((item) => item.name === base.name).length < 2) forget(keyOf(base));
      baseId = "";
      devices = await invoke<Base[]>("list_devices");
    } catch (reason) { error = String(reason); }
  }

  async function selectBase(select: HTMLSelectElement) {
    if (!discard()) { select.value = base?.id ?? ""; return; }
    await autoSave();
    sent = null;
    baseId = select.value;
    await refreshPresets();
    await load();
  }

  async function run(work: () => Promise<void>) {
    saving = true; error = ""; message = "";
    try { await work(); }
    catch (reason) { error = String(reason); }
    finally { saving = false; }
  }

  function pick(profileId: string) {
    if (profileId === settings?.profile_id || !discard()) return;
    // What was just moved is saved before another preset takes its place.
    void autoSave().then(() => run(async () => {
      await invoke("set_active_profile", { profileId });
      await load(profileId);
      await refreshPresets();
    }));
  }

  function remove(preset: Preset) {
    const note = preset.automatic_import ? "You can restore Moza Racing presets later." : "This cannot be undone.";
    if (!window.confirm(`Delete the preset "${preset.name}"? ${note}`)) return;
    void run(async () => {
      await invoke("delete_preset", { id: preset.id });
      await refreshPresets();
      if (preset.id === settings?.profile_id) await load();
      message = `Deleted ${preset.name}.`;
    });
  }

  const restore = () => run(async () => {
    await invoke("restore_presets");
    await refreshPresets();
    message = "Deleted Moza Racing presets are back.";
  });

  const follow = (enabled: boolean) => run(async () => {
    await invoke("set_follow_game", { enabled });
    await refreshPresets();
    if (!modified) await load();
  });

  const centre = () => run(async () => {
    await invoke("center_wheelbase");
    message = "The wheel's current position is now straight ahead.";
  });

  const restart = () => {
    if (!window.confirm("Restart the wheel base? Keep your hands clear of the wheel. It disconnects for a few seconds and then comes back.")) return;
    return run(async () => {
      await invoke("restart_wheelbase");
      message = "The wheel base is restarting.";
    });
  };

  async function rename(id: string, to: string, by: string) {
    await invoke("rename_preset", { id, name: to, author: by });
    await refreshPresets();
    if (settings?.profile_id === id) settings.profile_name = to.trim();
  }

  async function bind(id: string, games: string[]) {
    await invoke("set_preset_games", { id, games });
    await refreshPresets();
    if (!modified) await load();
  }

  async function save(newName?: string) {
    if (!settings) return;
    await run(async () => {
      const id = await invoke<string>("save_wheelbase_settings", {
        profileId: settings!.profile_id, newName, deviceId: base?.id ?? "", values: $state.snapshot(values), author: newName ? author.trim() : undefined,
      });
      await refreshPresets();
      await load(id);
      if (newName) localStorage.setItem("presetAuthor", author.trim());
      message = "Preset saved.";
    });
    if (saveDialog.open) saveDialog.close();
  }

  function set(key: string, value: number) {
    values[key] = value;
    // One range on screen: the base's limit and the game's full lock move together.
    if (RANGES.includes(key)) for (const other of RANGES) values[other] = value;
  }

  // The steering range is two values behind one control.
  const behind = (key: string) => key === "maximumSteeringAngle" ? RANGES : [key];
  // Changes save themselves, so a change means one since the preset was opened.
  let opened = $state<Record<string, number>>({});
  const changed = (key: string) => behind(key).some((part) => opened[part] !== undefined && values[part] !== opened[part]);
  let undoable = $derived(Object.keys(values).some((key) => opened[key] !== undefined && values[key] !== opened[key]));
  function revert(event: Event, key: string) {
    // Inside a label, the click must not also change the setting.
    event.preventDefault();
    event.stopPropagation();
    for (const part of behind(key)) values[part] = opened[part];
  }
  // A strength at zero is doing nothing, so it is shown more quietly.
  // The base flags each effect the running game is using. These are in the order it lists them.
  const GAME_EFFECTS = ["setGameSpringValue", "setGameDampingValue", "setGameInertiaValue", "setGameFrictionValue"];
  const off = (control: Control) => control.unit === "%" && control.max > 1 && values[control.key] === 0;
  const ABOUT: Record<string, string> = {
    Steering: "How far the wheel turns, and how fast.",
    "Soft Stop": "The cushion at the end of the steering range.",
    "Force Feedback": "How strong the forces are.",
    "Game Effects": "Scales the effects the game asks for.",
    "Mechanical Effects": "Feel added by the base, whatever the game sends.",
    Safety: "Protection and power. Kept on the base.",
  };

  const bounds = (control: Control) => LIMITS[control.key] ?? [control.min, control.max];
  const fill = (control: Control) => {
    const [low, high] = bounds(control);
    return `${Math.max(0, Math.min(1, (values[control.key] - low) / (high - low))) * 100}%`;
  };
  // Soft stop strength is saved in presets as a steering value, and has its own column.
  const groups = (names: string[]) => names.map((title) =>
    [title, settings?.controls.filter((control) =>
      control.key === "softLimitStrength" ? title === "Soft Stop" : control.group === title && control.key !== "maximumGameSteeringAngle") ?? []] as const);
</script>

{#snippet kept(keys: string[])}
  {#each keys as key (key)}
    {@const setting = moza ? onBase.find((item) => item.key === key) : undefined}
    {#if setting && setting.value !== null}
      {@const on = setting.choices.find((choice) => choice.label === "On")}
      {@const off = setting.choices.find((choice) => choice.label === "Off")}
      <div class="field">
        {#if setting.choices.length === 2 && on && off && key !== "forceFeedback"}
          <label class="setting"><span>{setting.label}<InfoTip setting={key} label={setting.label} /></span>
            <input type="checkbox" checked={setting.value === on.value} disabled={saving} onchange={(event) => write(setting, event.currentTarget.checked ? on.value : off.value)} /></label>
        {:else if setting.choices.length}
          <div class="setting"><span>{setting.label}<InfoTip setting={key} label={setting.label} /></span>
            <div class="quick">{#each setting.choices as choice (choice.value)}<button aria-pressed={setting.value === choice.value} disabled={saving} onclick={() => write(setting, choice.value)}>{choice.label}</button>{/each}</div>
          </div>
        {:else}
          <label class="setting" for={key}><span>{setting.label}<InfoTip setting={key} label={setting.label} /></span><output for={key} use:typed>{setting.value} {setting.unit}</output></label>
          <input id={key} type="range" min={setting.min} max={setting.max} step={setting.step} value={setting.value} disabled={saving}
            style="--fill:{(setting.value - setting.min) / (setting.max - setting.min) * 100}%"
            oninput={(event) => setting.value = Number(event.currentTarget.value)} onchange={(event) => write(setting, Number(event.currentTarget.value))} />
        {/if}
      </div>
    {/if}
  {/each}
{/snippet}

<!-- A span, not a button: a button inside a label would become the thing the label names. -->
{#snippet dot(control: Control)}
  {#if changed(control.key)}
    <span class="dot" role="button" tabindex="0" aria-label={`${control.label} is changed. Put back ${opened[control.key]} ${control.unit}`}
      title="Changed. Click to put back {opened[control.key]} {control.unit}"
      onclick={(event) => revert(event, control.key)}
      onkeydown={(event) => { if (event.key === "Enter" || event.key === " ") revert(event, control.key); }}></span>
  {/if}
{/snippet}

{#snippet used(control: Control)}
  {@const index = GAME_EFFECTS.indexOf(control.key)}
  {#if moza && index >= 0}
    {@const on = !!health?.effects?.[index]}
    <span class="state-dot used" class:connected={on} role="img" aria-label={on ? "The game is using this" : "Not used by a game right now"}
      title={on ? "The game is using this effect" : "Lights up when a game uses this effect"}></span>
  {/if}
{/snippet}

{#snippet fields(names: string[])}
  <div class="panels">
    {#each groups(names) as [title, controls] (title)}
      <section class="panel">
        <h2>{title === "Steering" ? "Steer Settings" : title}</h2>
        {#if ABOUT[title]}<p class="about">{ABOUT[title]}</p>{/if}
        {#if title === "Steering" && base}
          <div class="angle">
            <LiveWheel baseId={base.id} rimName={rim?.name} range={values.maximumSteeringAngle ?? null} numberOnly />
            {#if moza}<button class="primary" onclick={centre} disabled={saving}>Center</button>{/if}
          </div>
        {/if}
        {#each controls as control (control.key)}
          <div class="field" class:off={off(control)}>
            {#if control.key === "softLimitStrength"}
              <div class="setting"><span>{control.label}<InfoTip setting={control.key} label={control.label} />{@render dot(control)}</span>
                <div class="quick">{#each SOFT_STOP as [label, value] (label)}<button aria-pressed={values[control.key] === value} onclick={() => set(control.key, value)}>{label}</button>{/each}</div>
              </div>
            {:else if control.max === 1}
              <label class="setting"><span>{control.label}<InfoTip setting={control.key} label={control.label} />{@render dot(control)}</span><input type="checkbox" checked={values[control.key] === 1} onchange={(event) => set(control.key, Number(event.currentTarget.checked))} /></label>
            {:else}
              <label class="setting" for={control.key}><span>{@render used(control)}{control.label}<InfoTip setting={control.key} label={control.label} />{#if peak && IN_TORQUE.includes(control.key)}<em class="torque">{(peak * values[control.key] / 100).toFixed(1)} N·m</em>{/if}{#if control.unit === "km/h" && shownUnits.distance === "mi"}<em class="torque">{Math.round(speedOf(values[control.key]))} mph</em>{/if}{@render dot(control)}</span><output for={control.key} use:typed>{values[control.key]} {control.unit}</output></label>
              <input id={control.key} type="range" min={bounds(control)[0]} max={bounds(control)[1]} value={values[control.key]}
                oninput={(event) => set(control.key, Number(event.currentTarget.value))} style="--fill:{fill(control)}" />
              {#if control.key === "maximumSteeringAngle"}
                <div class="quick angles">{#each [360, 540, 720, 900, 1080, 1440, 1800, 2700] as angle (angle)}<button aria-pressed={values[control.key] === angle} onclick={() => set(control.key, angle)}>{angle}°</button>{/each}</div>
              {/if}
            {/if}
          </div>
          {#if control.key === "softLimitStrength"}{@render kept(BESIDE.softLimitStrength)}{/if}
        {/each}
        {@render kept(BESIDE[title] ?? [])}
        {#if title === "Steering" && moza}
          <div class="field">
            <div class="setting"><span>Wheelbase Soft Restart<InfoTip setting="softRestart" label="Wheelbase Soft Restart" /></span><button onclick={restart} disabled={saving || !base}>Restart</button></div>
          </div>
        {/if}
      </section>
    {/each}
  </div>
{/snippet}

{#if saving}<Spinner floating label="Working…" />{/if}

<div class="page device-page">
  {#if error}<p class="note error" role="alert">{privacy.text(error)}</p>{/if}
  {#if message}<p class="note success" role="status">{privacy.text(message)}</p>{/if}
  {#if hardware?.state === "failed"}<p class="note error" role="status">{hardware.message}</p>{/if}

  <DeviceHeader title="Base" kind="wheelbase" device={base ? { ...base, connected: true } : undefined}>
    {#snippet info()}
      {#each temperatures as reading (reading.label)}<span title="{bandOf(reading.celsius).name}. {reading.info}">{reading.short} <b style:color={bandOf(reading.celsius).colour}>{degreesOf(reading.celsius)}{temperatureUnit()}</b></span>{/each}
    {/snippet}
    {#snippet actions()}
      {#if bases.length > 1}
        <select aria-label="Connected Base" value={base?.id} onchange={(event) => selectBase(event.currentTarget)}>
          {#each bases as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
        </select>
        <button type="button" onclick={pedalsOnly}>Use for Pedals Only</button>
      {/if}
    {/snippet}
  </DeviceHeader>

    {#if base && !moza}
      <!-- Presets and tuning are stored the MOZA way, so other makes get only what they take. -->
      {#key base.id}<WheelControls id={base.id} maker={base.manufacturer} live />{/key}
    {:else if settings && presets}
      <div class="main" class:gone={!base} inert={!base}>
        <section class="toolbar" aria-label="Preset">
          <PresetMenu presets={listed} selected={settings.profile_id} active={presets.active_by_category.wheelbase}
            bindings={presets.assignments_by_category.wheelbase ?? {}}
            deleted={presets.deleted} busy={saving} deviceId={base?.id ?? ""} {me} {account} onPick={pick} onDelete={remove} onRestore={restore} onRename={rename} onBind={bind} />
          <label><input type="checkbox" checked={presets.follow_game} disabled={saving} onchange={(event) => follow(event.currentTarget.checked)} /> Follow Game</label>
          <div class="actions">
            <small role="status">{live || (settings.can_update ? "Saves automatically" : modified ? "Built-in preset: use Save as New to keep changes" : "Built-in preset")}</small>
            {#if undoable}<button onclick={() => values = { ...opened }} disabled={saving}>Undo</button>{/if}
            <button class="primary" disabled={saving || !base} onclick={() => { name = ""; author = me; saveDialog.showModal(); }}>Save as New</button>
          </div>
          {#if followed}<p class="following" role="status">{followed.game} is running: using {followed.id === presets.active_by_category.wheelbase ? REASONS[followed.reason] : "the preset you picked"}.</p>{/if}
        </section>

        <nav aria-label="Settings">
          {#each TABS as [id, label] (id)}
            {#if moza || (id !== "vibration" && id !== "base")}<button aria-pressed={tab === id} onclick={() => tab = id}>{label}</button>{/if}
          {/each}
        </nav>

        {#if tab === "basic"}
          {@render fields(["Steering", "Soft Stop", "Force Feedback", "Game Effects", "Mechanical Effects", ...(moza ? ["Safety"] : [])])}
        {:else if tab === "curve"}
          <div class="panels">
            <section class="panel graphed">
              <h2>Force Feedback Curve<InfoTip setting="forceCurve" label="Force Feedback Curve" /></h2>
              <ForceCurve bind:values />
              <p class="hint">Drag a point, or select it and use the arrow keys.</p>
            </section>
            <section class="panel graphed">
              <h2>Equaliser<InfoTip setting="equaliser" label="Equaliser" /></h2>
              <Equaliser bind:values />
              <p class="hint">The dashed line is 100%, which leaves a band as the game sends it.</p>
              {@render kept(["road"])}
              <button onclick={() => [100, 100, 100, 100, 100, 0].forEach((value, index) => values[`equalizerGain${index + 1}`] = value)}>Reset Equaliser</button>
            </section>
          </div>
        {:else if tab === "vibration"}
          <Vibration />
        {:else if base}
          <p class="hint">These are kept on the base itself, not in presets.</p>
          <div class="misc">{#key base.id}<DeviceSettings id={base.id} auto skip={ELSEWHERE} />{/key}</div>
        {/if}
      </div>
    {:else if loading}<Spinner label="Loading preset settings…" />{/if}
</div>

<dialog bind:this={saveDialog} aria-labelledby="save-title">
  <form onsubmit={(event) => { event.preventDefault(); void save(name); }}>
    <h2 id="save-title">Save Wheelbase Preset</h2>
    <label>Preset Name <input required maxlength="128" bind:value={name} /></label>
    <label>Author <input required maxlength="64" placeholder="Your Name" bind:value={author} /></label>
    <div class="actions">
      <button type="button" onclick={() => saveDialog.close()} disabled={saving}>Cancel</button>
      <button class="primary" disabled={saving || !name.trim() || !author.trim()}>Save</button>
    </div>
  </form>
</dialog>

<style>
  .page { width: 100%; max-width: none; padding-top: 16px; }
  .angle { display: grid; justify-items: center; gap: 10px; padding: 8px 0 14px; }
  p { color: var(--kmd-muted); }
  .about { margin: -4px 0 10px; font-size: 12.5px; }
  .dot { display: inline-block; width: 9px; height: 9px; margin-inline-start: 8px; border-radius: 50%; background: var(--kmd-accent); box-shadow: 0 0 8px var(--kmd-glow); cursor: pointer; }
  .used { margin-inline-end: 8px; }
  .field.off > * { opacity: 0.5; }
  .field.off:hover > *, .field.off:focus-within > * { opacity: 1; }
  .main.gone { opacity: 0.35; filter: grayscale(1); }
  .main { display: flex; flex: 1; flex-direction: column; gap: 10px; min-width: 0; }
  .panels { flex: 1; }
  .toolbar, .actions { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; }
  .toolbar { justify-content: space-between; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); padding: 10px 16px; border-radius: 6px; }
  h2 { font-size: 15px; }
  .following { flex-basis: 100%; margin: 0; font-size: 12px; color: var(--kmd-live); }
  small { color: var(--kmd-muted); font-size: 11px; }
  label { display: flex; align-items: center; gap: 8px; }
  nav { display: flex; flex-wrap: wrap; gap: 6px; border-bottom: 1px solid var(--kmd-stroke); padding-bottom: 8px; }
  nav button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .panels { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr)); gap: 10px; align-items: stretch; }
  .panel.graphed { display: flex; flex-direction: column; }
  .graphed > button { align-self: start; }
  .panel { align-content: start; border-radius: 6px; background: color-mix(in srgb, var(--kmd-ink) 4%, transparent); padding: 14px 16px; min-width: 0; }
  .panel h2 { margin-bottom: 8px; }
  .field { display: grid; gap: 10px; padding: 16px 0; border-top: 1px solid var(--kmd-stroke); }
  .setting { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  output { color: var(--kmd-accent); font-family: var(--font-numeric); white-space: nowrap; }
  input[type="range"] { width: 100%; }
  .quick { display: flex; flex-wrap: wrap; gap: 5px; }
  .angles { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .quick button { padding: 4px 8px; font-size: 12px; }
  .quick button[aria-pressed="true"] { color: var(--kmd-accent); outline: 1px solid var(--kmd-accent); }
  .torque { margin-inline-start: 10px; color: var(--kmd-text); font-family: var(--font-numeric); font-size: 12.5px; font-style: normal; white-space: nowrap; }
  .hint { font-size: 12px; margin: 8px 0; }
  .misc :global(fieldset) { max-width: 640px; }
  .note { margin-bottom: 10px; }
  .success { color: var(--kmd-live); }
  .error { color: var(--kmd-warning); }
  dialog { margin: auto; border: 1px solid var(--kmd-stroke); padding: 22px; border-radius: 12px; background: var(--kmd-surface); color: var(--kmd-text); }
  dialog::backdrop { background: #090c16ba; }
  form { display: grid; gap: 16px; }
  form .actions { justify-content: end; }
</style>

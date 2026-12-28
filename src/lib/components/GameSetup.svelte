<script lang="ts">
  // Asks for each control in turn: press the button you want, and it is done.
  import { keyName, TRUCKS, type GameKeys } from "../keys";
  import ProfilePicker from "./ProfilePicker.svelte";

  type Press = { sequence: number; device: string; label: string; button: number };
  type Bound = { device: string; button: number; name: string; key: string };
  type Step = [name: string, key: string, mode: string];

  let { press, bindings, other, keys, unasked, onProfile, onStart, onBind, onClose }: {
    press: Press | null;
    bindings: Bound[];
    onBind: (press: Press, key: string, name: string, mode: string) => Promise<boolean>;
    onClose: () => void;
    /** The game whose tab is open, when it is not a truck one. */
    other: string;
    /** The keys the truck game is set to, by control name. */
    keys: Record<string, string>;
    /** Truck games whose profile has not been chosen. Asked before anything else. */
    unasked: GameKeys[];
    onProfile: (game: string, profile: string) => void;
    onStart: (trucks: boolean) => void;
  } = $props();

  // Other games differ, so the key is asked for.
  const OTHER: Step[] = [
    "Horn", "Lights", "Wipers", "Left Indicator", "Right Indicator", "Handbrake", "Pit Limiter",
    "Change Camera", "Look Back", "Reset Car", "Ignition", "Pause",
  ].map((name) => [name, "", "Pulse"]);

  let steps = $state<Step[] | null>(null);
  let at = $state(0);
  let found = $state<Press | null>(null);
  let ownKey = $state(false);
  let done = $state<string[]>([]);
  /** Chosen the truck games, and saying which profile first. */
  let asking = $state(false);
  let seen = 0;
  let since = 0;
  let saving = false;

  const step = $derived(steps?.[at]);
  const taken = $derived(found && bindings.find((item) => item.device === found!.device && item.button === found!.button));
  const already = $derived(step && bindings.find((item) => item.name === step![0]));
  const needsKey = $derived(!!step && (ownKey || !step[1]));

  // Starts once every profile has been said.
  $effect(() => {
    if (asking && !unasked.length) { asking = false; start(TRUCKS); }
  });

  function trucks() {
    onStart(true);
    if (unasked.length) asking = true;
    else start(TRUCKS);
  }

  function start(list: Step[]) {
    onStart(list === TRUCKS);
    steps = list === TRUCKS ? list.map(([name, key, mode]): Step => [name, keys[name] ?? key, mode]) : list;
    at = 0;
    done = [];
    fresh();
  }

  function fresh() {
    found = null;
    ownKey = false;
    seen = press?.sequence ?? 0;
  }

  function go(to: number) {
    at = to;
    fresh();
  }

  async function apply(key: string) {
    if (!found || !step || saving) return;
    saving = true;
    if (await onBind(found, key, step[0], step[2])) {
      done = [...done, `${step[0]}: button ${found.button} sends ${keyName(key)}`];
      go(at + 1);
    }
    saving = false;
  }

  $effect(() => {
    if (!step || !press || press.sequence === seen || /vjoy/i.test(press.label)) return;
    seen = press.sequence;
    found = press;
    since = Date.now();
    // A free button with a known key needs nothing more.
    const free = !bindings.some((item) => item.device === press!.device && item.button === press!.button);
    if (free && !needsKey) void apply(step[1]);
  });

  function typed(event: KeyboardEvent) {
    if (event.code === "Escape") { event.preventDefault(); onClose(); return; }
    // A button that already sends a key would otherwise answer for you.
    if (!found || !needsKey || event.repeat || Date.now() - since < 400) return;
    event.preventDefault();
    void apply(event.code);
  }
</script>

<svelte:window onkeydown={typed} />

<div class="over" role="dialog" aria-modal="true" aria-label="Set Up a Game">
  <div class="panel">
    {#if asking && unasked[0]}
      <h2>Which profile are you playing?</h2>
      <p>{unasked[0].name} keeps its keys in each profile. Pick the one you drive on.</p>
      <ProfilePicker game={unasked[0]} onChoose={onProfile} />
      <button type="button" class="link" onclick={() => { asking = false; start(TRUCKS); }}>Skip and use the game's usual keys</button>
      <button type="button" class="link" onclick={onClose}>Cancel</button>
    {:else if !steps}
      <h2>Which Game?</h2>
      <p>KimDog Controller asks for each control in turn. Press the button you want for it, and skip any you do not.</p>
      <button type="button" class="primary" onclick={trucks}>American or Euro Truck Simulator</button>
      <button type="button" onclick={() => start(OTHER)}>{other || "Any Other Game"}</button>
      <small>The truck games use the keys your game is set to. Other games ask you for each key.</small>
    {:else if step}
      <small>{at + 1} of {steps.length}</small>
      <progress max={steps.length} value={at}></progress>
      <h2>{step[0]}</h2>
      {#if !found}
        <p>Press the button you want for this.</p>
        {#if already}<small>Already on button {already.button}. Skip to keep it.</small>{/if}
      {:else if needsKey}
        <p>Button {found.button} · {found.label}</p>
        <p class="ask">Now press the key your game uses for {step[0]}.</p>
      {:else}
        <p>Button {found.button} · {found.label}</p>
      {/if}
      {#if found && taken}
        <p class="warn">That button already does {taken.name || keyName(taken.key) || "something"}. Press another, or replace it.</p>
        {#if !needsKey}<button type="button" onclick={() => step && apply(step[1])}>Replace It</button>{/if}
      {/if}
      {#if step[1]}
        <button type="button" class="link" onclick={() => ownKey = !ownKey}>
          {ownKey ? `Use the game's key, ${keyName(step[1])}` : `Sends ${keyName(step[1])}. Changed it in the game? Use a different key.`}
        </button>
      {/if}
      <div class="row">
        <button type="button" disabled={at === 0} onclick={() => go(at - 1)}>Back</button>
        <button type="button" onclick={() => go(at + 1)}>Skip</button>
        <button type="button" onclick={onClose}>Finish</button>
      </div>
    {:else}
      <h2>All Done</h2>
      {#if done.length}
        <ul>{#each done as line (line)}<li>{line}</li>{/each}</ul>
      {:else}<p>Nothing was changed.</p>{/if}
      <button type="button" class="primary" onclick={onClose}>Close</button>
    {/if}
    {#if !steps && !asking}<button type="button" class="link" onclick={onClose}>Cancel</button>{/if}
  </div>
</div>

<style>
  .over { position: fixed; z-index: 40; inset: 0; display: grid; place-items: center; background: rgba(5, 6, 10, 0.82); }
  .panel { display: grid; justify-items: center; gap: 12px; width: min(480px, 90vw); max-height: 86vh; overflow-y: auto; padding: 32px; text-align: center; border: 1px solid var(--kmd-accent); border-radius: var(--radius); background: var(--kmd-surface); box-shadow: 0 0 60px color-mix(in srgb, var(--kmd-glow) 35%, transparent); }
  h2 { margin: 0; font-size: 26px; }
  p { margin: 0; color: var(--kmd-muted); }
  small { color: var(--kmd-muted); font-size: 12px; }
  progress { width: 100%; height: 6px; accent-color: var(--kmd-accent); }
  .ask { color: var(--kmd-text); font-weight: 700; }
  .warn { color: var(--kmd-warning); }
  .row { display: flex; gap: 8px; margin-top: 8px; }
  .link { padding: 2px; border: 0; background: none; box-shadow: none; color: var(--kmd-muted); font-size: 12px; text-decoration: underline; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; font-size: 13px; }
</style>

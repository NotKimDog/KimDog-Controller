<script lang="ts">
  import { repeat } from "../ui.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { ordered } from "../favourites.svelte";

  type Controller = { id: string; name: string; button_count: number };
  type Mapped = { device: string; button: number; key: string; name: string; virtual_button: number | null };
  let { controllers, bindings, onPick }: {
    controllers: Controller[];
    bindings: Mapped[];
    onPick: (controller: Controller, button: number) => void;
  } = $props();

  const usable = $derived(ordered("devices",
    controllers.filter((item) => item.button_count > 0 && !/vjoy/i.test(item.name)), (item) => item.name));
  let chosen = $state("");
  let follow = $state(false);
  let held = $state<number[]>([]);
  // The controller with the most maps, otherwise the one with the most buttons.
  const selected = $derived(usable.find((item) => item.id === chosen)
    ?? [...usable].sort((a, b) =>
      bindings.filter((x) => x.device === b.id).length - bindings.filter((x) => x.device === a.id).length
      || b.button_count - a.button_count)[0]);
  const mapped = $derived(new Map(bindings.filter((item) => item.device === selected?.id).map((item) => [item.button, item])));

  onMount(() => {
    let running = false;
    const timer = repeat(async () => {
      const id = selected?.id;
      if (!id || running) return;
      running = true;
      try {
        const inputs = await invoke<{ held: number[] } | null>("get_device_inputs", { controller: id });
        const next = inputs?.held ?? [];
        const fresh = next.find((button) => !held.includes(button));
        held = next;
        if (follow && fresh && selected) onPick(selected, fresh);
      } finally { running = false; }
    }, 90);
    return () => timer?.();
  });

  function describe(item: Mapped) {
    return [item.name, item.key, item.virtual_button ? `output button ${item.virtual_button}` : ""].filter(Boolean).join(" · ");
  }
</script>

<section class="card">
  <div class="head">
    <h2>Live buttons</h2>
    <label>Controller
      <select value={selected?.id ?? ""} onchange={(event) => { chosen = event.currentTarget.value; held = []; }}>
        {#each usable as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
      </select>
    </label>
    <label><input type="checkbox" bind:checked={follow} /> Press a button on the wheel to map it</label>
  </div>
  {#if selected}
    <p>Buttons light up as you press them. Click one to give it a name and an output.</p>
    <div class="grid">
      {#each { length: Math.min(selected.button_count, 128) } as _, index (index)}
        {@const number = index + 1}
        {@const item = mapped.get(number)}
        <button type="button" class:mapped={!!item} class:held={held.includes(number)}
          title={item ? `Button ${number}: ${describe(item)}` : `Button ${number}: not mapped`}
          onclick={() => selected && onPick(selected, number)}>
          <b>{number}</b>
          {#if item}<small>{item.name || item.key || `→ ${item.virtual_button}`}</small>{/if}
        </button>
      {/each}
    </div>
  {:else}<p>Connect a wheelbase or other controller to see its buttons.</p>{/if}
</section>

<style>
  .card { margin-top: 10px; }
  .head { display: flex; align-items: center; flex-wrap: wrap; gap: 14px; }
  .head h2 { margin: 0; margin-inline-end: auto; }
  label { display: flex; align-items: center; gap: 8px; }
  p { color: var(--kmd-muted); margin: 6px 0 10px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(58px, 1fr)); gap: 6px; max-height: 330px; overflow-y: auto; }
  .grid button { display: grid; place-content: center; justify-items: center; min-width: 0; height: 46px; padding: 2px 4px; }
  .grid small { max-width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: .68rem; color: var(--kmd-muted); }
  .grid button.mapped { border-color: var(--kmd-accent); }
  .grid button.held { background: var(--kmd-accent); color: #fff; box-shadow: 0 0 12px var(--kmd-accent); }
  .grid button.held small { color: #fff; }
</style>

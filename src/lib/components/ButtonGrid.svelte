<script lang="ts">
  // One controller's buttons, lit as they are pressed.
  import { repeat } from "../ui.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Controller = { id: string; name: string; button_count: number };
  type Mapped = { device: string; button: number; key: string; name: string; virtual_button: number | null };
  let { controllers, bindings, current, picked, onController, onPick }: {
    controllers: Controller[];
    bindings: Mapped[];
    current: Controller | undefined;
    picked: number | null;
    onController: (id: string) => void;
    onPick: (button: number) => void;
  } = $props();

  let held = $state<number[]>([]);
  const mapped = $derived(new Map(bindings.filter((item) => item.device === current?.id).map((item) => [item.button, item])));
  const count = (id: string) => bindings.filter((item) => item.device === id).length;

  onMount(() => {
    let running = false;
    const timer = repeat(async () => {
      const id = current?.id;
      if (!id || running) return;
      running = true;
      try {
        held = (await invoke<{ held: number[] } | null>("get_device_inputs", { controller: id }))?.held ?? [];
      } catch { held = []; }
      finally { running = false; }
    }, 90);
    return () => timer?.();
  });

  const sends = (item: Mapped) => item.name || item.key.replace(/^(Key|Digit)/, "") || `vJoy ${item.virtual_button}`;
</script>

<section class="card">
  {#if current}
    <div class="controllers" role="tablist" aria-label="Controller">
      {#each controllers as item (item.id)}
        <button type="button" role="tab" aria-selected={item.id === current.id} onclick={() => { held = []; onController(item.id); }}>
          {item.name}{#if count(item.id)}<span>{count(item.id)}</span>{/if}
        </button>
      {/each}
    </div>
    <div class="grid">
      {#each { length: Math.min(current.button_count, 128) } as _, index (index)}
        {@const number = index + 1}
        {@const item = mapped.get(number)}
        <button type="button" class:mapped={!!item} class:picked={picked === number} class:held={held.includes(number)}
          title={item ? `Button ${number}: ${sends(item)}` : `Button ${number}: does nothing yet`}
          onclick={() => onPick(number)}>
          <b>{number}</b>
          {#if item}<small>{sends(item)}</small>{/if}
        </button>
      {/each}
    </div>
  {:else}<p>Connect a wheel base or another controller to see its buttons.</p>{/if}
</section>

<style>
  .card { margin: 0; min-width: 0; }
  .controllers { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 14px; }
  .controllers button { display: inline-flex; align-items: center; gap: 8px; font-size: 12.5px; }
  .controllers button[aria-selected="true"] { border-color: var(--kmd-accent); color: var(--kmd-accent); }
  .controllers span { min-width: 18px; border-radius: 99px; background: var(--kmd-accent); color: #fff; font-size: 11px; }
  p { color: var(--kmd-muted); margin: 0; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(64px, 1fr)); gap: 8px; max-height: 60vh; overflow-y: auto; padding: 2px; }
  .grid button { display: grid; place-content: center; justify-items: center; min-width: 0; height: 54px; padding: 2px 4px; }
  .grid small { max-width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: .68rem; color: var(--kmd-accent); }
  .grid button.mapped { border-color: var(--kmd-accent); }
  .grid button.picked { outline: 2px solid var(--kmd-text); outline-offset: 0; }
  .grid button.held { background: var(--kmd-accent); color: #fff; box-shadow: 0 0 12px var(--kmd-accent); }
  .grid button.held small { color: #fff; }
</style>

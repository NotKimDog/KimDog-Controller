<script lang="ts">
  // A small "i" beside a setting that says what it does, on hover or focus.
  import { helpFor } from "../setting-help";

  let { setting, label }: { setting: string; label: string } = $props();
  const text = $derived(helpFor(setting));

  let at = $state<{ left: number; top: number } | null>(null);

  // Fixed to the window, so a panel can never clip it.
  function show(event: Event) {
    const anchor = event.currentTarget as HTMLElement & { currentCSSZoom?: number };
    const zoom = anchor.currentCSSZoom ?? 1;
    const box = anchor.getBoundingClientRect();
    const left = Math.max(8, Math.min(box.left - 20, window.innerWidth - 310));
    at = { left: left / zoom, top: (box.bottom + 8) / zoom };
  }
  const hide = () => (at = null);
  // Inside a label, a click must not also change the setting.
  const keep = (event: Event) => { event.preventDefault(); event.stopPropagation(); };
</script>

<svelte:window onscrollcapture={hide} />

{#if text}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <span class="tip" tabindex="0" aria-label={`${label}: ${text}`} onmouseenter={show} onmouseleave={hide} onfocus={show} onblur={hide} onclick={keep}>i</span>
  {#if at}<span class="bubble" aria-hidden="true" style:left="{at.left}px" style:top="{at.top}px">{text}</span>{/if}
{/if}

<style>
  .tip { display: inline-grid; flex: none; place-items: center; width: 15px; height: 15px; margin-inline-start: 7px; border: 1px solid var(--kmd-stroke-hover); border-radius: 50%; color: var(--kmd-muted); font-size: 10.5px; font-style: italic; font-weight: 700; line-height: 1; vertical-align: -2px; cursor: help; }
  .tip:hover, .tip:focus-visible { border-color: var(--kmd-accent); color: var(--kmd-accent); }
  .bubble { position: fixed; z-index: 60; width: max-content; max-width: 300px; padding: 9px 12px; border: 1px solid var(--kmd-accent); border-radius: 8px; background: var(--kmd-surface); box-shadow: var(--shadow); color: var(--kmd-text); font-size: 12px; font-weight: 500; line-height: 1.45; letter-spacing: 0; text-transform: none; text-align: start; white-space: normal; pointer-events: none; }
</style>

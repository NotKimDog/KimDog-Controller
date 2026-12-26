<script lang="ts">
  // A ring that turns while something is being waited for.
  let { label = "", size = 18, floating = false }: { label?: string; size?: number; floating?: boolean } = $props();
</script>

<span class="spinner" class:floating role="status">
  <i style:width={`${size}px`} style:height={`${size}px`} aria-hidden="true"></i>
  {#if label}<span>{label}</span>{/if}
</span>

<style>
  .spinner { display: inline-flex; align-items: center; gap: 10px; color: var(--kmd-muted); font-size: 13px; }
  i { display: inline-block; flex-shrink: 0; border-radius: 50%; border: 2px solid color-mix(in srgb, var(--kmd-glow) 22%, transparent); border-top-color: var(--kmd-accent); animation: spin 0.8s linear infinite; }
  .floating { position: fixed; z-index: 30; right: 22px; bottom: 46px; padding: 10px 16px; border-radius: 99px; border: 1px solid var(--kmd-stroke); background: var(--panel); box-shadow: var(--shadow); color: var(--kmd-text); animation: rise 0.2s ease; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @keyframes rise { from { opacity: 0; transform: translateY(8px); } }
</style>

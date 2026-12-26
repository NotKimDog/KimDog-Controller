<script lang="ts">
  let { who, size = 14 }: { who: string; size?: number } = $props();
  const label = $derived(`Verified creator: ${who}`);
</script>

<span role="img" aria-label={label} title={label}>
  <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
    <path fill="#2f9bff" d="M12 1.5l2.6 2 3.3-.2 1 3.1 2.7 1.9-1 3.1 1 3.1-2.7 1.9-1 3.1-3.3-.2-2.6 2-2.6-2-3.3.2-1-3.1-2.7-1.9 1-3.1-1-3.1 2.7-1.9 1-3.1 3.3.2z" />
    <path fill="none" stroke="#fff" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" d="M7.8 12.3l2.8 2.8 5.6-5.8" />
  </svg>
</span>

<style>
  span { display: inline-flex; vertical-align: -2px; flex-shrink: 0; cursor: help; }
</style>

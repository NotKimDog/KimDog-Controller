<script lang="ts">
  // Marks something as a favourite, which moves it to the top of its list.
  import { isFavourite, toggleFavourite } from "../favourites.svelte";

  let { list, name }: { list: string; name: string } = $props();
  const on = $derived(isFavourite(list, name));
</script>

<button type="button" class="star" class:on aria-pressed={on} aria-label={`Favourite ${name.trim()}`}
  title={on ? "Remove from Favourites" : "Add to Favourites"} onclick={() => toggleFavourite(list, name)}>★</button>

<style>
  .star { flex-shrink: 0; padding: 2px 7px; min-height: 0; min-width: 0; background: transparent; border: 0; box-shadow: none; color: #4a5266; font-size: 16px; line-height: 1.2; }
  .star:hover:not(:disabled) { background: transparent; color: #ffc24b; }
  .star.on { color: #ffc24b; }
</style>

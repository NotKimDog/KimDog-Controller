<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import HomeGames from "../components/HomeGames.svelte";
  import { every } from "../ui.svelte";

  type Live = { active_game: string | null; connected: boolean };

  let { onNavigate }: { onNavigate: (page: string) => void } = $props();

  let live = $state<Live | null>(null);

  onMount(() => {
    const read = () => invoke<Live>("get_live_game_telemetry").then((found) => live = found).catch(() => {});
    void read();
    return every(2000, read);
  });
</script>

<div class="page home">
  <header class="heading">
    <h1>Home</h1>
    <div class="tools">
      {#if live?.active_game}
        <button class="game" onclick={() => onNavigate("game-telemetry")}>
          <span class="pill" class:live={live.connected} class:warn={!live.connected}>{live.connected ? "Live" : "No Feed"}</span>
          {live.active_game}
        </button>
      {/if}
    </div>
  </header>

  <HomeGames {onNavigate} />
</div>

<style>
  .page.home { display: flex; flex-direction: column; max-width: none; height: 100%; padding: 14px 24px 10px; }
  .page.home > header { margin-bottom: 0; }
  .heading, .tools { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .tools button { display: inline-flex; align-items: center; gap: 9px; }
</style>

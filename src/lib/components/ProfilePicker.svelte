<script module lang="ts">
  // Pictures already fetched, so switching pages does not fetch them again.
  const pictures = new Map<string, Promise<string | null>>();
</script>

<script lang="ts">
  // Which profile is theirs in one truck game. KimDog follows that profile's keys.
  import { invoke } from "@tauri-apps/api/core";
  import { privacy } from "../privacy.svelte";
  import { KM_PER_MILE, units } from "../units.svelte";
  import type { GameKeys, GameProfile } from "../keys";

  let { game, onChoose }: { game: GameKeys; onChoose: (game: string, profile: string) => void } = $props();

  function picture(profile: GameProfile) {
    const key = `${game.id} ${profile.id} ${profile.picture}`;
    let found = pictures.get(key);
    if (!found) {
      found = invoke<string | null>("get_profile_picture", { game: game.id, profile: profile.id }).catch(() => null);
      pictures.set(key, found);
    }
    return found;
  }

  const initials = (name: string) => name.split(/\s+/).map((word) => word[0]).join("").slice(0, 2).toUpperCase();
  const driven = (km: number) => `${Math.round(units.distance === "mi" ? km / KM_PER_MILE : km).toLocaleString()} ${units.distance}`;
  const played = (at: number) => new Date(at).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
</script>

<div class="profiles" role="group" aria-label="{game.name} profile">
  {#each game.profiles as profile (profile.id)}
    <button type="button" aria-pressed={game.profile === profile.id} onclick={() => onChoose(game.id, profile.id)}>
      <span class="face" aria-hidden="true">
        {#if profile.picture && !privacy.enabled}
          {#await picture(profile) then source}
            {#if source}<img src={source} alt="" />{:else}{initials(profile.name)}{/if}
          {/await}
        {:else}{initials(profile.name)}{/if}
      </span>
      <span class="about">
        <b>{privacy.text(profile.name)}</b>
        {#if profile.company}<span>{privacy.text(profile.company)}</span>{/if}
        <small>{[profile.truck, profile.distance_km ? `${driven(profile.distance_km)} driven` : ""].filter(Boolean).join(", ")}</small>
        <small>Last played {played(profile.played)}</small>
      </span>
    </button>
  {/each}
</div>

<style>
  .profiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 10px; width: 100%; }
  button { display: flex; align-items: center; gap: 12px; padding: 12px; min-width: 0; border-radius: 14px; text-align: start; }
  button[aria-pressed="true"] { border-color: var(--kmd-accent); box-shadow: 0 0 14px -4px var(--kmd-accent); }
  .face { display: grid; place-items: center; flex: none; width: 56px; height: 56px; overflow: hidden; border-radius: 12px; background: var(--kmd-raised); font-size: 17px; font-weight: 700; }
  img { width: 100%; height: 100%; object-fit: cover; }
  .about { display: grid; gap: 2px; min-width: 0; overflow-wrap: anywhere; font-size: 12.5px; }
  b { font-size: 15px; }
  small { color: var(--kmd-muted); font-size: 11.5px; }
</style>

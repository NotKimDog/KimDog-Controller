<script lang="ts">
  import { clock } from "../units.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Service = { group: string; name: string; purpose: string; state: "online" | "problem" | "offline"; ping_ms: number | null; detail: string };

  let services = $state<Service[]>([]);
  let checking = $state(false);
  let checkedAt = $state("");
  let error = $state("");

  const dot = { online: "connected", problem: "attention", offline: "disconnected" };
  const words = { online: "Online", problem: "Problem", offline: "Offline" };
  const groups = $derived([...new Set(services.map((service) => service.group))]);
  const down = $derived(services.filter((service) => service.state !== "online").length);

  async function check() {
    if (checking) return;
    checking = true;
    try {
      services = await invoke<Service[]>("check_services");
      checkedAt = clock(Date.now(), { second: "2-digit" });
      error = "";
    } catch (reason) {
      error = String(reason);
    } finally {
      checking = false;
    }
  }

  // Only while this tab is open.
  onMount(() => {
    void check();
    const timer = setInterval(check, 30_000);
    return () => clearInterval(timer);
  });
</script>

<section class="card summary">
  <div>
    <h2>{!services.length ? "Checking services…" : down ? `${down} of ${services.length} need a look` : "Everything Is Online"}</h2>
    <p>{checkedAt ? `Last checked ${checkedAt}. Checked again every 30 seconds.` : "Pinging each service KimDog uses."}</p>
  </div>
  <button class="primary" onclick={check} disabled={checking}>{checking ? "Checking…" : "Check Now"}</button>
  {#if error}<p class="failed" role="alert">{error}</p>{/if}
</section>

{#each groups as group (group)}
  <h3>{group}</h3>
  <ul>
    {#each services.filter((service) => service.group === group) as service (service.name)}
      <li title={`${service.purpose} · ${words[service.state]}`} class:down={service.state !== "online"}>
        <i class="state-dot {dot[service.state]}"></i>
        <strong>{service.name}</strong>
        <!-- Said in words only when something is wrong; the green dot says the rest. -->
        {#if service.state === "online"}<em>{service.ping_ms === null ? "—" : `${service.ping_ms} ms`}</em>
        {:else}<b class={service.state}>{words[service.state]}</b>{/if}
        <span class:failed={!!service.detail}>{service.detail || service.purpose}</span>
      </li>
    {/each}
  </ul>
{/each}

<style>
  .summary { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 12px; }
  p { color: var(--kmd-muted); font-size: 12.5px; margin-top: 4px; }
  h3 { margin: 4px 0 -4px; font-size: 12.5px; color: var(--kmd-muted); }
  ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 230px), 1fr)); gap: 8px; list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-content: start; align-items: center; gap: 2px 10px; padding: 10px 12px; border: 1px solid var(--kmd-stroke); border-radius: var(--radius-sm); background: color-mix(in srgb, var(--kmd-ink) 3%, transparent); }
  li.down { border-color: var(--kmd-warning); }
  strong { font-size: 13px; }
  span { grid-column: 2 / -1; color: var(--kmd-muted); font-size: 11.5px; line-height: 1.35; }
  b { font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; }
  b.problem { color: var(--kmd-warning); }
  b.offline { color: var(--kmd-danger); }
  em { font-style: normal; font-size: 11.5px; font-family: var(--font-numeric); color: var(--kmd-muted); }
  .failed, span.failed { color: var(--kmd-warning); }
</style>

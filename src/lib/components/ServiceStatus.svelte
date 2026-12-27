<script lang="ts">
  import { clock } from "../units.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Service = { group: string; name: string; purpose: string; host: string; state: "online" | "problem" | "offline"; ping_ms: number | null; detail: string };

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

<section class="card">
  <div class="head">
    <div>
      <h2>{!services.length ? "Checking services…" : down ? `${down} of ${services.length} need a look` : "Everything Is Online"}</h2>
      <p>{checkedAt ? `Last checked ${checkedAt}. Checked again every 30 seconds while this is open.` : "Pinging each service KimDog uses."}</p>
    </div>
    <button class="primary" onclick={check} disabled={checking}>{checking ? "Checking…" : "Check Now"}</button>
  </div>
  {#if error}<p class="failed" role="alert">{error}</p>{/if}
</section>

{#each groups as group}
  <section class="card">
    <h3>{group}</h3>
    <ul>
      {#each services.filter((service) => service.group === group) as service (service.name)}
        <li>
          <i class="state-dot {dot[service.state]}"></i>
          <div>
            <strong>{service.name}</strong>
            <span>{service.purpose} · {service.host}</span>
            {#if service.detail}<span class="failed">{service.detail}</span>{/if}
          </div>
          <b class={service.state}>{words[service.state]}</b>
          <em>{service.ping_ms === null ? "—" : `${service.ping_ms} ms`}</em>
        </li>
      {/each}
    </ul>
  </section>
{/each}

<style>
  .head { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 12px; }
  p { color: var(--kmd-muted); font-size: 12.5px; margin-top: 4px; }
  h3 { font-size: 11px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--kmd-muted); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: auto minmax(0, 1fr) auto 72px; align-items: center; gap: 14px; padding: 12px 0; border-bottom: 1px solid var(--kmd-stroke); }
  li:last-child { border-bottom: 0; }
  li div { display: grid; gap: 2px; }
  li span { color: var(--kmd-muted); font-size: 12px; overflow-wrap: anywhere; }
  b { font-size: 12px; text-transform: uppercase; letter-spacing: 0.06em; }
  b.online { color: var(--kmd-live); }
  b.problem { color: var(--kmd-warning); }
  b.offline { color: var(--kmd-danger); }
  em { font-style: normal; text-align: end; font-family: var(--font-numeric); color: var(--kmd-muted); }
  .failed, li span.failed { color: var(--kmd-warning); }
</style>

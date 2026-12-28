<script lang="ts">
  // The startup screen. Every line is a real check, and the gear shown is what answered.
  // Only transforms and opacity are animated, so the GPU does the work.
  import { onDestroy, tick, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import DeviceArt from "./DeviceArt.svelte";
  import { cdnReachable } from "../pictures.svelte";
  import { findUpdate } from "../updates";
  import { remember } from "../device-status.svelte";
  import { privacy } from "../privacy.svelte";
  import { gather, type Device } from "../rig-cache.svelte";

  let { active, version, onEnter, onFail }: {
    active: boolean; version: string; onEnter: () => void; onFail: (reason: string) => void;
  } = $props();

  type Status = "waiting" | "running" | "ready" | "idle" | "attention";
  type Step = { label: string; status: Status; detail: string };
  type Check = { id: string; status: "attention" | "idle" | "ready"; detail: string };

  const step = (label: string): Step => ({ label, status: "waiting", detail: "Waiting" });
  const steps = $state({
    app: step("Application Settings"),
    database: step("Checking Database"),
    updates: step("Checking for Updates"),
    account: step("Your Account"),
    drivers: step("Drivers"),
    gear: step("Finding your gear"),
    memory: step("Reading your gear"),
    engines: step("Hardware and Telemetry"),
  });
  const list = Object.values(steps);
  const KINDS: Record<string, string> = {
    wheelbase: "Wheel Base", wheel: "Wheel", pedals: "Pedals", handbrake: "Handbrake",
    shifter: "Shifter", stalks: "Stalks",
  };

  let devices = $state<Device[]>([]);
  let hardwareUp = $state(false);
  // What vJoy still needs, if anything.
  let vjoy = $state<"" | "missing" | "old" | "setup" | "restart">("");
  let working = $state(false);
  let restartBox = $state<HTMLDialogElement>();
  type Crash = { when: string; version: string; cause: string; detail: string };
  let crash = $state<Crash | null>(null);
  let crashBox = $state<HTMLDialogElement>();
  let copied = $state(false);
  /** Set when the user declines or it fails, so it is not forced on them every start. */
  const DECLINED = "vjoyDeclined";
  let started = false;
  /** The checks have all finished, so anything done after this has to move on by itself. */
  let settled = false;
  let gone = false;

  const finished = $derived(list.filter((item) => item.status !== "waiting" && item.status !== "running").length);
  const done = $derived(finished === list.length);
  const flagged = $derived(list.some((item) => item.status === "attention"));
  const headline = $derived(
    done ? (flagged ? "Something needs a look" : "Your rig is ready")
      : `${list.find((item) => item.status === "running")?.label ?? "Starting"}…`,
  );

  const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
  const within = <T,>(work: Promise<T>, ms: number) =>
    Promise.race([work, pause(ms).then(() => Promise.reject(new Error("Timed out")))]);

  function set(item: Step, status: Status, detail: string) {
    item.status = status;
    item.detail = detail;
  }

  async function database() {
    set(steps.database, "running", "Connecting…");
    const from = performance.now();
    if (await cdnReachable()) set(steps.database, "ready", `Connected · ${Math.round(performance.now() - from)} ms`);
    else set(steps.database, "idle", "Not reachable · carrying on without it");
  }

  async function updates() {
    set(steps.updates, "running", "Asking for the newest version…");
    try {
      const newer = await findUpdate();
      set(steps.updates, "ready", newer ? `${newer.tag_name} is available` : `You're on the newest version (${version})`);
    } catch {
      set(steps.updates, "idle", "Couldn't check · will try again later");
    }
  }

  async function account() {
    set(steps.account, "running", "Checking sign-in…");
    try {
      const profile = await within(invoke<{ name: string } | null>("account_profile"), 6000);
      if (!profile) set(steps.account, "idle", "Not signed in · local mode");
      else set(steps.account, "ready", privacy.enabled ? "Signed in" : `Signed in as ${profile.name}`);
    } catch {
      set(steps.account, "idle", "Couldn't reach your account · local mode");
    }
  }

  async function drivers() {
    set(steps.drivers, "running", "Looking for vJoy…");
    const found = await invoke<{ vjoy: "ready" | "missing" | "old" | "setup" | "restart"; version: string | null }>("check_requirements");
    if (found.vjoy === "ready") {
      localStorage.removeItem(DECLINED);
      set(steps.drivers, "ready", found.version ? `vJoy ${found.version} is installed` : "vJoy is installed");
      return;
    }
    vjoy = found.vjoy;
    if (vjoy === "restart") return askRestart();
    const wanted = vjoy === "old" ? `vJoy ${found.version} is out of date`
      : vjoy === "setup" ? "vJoy needs setting up" : "vJoy is missing";
    // A development copy waits to be told, as it does for its own updates.
    if (import.meta.env.DEV || localStorage.getItem(DECLINED)) {
      set(steps.drivers, "attention", `${wanted} · games need it for virtual pedals and shifter`);
      return;
    }
    await fixVjoy();
  }

  /** Removes an old vJoy, installs the current one or sets it up. Windows asks permission itself. */
  async function fixVjoy() {
    working = true;
    // Each part of the work is said as it happens.
    const stop = await listen<string>("app-step", (event) => set(steps.drivers, "running", event.payload));
    try {
      if (vjoy === "old") {
        set(steps.drivers, "running", "Removing the old vJoy · say Yes when Windows asks…");
        await invoke("remove_old_vjoy");
        vjoy = "restart";
        askRestart();
      } else if (vjoy === "setup") {
        set(steps.drivers, "running", "Setting up vJoy · say Yes when Windows asks…");
        await invoke("set_up_vjoy_device");
        vjoy = "";
        localStorage.removeItem(DECLINED);
        set(steps.drivers, "ready", "vJoy is set up");
        if (settled) await finish();
      } else {
        set(steps.drivers, "running", "Installing vJoy · say Yes when Windows asks…");
        await invoke("install_vjoy");
        localStorage.removeItem(DECLINED);
        set(steps.drivers, "ready", "vJoy installed · restarting KimDog Controller…");
        await pause(1200);
        await invoke("restart_app");
      }
    } catch (reason) {
      localStorage.setItem(DECLINED, "1");
      set(steps.drivers, "attention", String(reason));
    } finally {
      stop();
      working = false;
    }
  }

  async function copyCrash() {
    if (!crash) return;
    const text = `KimDog Controller ${crash.version} · ${crash.when} UTC\n${crash.cause}\n${crash.detail}`;
    try { await navigator.clipboard.writeText(text); copied = true; }
    catch { copied = false; }
  }

  function askRestart() {
    set(steps.drivers, "attention", "Restart Windows to finish · KimDog Controller opens again and carries on");
    restartBox?.showModal();
  }

  async function restartNow() {
    try { await invoke("restart_windows"); }
    catch (reason) { set(steps.drivers, "attention", String(reason)); restartBox?.close(); }
  }

  function skipVjoy() {
    localStorage.setItem(DECLINED, "1");
    onEnter();
  }
  function show(found: Device[]) {
    devices = found.filter((device) => device.connected);
    remember(devices);
  }

  /** Starts the workers, then waits for the base to say which wheel is on it. */
  async function hardware() {
    set(steps.gear, "running", "Looking at USB and serial ports…");
    set(steps.memory, "waiting", "Waiting for your gear");
    set(steps.engines, "running", "Starting…");
    const checks = await invoke<Check[]>("begin_runtime");
    const check = (id: string) => checks.find((item) => item.id === id);
    const app = check("app");
    if (app) set(steps.app, app.status, privacy.text(app.detail) ?? "");
    const engines = check("engines");
    if (engines) set(steps.engines, engines.status, engines.detail);
    hardwareUp = true;

    show(await invoke<Device[]>("list_devices"));
    const pitHouse = await invoke<boolean>("pit_house_open").catch(() => false);
    const moza = devices.some((device) => device.kind === "wheelbase" && device.manufacturer === "MOZA");
    if (moza && !pitHouse) {
      // The wheel has no port of its own: it is read through the base once the workers run.
      set(steps.gear, "running", "Asking the base which wheel is on it…");
      for (let tries = 0; tries < 12 && !gone && !devices.some((device) => device.kind === "wheel"); tries++) {
        await pause(350);
        show(await invoke<Device[]>("list_devices"));
      }
    }
    if (pitHouse) set(steps.gear, "attention", "Pit House is open · close it so KimDog Controller can talk to your gear");
    else if (!devices.length) set(steps.gear, "idle", "Nothing plugged in yet · it appears as soon as you do");
    else set(steps.gear, "ready", devices.length === 1 ? "1 device connected" : `${devices.length} devices connected`);

    // Lights, settings and batteries, so no page has to wait for them later.
    set(steps.memory, "running", "Lights, settings and batteries…");
    try {
      await within(gather(devices, !pitHouse), 20000);
      set(steps.memory, "ready", "Loaded and ready");
    } catch {
      set(steps.memory, "idle", "Still reading · carries on in the background");
    }
  }

  async function run() {
    set(steps.app, "running", "Loading…");
    try {
      // Shown as soon as it is known, so it is seen even if the app is opened early.
      const report = invoke<Crash | null>("crash_report").catch(() => null).then((found) => {
        crash = found;
        if (found && !gone) void tick().then(() => crashBox?.showModal());
      });
      // vJoy is left until the gear has been read, so the two are never at it together.
      await Promise.all([hardware().then(drivers), database(), updates(), account()]);
      await report;
      if (crash) set(steps.app, "attention", `Last time: ${(crash as Crash).cause}`);
    } catch (reason) {
      if (!gone) onFail(String(reason));
      return;
    }
    settled = true;
    await finish();
  }

  /** Opens the app, unless something on the screen still needs an answer. */
  async function finish() {
    if (flagged || vjoy) return;
    // Long enough to read the result.
    await pause(1100);
    if (!gone) onEnter();
  }

  $effect(() => {
    if (!active || started) return;
    started = true;
    untrack(() => void run());
  });
  onDestroy(() => (gone = true));
</script>

<div class="boot">
  <div class="aura" aria-hidden="true"></div>
  <div class="frame">
    <section class="hero">
      <div class="emblem" class:done>
        <span class="wave"></span><span class="wave late"></span>
        <span class="ring"></span>
        <img src="/kimdog.png" alt="" />
      </div>
      <h1>KimDog Controller</h1>
      {#if version}<p class="version">Version {version}</p>{/if}
      <p class="headline" class:flagged={done && flagged} role="status">{headline}</p>
      <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax={list.length} aria-valuenow={finished}>
        <i style:transform="scaleX({finished / list.length})"></i>
      </div>
      <!-- Once the hardware is up there is no need to sit waiting on the network. -->
      {#if vjoy === "restart"}
        <button onclick={() => restartBox?.showModal()}>Restart Windows…</button>
        <button class="quiet" onclick={onEnter}>Restart Later</button>
      {:else if vjoy}
        <button onclick={fixVjoy} disabled={working}>{working ? "Working…" : vjoy === "old" ? "Update vJoy" : vjoy === "setup" ? "Set Up vJoy" : "Install vJoy"}</button>
        <button class="quiet" onclick={skipVjoy} disabled={working}>Open Without It</button>
      {:else}
        <button class:hidden={!hardwareUp || (done && !flagged)} onclick={onEnter}>{done ? "Open KimDog Controller" : "Open Now"}</button>
      {/if}
    </section>

    <section class="side">
      <ol>
        {#each list as item (item.label)}
          <li class={item.status}>
            <span class="mark" aria-hidden="true">{item.status === "ready" ? "✓" : item.status === "attention" ? "!" : item.status === "idle" ? "–" : ""}</span>
            <div><strong>{item.label}</strong><p>{item.detail}</p></div>
          </li>
        {/each}
      </ol>

      <div class="rig">
        {#each devices as device, index (device.id)}
          <figure style:animation-delay="{index * 90}ms">
            <div class="art"><DeviceArt kind={device.kind} name={device.name} /></div>
            <figcaption>
              <strong>{device.name}</strong>
              <span>{KINDS[device.kind] ?? "Device"}</span>
            </figcaption>
          </figure>
        {:else}
          {#each [0, 1, 2, 3] as slot (slot)}<div class="ghost" class:searching={!done}></div>{/each}
        {/each}
      </div>
    </section>
  </div>
</div>

<dialog bind:this={crashBox} aria-labelledby="crash-title">
  {#if crash}
    <h2 id="crash-title">Something Went Wrong Last Time</h2>
    <p><strong>{crash.cause}</strong></p>
    <p class="technical">{privacy.text(crash.detail)}</p>
    <p>Version {crash.version} · {new Date(`${crash.when.replace(" ", "T")}Z`).toLocaleString("en-GB")}</p>
  {/if}
  <div class="choices">
    <button class="quiet" onclick={copyCrash}>{copied ? "Copied" : "Copy Report"}</button>
    <button onclick={() => crashBox?.close()}>OK</button>
  </div>
</dialog>

<dialog bind:this={restartBox} aria-labelledby="restart-title">
  <h2 id="restart-title">Restart Windows to Finish</h2>
  <p>The old vJoy has been removed. After the restart KimDog Controller opens again and installs the new one.</p>
  <p>Save your work in other programs first.</p>
  <div class="choices">
    <button class="quiet" onclick={() => { restartBox?.close(); onEnter(); }}>Restart Later</button>
    <button onclick={restartNow}>Restart Now</button>
  </div>
</dialog>

<style>
  .boot { position: relative; height: 100%; overflow: auto; display: grid; place-items: center; padding: 18px; background: var(--kmd-canvas); }
  .aura { position: absolute; inset: 0; pointer-events: none; background: radial-gradient(620px 480px at 24% 38%, color-mix(in srgb, var(--kmd-glow) 20%, transparent), transparent 70%), radial-gradient(700px 520px at 92% 96%, rgba(74, 98, 255, 0.1), transparent 70%); animation: breathe 6s ease-in-out infinite alternate; }
  .frame { position: relative; display: grid; grid-template-columns: 280px minmax(0, 580px); gap: 36px; align-items: center; justify-content: center; width: 100%; animation: rise 0.45s ease both; }

  .hero { display: grid; justify-items: center; text-align: center; }
  .emblem { position: relative; width: 190px; height: 190px; display: grid; place-items: center; margin-bottom: 22px; }
  .emblem img { width: 96px; height: 96px; object-fit: contain; filter: drop-shadow(0 0 18px color-mix(in srgb, var(--kmd-glow) 55%, transparent)); animation: float 3.2s ease-in-out infinite; }
  .ring { position: absolute; inset: 18px; border-radius: 50%; background: conic-gradient(from 0deg, transparent 0 35%, var(--kmd-accent) 85%, #e9ddff 100%); -webkit-mask: radial-gradient(farthest-side, transparent calc(100% - 3px), #000 calc(100% - 2px)); mask: radial-gradient(farthest-side, transparent calc(100% - 3px), #000 calc(100% - 2px)); animation: turn 1.4s linear infinite; }
  .emblem.done .ring { animation: none; background: var(--kmd-accent); }
  .wave { position: absolute; inset: 18px; border-radius: 50%; border: 1px solid var(--kmd-accent); opacity: 0; animation: wave 2.4s ease-out infinite; }
  .wave.late { animation-delay: 1.2s; }
  .emblem.done .wave { animation-iteration-count: 1; }

  h1 { font-size: 24px; font-weight: 750; letter-spacing: 0.4px; margin: 0; }
  .version { color: var(--kmd-muted); font-size: 11px; letter-spacing: 2px; text-transform: uppercase; margin: 4px 0 20px; }
  .headline { font-size: 13px; font-weight: 600; margin: 0 0 10px; min-height: 1.4em; }
  .headline.flagged { color: var(--kmd-warning); }
  .bar { width: 100%; height: 5px; border-radius: 5px; background: var(--kmd-stroke); overflow: hidden; }
  .bar i { display: block; height: 100%; background: linear-gradient(90deg, var(--kmd-accent-3), #c4a5fd); transform-origin: left; transition: transform 0.45s ease; }
  button { margin-top: 18px; border: 1px solid var(--kmd-accent); border-radius: var(--radius-sm); padding: 9px 18px; background: var(--kmd-accent); color: #fff; font-weight: 600; }
  button:hover { background: var(--kmd-accent-hover); }
  /* The app's reset clears every margin, which is what centres a dialog. */
  dialog { margin: auto; max-width: 420px; padding: 24px; color: var(--kmd-text); background: var(--panel); border: 1px solid var(--kmd-accent); border-radius: var(--radius); }
  dialog::backdrop { background: rgba(4, 5, 8, 0.75); }
  dialog h2 { margin: 0 0 10px; font-size: 18px; }
  dialog p { margin: 0 0 8px; font-size: 13px; color: var(--kmd-muted); }
  dialog p strong { color: var(--kmd-text); }
  dialog .technical { font-family: var(--font-numeric); font-size: 12px; overflow-wrap: anywhere; }
  .choices { display: flex; justify-content: flex-end; align-items: end; gap: 10px; }
  .choices button { margin-top: 10px; }
  button.hidden { visibility: hidden; }
  button.quiet { margin-top: 8px; background: none; border-color: var(--kmd-stroke); color: var(--kmd-muted); }
  button.quiet:hover { background: var(--panel); }

  .side { display: grid; gap: 12px; min-width: 0; }
  ol { list-style: none; margin: 0; padding: 0; display: grid; gap: 5px; }
  li { display: flex; align-items: center; gap: 12px; padding: 5px 14px; background: var(--panel); border: 1px solid var(--kmd-stroke); border-radius: var(--radius-sm); transition: border-color 0.25s ease, opacity 0.25s ease; }
  li.waiting { opacity: 0.45; }
  li.running { border-color: var(--kmd-accent); }
  li.attention { border-color: var(--kmd-warning); }
  li div { min-width: 0; }
  li strong { font-size: 13px; }
  li p { margin: 1px 0 0; font-size: 12px; color: var(--kmd-muted); }
  .mark { flex: none; width: 22px; height: 22px; display: grid; place-items: center; border-radius: 50%; border: 2px solid var(--kmd-stroke); font-size: 12px; font-weight: 800; }
  .running .mark { border-color: color-mix(in srgb, var(--kmd-glow) 25%, transparent); border-top-color: var(--kmd-accent); animation: turn 0.7s linear infinite; }
  .ready .mark { border-color: var(--kmd-live); color: var(--kmd-live); animation: pop 0.35s ease; }
  .attention .mark { border-color: var(--kmd-warning); color: var(--kmd-warning); animation: pop 0.35s ease; }
  .idle .mark { color: var(--kmd-muted); }

  .rig { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; min-height: 104px; align-content: start; }
  figure { margin: 0; display: grid; justify-items: center; gap: 3px; padding: 7px 6px; text-align: center; background: var(--panel); border: 1px solid var(--kmd-stroke); border-radius: var(--radius-sm); animation: arrive 0.4s ease both; }
  .art { width: 100%; height: 52px; }
  figcaption { display: grid; min-width: 0; width: 100%; }
  figcaption strong { font-size: 11px; line-height: 1.25; }
  figcaption span { font-size: 10px; color: var(--kmd-live); }
  .ghost { height: 104px; border: 1px dashed var(--kmd-stroke); border-radius: var(--radius-sm); opacity: 0.4; }
  .ghost.searching { animation: blink 1.2s ease-in-out infinite alternate; }

  @keyframes turn { to { transform: rotate(360deg); } }
  @keyframes wave { from { transform: scale(0.9); opacity: 0.7; } to { transform: scale(1.3); opacity: 0; } }
  @keyframes float { 50% { transform: translateY(-5px); } }
  @keyframes breathe { from { opacity: 0.6; } to { opacity: 1; } }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
  @keyframes arrive { from { opacity: 0; transform: translateY(12px) scale(0.92); } }
  @keyframes pop { 50% { transform: scale(1.3); } }
  @keyframes blink { from { opacity: 0.2; } to { opacity: 0.65; } }

  @media (max-width: 960px) {
    .frame { grid-template-columns: minmax(0, 580px); gap: 22px; }
    .emblem { width: 140px; height: 140px; margin-bottom: 10px; }
  }
  @media (prefers-reduced-motion: reduce) {
    .aura, .frame, .emblem img, .ring, .wave, .mark, figure, .ghost { animation: none !important; }
  }
</style>

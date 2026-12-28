// Which services are answering. The Status tab asks often while open; otherwise
// a quiet look now and then puts a mark on Settings when something is down.
import { invoke } from "@tauri-apps/api/core";
import { ui } from "./ui.svelte";

export type Service = {
  group: string; name: string; purpose: string; state: "online" | "problem" | "offline";
  ping_ms: number | null; detail: string; means: string; synced: number | null;
};

export const health = $state({ down: 0 });

export async function checkServices() {
  const services = await invoke<Service[]>("check_services");
  health.down = services.filter((service) => service.state !== "online").length;
  return services;
}

export function watchServices() {
  // Never while driving.
  const look = () => { if (!ui.gaming) void checkServices().catch(() => {}); };
  const first = window.setTimeout(look, 20_000);
  const timer = window.setInterval(look, 5 * 60_000);
  return () => { window.clearTimeout(first); window.clearInterval(timer); };
}

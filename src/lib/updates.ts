// The one look for a newer release, shared by the boot screen and the update notice.
import { invoke } from "@tauri-apps/api/core";

export type Release = { tag_name: string; body?: string | null };

const LATEST = "https://cdn.kimdog-logistics.com/KimDog_Controller/releases/latest.json";
/** The notice asks just after the boot screen has, so a fresh answer is reused. */
const FRESH_MS = 5 * 60 * 1000;

let last: { at: number; release: Release | null } | null = null;

/** What the CDN offers, in the shape `select_update` reads. */
export async function publishedReleases() {
  const response = await fetch(LATEST, { cache: "no-store", signal: AbortSignal.timeout(6000) });
  // Nothing published yet.
  if (response.status === 404) return [];
  if (!response.ok) throw new Error(`Update server answered ${response.status}`);
  const { version, notes } = await response.json() as { version: string; notes?: string };
  return [{ tag_name: `v${version}`, name: `KimDog Controller ${version}`, body: notes ?? null, draft: false, prerelease: version.includes("-") }];
}

/** The newer release, or null when up to date. Throws when it could not be checked. */
export async function findUpdate(): Promise<Release | null> {
  if (last && Date.now() - last.at < FRESH_MS) return last.release;
  const { update_channel: channel } = await invoke<{ update_channel: string }>("get_setup");
  const release = await invoke<Release | null>("select_update", { channel, releases: await publishedReleases() });
  last = { at: Date.now(), release };
  return release;
}

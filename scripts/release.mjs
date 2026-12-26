// What a signed build needs, and what `npm run publish` puts on the CDN afterwards.
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const DOWNLOADS = "https://cdn.kimdog-logistics.com/KimDog_Controller/releases";

/** Kept outside the project so it can never be committed or shared with it. */
export const keyFile = join(homedir(), ".tauri", "kimdog.key");

/** Adds the signing key to a build's environment. False when this PC has none. */
export function useSigningKey(env) {
  if (!env.TAURI_SIGNING_PRIVATE_KEY) {
    if (!existsSync(keyFile)) return false;
    env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(keyFile, "utf8").trim();
  }
  env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";
  return true;
}

/**
 * Gathers the installer, its signature and latest.json into one folder.
 * Returns that folder, or null when the build made no signed installer.
 */
export function collectRelease(bundle, out, version, notes = []) {
  const nsis = join(bundle, "nsis");
  if (!existsSync(nsis)) return null;
  const installer = readdirSync(nsis).find((file) => file.includes(`_${version}_`) && file.endsWith("-setup.exe"));
  if (!installer || !existsSync(join(nsis, `${installer}.sig`))) return null;
  // No spaces, so the address in latest.json stays simple.
  const name = installer.replaceAll(" ", "-");
  mkdirSync(out, { recursive: true });
  copyFileSync(join(nsis, installer), join(out, name));
  copyFileSync(join(nsis, `${installer}.sig`), join(out, `${name}.sig`));
  const bytes = readFileSync(join(out, name));
  const manifest = {
    version,
    // The website's download button reads these three.
    file: name,
    size: bytes.length,
    sha256: createHash("sha256").update(bytes).digest("hex"),
    pub_date: new Date().toISOString(),
    notes: notes.map((note) => `• ${note}`).join("\n"),
    platforms: {
      "windows-x86_64": {
        signature: readFileSync(join(nsis, `${installer}.sig`), "utf8").trim(),
        url: `${DOWNLOADS}/${name}`,
      },
    },
  };
  writeFileSync(join(out, "latest.json"), JSON.stringify(manifest, null, 2));
  return out;
}

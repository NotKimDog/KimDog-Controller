import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { collectRelease, useSigningKey } from "./release.mjs";
import { prepareRelease, publishedVersion } from "./changelog.mjs";

const args = process.argv.slice(2);
const env = { ...process.env };
if (env.CI === "1") env.CI = "true";

function buildFolder(target) {
  const [arch] = target?.split("-") ?? [];
  if (target?.includes("-windows")) {
    return { x86_64: "win64", i686: "win32", aarch64: "win-arm64" }[arch] ?? target;
  }
  if (target?.includes("-linux")) {
    return arch === "x86_64" ? "linux" : `linux-${arch}`;
  }
  if (target?.endsWith("-apple-darwin")) {
    return `macos-${arch}`;
  }
  if (target) return target;

  if (process.platform === "win32") {
    return { x64: "win64", ia32: "win32", arm64: "win-arm64" }[process.arch]
      ?? `windows-${process.arch}`;
  }
  if (process.platform === "linux") {
    return process.arch === "x64" ? "linux" : `linux-${process.arch === "arm64" ? "aarch64" : process.arch}`;
  }
  if (process.platform === "darwin") {
    return `macos-${process.arch === "arm64" ? "aarch64" : "x86_64"}`;
  }
  return `${process.platform}-${process.arch}`;
}

let signed = false;
if (args[0] === "build" || args[0] === "bundle") {
  let target = env.CARGO_BUILD_TARGET;
  for (let index = 1; index < args.length; index++) {
    const arg = args[index];
    if (arg === "--") break;
    if (arg === "--target" || arg === "-t") {
      target = args[++index];
    } else if (arg.startsWith("--target=")) {
      target = arg.slice("--target=".length);
    } else if (arg.startsWith("-t") && arg.length > 2) {
      target = arg.slice(2).replace(/^=/, "");
    }
  }
  const folder = buildFolder(target).replace(/[^a-zA-Z0-9_-]/g, "_");
  env.CARGO_TARGET_DIR = resolve(env.CARGO_TARGET_DIR || "builds", folder);
  // With the key on this PC, the build is signed so installed copies can update to it.
  signed = useSigningKey(env);
  if (signed) {
    const end = args.indexOf("--");
    args.splice(end < 0 ? args.length : end, 0, "--config", JSON.stringify({ bundle: { createUpdaterArtifacts: true } }));
  }
}

// A signed build is one that can reach people: it gets a new number and its changelog.
let release = null;
if (signed && args[0] === "build") {
  release = prepareRelease(fileURLToPath(new URL("..", import.meta.url)), await publishedVersion());
  console.log(`\nBuilding ${release.version}:\n${release.notes.map((note) => `  - ${note}`).join("\n")}\n`);
  // Stopping the build part way puts the files back as well.
  process.on("SIGINT", () => { release.restore(); process.exit(130); });
}

const cli = fileURLToPath(new URL("../node_modules/@tauri-apps/cli/tauri.js", import.meta.url));
const result = spawnSync(process.execPath, [cli, ...args], { env, stdio: "inherit" });
if (result.error) {
  console.error(result.error.message);
}
if (result.signal) {
  process.kill(process.pid, result.signal);
}
process.exitCode = result.status ?? 1;
if (result.status !== 0) release?.restore();

if (signed && result.status === 0) {
  const { version } = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
  const out = collectRelease(resolve(env.CARGO_TARGET_DIR, "release", "bundle"), resolve(env.CARGO_TARGET_DIR, "upload"), version, release?.notes);
  if (out) console.log(`\nBuilt ${version}. To publish it to the KimDog CDN: npm run publish`);
}

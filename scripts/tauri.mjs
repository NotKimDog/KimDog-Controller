import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const env = { ...process.env };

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

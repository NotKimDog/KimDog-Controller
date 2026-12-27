// Puts the last signed build on the KimDog CDN, and the telemetry dashboard on the website.
//   npm run publish             both, then save the release to GitHub with its installer
//   npm run publish dashboard   only the website's copy of the dashboard
//   npm run publish github      only the installer on the GitHub release, if that step failed
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { apkFolder, latestNotes } from "./android.mjs";
import { saveRelease } from "./git-release.mjs";
import { attachInstaller } from "./github-release.mjs";

const WEBSITE = process.env.KIMDOG_WEBSITE ?? "S:/Websites/kimdog-studios";
const root = fileURLToPath(new URL("..", import.meta.url));
const server = join(root, "src-tauri", "src", "web_server");

function fail(message) {
  console.error(message);
  process.exit(1);
}
if (!existsSync(WEBSITE)) fail(`The website folder was not found at ${WEBSITE}.`);

/** The website's page is the app's own dashboard, pointed at the app on this PC. */
function publishDashboard() {
  const out = join(WEBSITE, "public", "controller-dashboard");
  let page = readFileSync(join(server, "dashboard.html"), "utf8");
  const swap = (from, to) => {
    if (!page.includes(from)) fail(`dashboard.html no longer contains ${from}: update scripts/publish.mjs.`);
    page = page.replaceAll(from, to);
  };
  const app = "http://localhost:8765";
  swap("fetch('/api/telemetry')", `fetch('${app}/api/telemetry')`);
  swap("new EventSource('/api/telemetry/events", `new EventSource('${app}/api/telemetry/events`);
  // The website has its own sign-in, and may not use the app's.
  swap("void refreshWebProfile();", "");
  swap("</style>", "#account-open{display:none}\n</style>");
  swap("'/game-artwork.json'", "'game-artwork.json'");
  swap('"/controller-icon.png"', '"controller-icon.png"');
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, "index.html"), page);
  for (const file of ["game-artwork.json", "controller-icon.png"]) copyFileSync(join(server, file), join(out, file));
  console.log("Dashboard published.");
}

const releaseNotes = (version) =>
  JSON.parse(readFileSync(join(root, "src", "lib", "changelog.json"), "utf8")).find((entry) => entry.version === version)
    ?.notes ?? [];

/** The APK `npm run android` built, if there is one. */
function androidApp() {
  const file = existsSync(apkFolder) && readdirSync(apkFolder).find((name) => name.endsWith(".apk"));
  return file ? { file, path: join(apkFolder, file), version: file.match(/_([\d.]+)\.apk$/)[1] } : null;
}

function publishAndroid(releases) {
  const apk = androidApp();
  if (!apk) {
    console.warn("No Android app built, so only the PC app was published.");
    return;
  }
  const bytes = readFileSync(apk.path);
  copyFileSync(apk.path, join(releases, apk.file));
  writeFileSync(join(releases, "android.json"), JSON.stringify({
    version: apk.version,
    file: apk.file,
    size: bytes.length,
    sha256: createHash("sha256").update(bytes).digest("hex"),
    pub_date: new Date().toISOString(),
    notes: latestNotes().map((note) => `• ${note}`).join("\n"),
  }, null, 2));
  console.log(`Android app ${apk.version} published: https://cdn.kimdog-logistics.com/KimDog_Controller/releases/${apk.file}`);
}

async function publishInstaller(version) {
  const installer = join(root, "builds", "win64", "upload", `KimDog-Controller_${version}_x64-setup.exe`);
  if (!existsSync(installer)) fail(`There is no ${version} installer: npm run tauri build`);
  try {
    console.log(`Installer added to ${await attachInstaller(root, version, installer, releaseNotes(version))}`);
    const apk = androidApp();
    if (apk) console.log(`Android app added to ${await attachInstaller(root, version, apk.path, releaseNotes(version))}`);
  } catch (error) {
    console.warn(`Installer not added to GitHub: ${error.message} Try again with: npm run publish github`);
  }
}

async function publishRelease() {
  const built = join(root, "builds", "win64", "upload");
  if (!existsSync(join(built, "latest.json"))) fail("Build the app first: npm run tauri build");
  const releases = join(WEBSITE, "src", "kmd_cdn", "KimDog_Controller", "releases");
  const manifest = JSON.parse(readFileSync(join(built, "latest.json"), "utf8"));
  const { version } = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
  if (manifest.version !== version) fail(`The build is ${manifest.version} but the project is ${version}: build again.`);
  const before = join(releases, "latest.json");
  if (existsSync(before) && JSON.parse(readFileSync(before, "utf8")).version === version) {
    console.warn(`Note: ${version} is already published, so installed copies will not see this as an update.`);
  }
  mkdirSync(releases, { recursive: true });
  // latest.json last: nobody is offered a file that has not finished copying.
  for (const file of readdirSync(built).sort((a, b) => Number(a === "latest.json") - Number(b === "latest.json"))) {
    copyFileSync(join(built, file), join(releases, file));
  }
  console.log(`Version ${version} published.`);
  publishAndroid(releases);

  // The download is already live, so a GitHub problem is only reported.
  try {
    saveRelease(root, version, releaseNotes(version));
    console.log(`Saved to GitHub as v${version}.`);
  } catch (error) {
    console.warn(`Not saved to GitHub: ${error.message}`);
    return;
  }
  await publishInstaller(version);
}

if (process.argv[2] === "github") {
  await publishInstaller(JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8")).version);
} else {
  publishDashboard();
  if (process.argv[2] !== "dashboard") await publishRelease();
}

// Builds the signed Android app and puts it where `npm run publish` picks it up.
//   npm run android
// Changes under "## Unreleased" in android_app/CHANGELOG.md give it the next version number.
import { execFileSync, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { releaseLines } from "./changelog.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const app = join(root, "android_app");
const gradleFile = join(app, "app", "build.gradle.kts");
const changelog = join(app, "CHANGELOG.md");
export const apkFolder = join(root, "builds", "android", "upload");

// Android only updates an app signed with the same key, so this is made once and kept for good,
// outside the project where it can never be committed.
const signing = join(homedir(), ".kimdog-android");
const keystore = join(signing, "release.jks");
const passwordFile = join(signing, "password.txt");

const read = (path) => readFileSync(path, "utf8").replaceAll("\r\n", "\n");

/** The newest section's lines. */
export const latestNotes = () =>
  releaseLines(read(changelog).match(/^## (?!Unreleased).*\n([\s\S]*?)(?=^## |(?![\s\S]))/m)?.[1] ?? "");

/** A Java that Gradle can run on: 17 to 25. */
function findJava() {
  const installed = join(process.env.ProgramFiles ?? "C:/Program Files", "Java");
  const folders = [process.env.JAVA_HOME, ...(existsSync(installed) ? readdirSync(installed).sort().reverse().map((name) => join(installed, name)) : [])];
  const found = folders.find((folder) => {
    if (!folder || !existsSync(join(folder, "release"))) return false;
    const major = Number(read(join(folder, "release")).match(/JAVA_VERSION="(\d+)/)?.[1]);
    return major >= 17 && major <= 25;
  });
  if (!found) throw new Error("Building the Android app needs a Java JDK from version 17 to 25.");
  return found;
}

function signingKey(java) {
  if (existsSync(keystore)) {
    if (!existsSync(passwordFile)) throw new Error(`The password for the Android signing key is missing: ${passwordFile}`);
    return read(passwordFile).trim();
  }
  mkdirSync(signing, { recursive: true });
  const password = existsSync(passwordFile) ? read(passwordFile).trim() : randomBytes(24).toString("base64url");
  writeFileSync(passwordFile, password);
  execFileSync(
    join(java, "bin", "keytool"),
    ["-genkeypair", "-keystore", keystore, "-alias", "kimdog", "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000",
      "-dname", "CN=KimDog Studios", "-storepass:env", "KIMDOG_PASSWORD", "-keypass:env", "KIMDOG_PASSWORD"],
    { env: { ...process.env, KIMDOG_PASSWORD: password }, stdio: "ignore" },
  );
  console.log(`\nMade the Android signing key in ${signing}.`);
  console.log("Back that folder up. Without it, people cannot update the app; they would have to uninstall it.\n");
  return password;
}

/** Moves anything under Unreleased to a new version. Returns a way to undo it. */
function prepare() {
  const [notes, gradle] = [read(changelog), read(gradleFile)];
  const restore = () => {
    writeFileSync(changelog, notes);
    writeFileSync(gradleFile, gradle);
  };
  const section = notes.match(/^## Unreleased[^\n]*\n([\s\S]*?)(?=^## |(?![\s\S]))/m);
  if (!section || !releaseLines(section[1]).length) return restore;
  const [major, minor] = gradle.match(/versionName = "([^"]+)"/)[1].split(".").map(Number);
  const version = `${major}.${minor + 1}`;
  const date = new Date().toISOString().slice(0, 10);
  writeFileSync(changelog, notes.replace(section[0], `## Unreleased\n\n## ${version} - ${date}\n\n${section[1].trim()}\n\n`));
  writeFileSync(gradleFile, gradle
    .replace(/versionCode = (\d+)/, (_, code) => `versionCode = ${Number(code) + 1}`)
    .replace(/versionName = "[^"]+"/, `versionName = "${version}"`));
  return restore;
}

export function buildAndroid() {
  const java = findJava();
  const password = signingKey(java);
  const restore = prepare();
  const version = read(gradleFile).match(/versionName = "([^"]+)"/)[1];
  console.log(`Building the Android app ${version}...`);
  const result = spawnSync(`${process.platform === "win32" ? ".\\gradlew.bat" : "./gradlew"} assembleRelease --console=plain -q`, {
    cwd: app,
    shell: true,
    stdio: "inherit",
    env: { ...process.env, JAVA_HOME: java, KIMDOG_KEYSTORE: keystore, KIMDOG_KEYSTORE_PASSWORD: password },
  });
  const built = join(app, "app", "build", "outputs", "apk", "release", "app-release.apk");
  if (result.status !== 0 || !existsSync(built)) {
    restore();
    throw new Error("The Android app did not build.");
  }
  // Only the one just built, so an old version is never published by mistake.
  rmSync(apkFolder, { recursive: true, force: true });
  mkdirSync(apkFolder, { recursive: true });
  const apk = join(apkFolder, `KimDog-Controller-Android_${version}.apk`);
  copyFileSync(built, apk);
  console.log(`Built ${apk}`);
  return apk;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    buildAndroid();
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}

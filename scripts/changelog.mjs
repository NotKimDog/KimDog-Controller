// Before a signed build: pick the version number and write what changed.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const PUBLISHED = "https://cdn.kimdog-logistics.com/KimDog_Controller/releases/latest.json";
const FILES = ["CHANGELOG.md", "src/lib/changelog.json", "package.json", "src-tauri/tauri.conf.json", "src-tauri/Cargo.toml"];

const numbers = (version) => version.split(/[-+]/)[0].split(".").map(Number);
const newer = (a, b) => {
  const [x, y] = [numbers(a), numbers(b)];
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] > y[i];
  return false;
};

// Labelled notes are listed in this order, then the rest.
const LABELS = [
  ["New", /^(new|added)$/i],
  ["Improved", /^(improved|improvements?|changed)$/i],
  ["Bug Fix", /^(bugs?|bug ?fix(es)?|fix(es|ed)?)$/i],
];
const labelFor = (word) => LABELS.find(([, pattern]) => pattern.test(word.trim()))?.[0];

/** One change, with its label. "fix: x", "Fixed x" and anything under "### Bug Fixes" are all bug fixes. */
function labelled(text, heading) {
  const [, word, rest] = text.match(/^([A-Za-z]+(?: ?fix(?:es)?)?)\s*(?::| -| –)\s*(.+)$/i) ?? [];
  let label = word && labelFor(word);
  const note = label ? rest : text;
  label ??= heading ?? (/^(bug ?)?fix(es|ed)?\b/i.test(note) ? "Bug Fix" : undefined);
  return label ? `${label}: ${note[0].toUpperCase()}${note.slice(1)}` : note;
}

/** The changes listed in a section, one per line, grouped by label. */
export function releaseLines(text) {
  let heading;
  const notes = [];
  for (const line of text.split("\n")) {
    const title = line.match(/^###\s+(.+)/)?.[1];
    if (title) heading = labelFor(title);
    const item = line.match(/^\s*[-*]\s+(.+)/)?.[1].trim();
    if (item) notes.push(labelled(item, heading));
  }
  const rank = (note) => {
    const at = LABELS.findIndex(([label]) => note.startsWith(`${label}: `));
    return at < 0 ? LABELS.length : at;
  };
  return notes.sort((a, b) => rank(a) - rank(b));
}

/** Kept as it is when already ahead of the published one, else one patch above it. */
export function nextVersion(current, published) {
  if (!published || newer(current, published)) return current;
  const [major, minor, patch] = numbers(published);
  return `${major}.${minor}.${patch + 1}`;
}

export async function publishedVersion() {
  try {
    const response = await fetch(PUBLISHED, { cache: "no-store", signal: AbortSignal.timeout(8000) });
    return response.ok ? (await response.json()).version : null;
  } catch {
    console.warn("Could not ask the CDN which version is published: the version number is left alone.");
    return null;
  }
}

function commits(root, since) {
  try {
    const args = ["log", "--format=%s", ...(since ? [`--since=${since} 23:59`] : ["-20"])];
    return execFileSync("git", args, { cwd: root, encoding: "utf8" })
      .split("\n").map((line) => line.trim())
      .filter((line) => line && !/^(update\b|merge |initial |inital )/i.test(line));
  } catch {
    return [];
  }
}

/** Writes the version and changelog into the project. `restore` undoes it if the build fails. */
export function prepareRelease(root, published) {
  const originals = FILES.map((file) => [join(root, file), readFileSync(join(root, file), "utf8")]);
  const [markdown, json, pkg, conf, cargo] = originals.map(([, text]) => text.replaceAll("\r\n", "\n"));
  const current = JSON.parse(conf).version;
  const version = nextVersion(current, published);
  const date = new Date().toISOString().slice(0, 10);
  const history = JSON.parse(json).filter((entry) => entry.version !== version);

  const section = markdown.match(/^## Unreleased[^\n]*\n([\s\S]*?)(?=^## |(?![\s\S]))/m);
  if (!section) throw new Error("CHANGELOG.md has no '## Unreleased' heading.");
  let notes = releaseLines(section[1]);
  // A failed or repeated build of the same version keeps the notes it already had.
  if (!notes.length) notes = JSON.parse(json).find((entry) => entry.version === version)?.notes ?? releaseLines(commits(root, history[0]?.date).map((line) => `- ${line}`).join("\n"));
  if (!notes.length) notes = ["Fixes and improvements."];

  const entry = `## ${version} - ${date}\n${notes.map((note) => `- ${note}`).join("\n")}\n\n`;
  const rest = markdown.slice(section.index + section[0].length)
    .replace(new RegExp(`^## ${version.replaceAll(".", "\\.")} [\\s\\S]*?(?=^## |(?![\\s\\S]))`, "m"), "");
  const written = [
    `${markdown.slice(0, section.index)}## Unreleased\n\n${entry}${rest}`,
    JSON.stringify([{ version, date, notes }, ...history].slice(0, 30), null, 2) + "\n",
    pkg.replace(/("version"\s*:\s*")[^"]+(")/, `$1${version}$2`),
    conf.replace(/("version"\s*:\s*")[^"]+(")/, `$1${version}$2`),
    cargo.replace(/^(version\s*=\s*")[^"]+(")/m, `$1${version}$2`),
  ];
  originals.forEach(([path], i) => writeFileSync(path, written[i]));
  return { version, notes, restore: () => originals.forEach(([path, text]) => writeFileSync(path, text)) };
}

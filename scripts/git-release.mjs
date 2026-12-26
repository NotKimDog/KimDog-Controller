// Saves a published release to GitHub: one commit, a version tag, and a push.
// The repository is public, so anything that looks private stops it.
import { execFileSync } from "node:child_process";
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const RISKY_NAME = /(^|\/)(\.env(\..+)?|local\.properties)$|\.(key|pem|pfx|p12|jks|keystore|dpapi)$/i;
const RISKY_TEXT = /-----BEGIN [A-Z ]*PRIVATE KEY-----|untrusted comment: (rsign|minisign) (encrypted )?secret key|\bkdc_[A-Za-z0-9_-]{43}\b|\bgh[pousr]_[A-Za-z0-9]{30,}|\bAIza[0-9A-Za-z_-]{35}/;

/** Why a file must not be published, or nothing when it looks fine. */
export function risk(name, text) {
  if (RISKY_NAME.test(name)) return "its name is one used for keys or settings";
  if (RISKY_TEXT.test(text)) return "it contains what looks like a key or token";
}

export function saveRelease(root, version, notes) {
  const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }).trim();
  git("add", "--all");
  const staged = git("diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z").split("\0").filter(Boolean);
  for (const name of staged) {
    const path = join(root, name);
    const why = risk(name, statSync(path).size < 1024 * 1024 ? readFileSync(path, "utf8") : "");
    if (why) {
      git("reset", "--quiet");
      throw new Error(`Nothing was sent to GitHub: ${name} was held back because ${why}.`);
    }
  }
  if (git("diff", "--cached", "--name-only")) {
    git("commit", "--quiet", "-m", `Release ${version}`, "-m", notes.map((note) => `- ${note}`).join("\n"));
  }
  if (!git("tag", "--list", `v${version}`)) git("tag", `v${version}`);
  git("push", "--quiet", "origin", "HEAD", `v${version}`);
}

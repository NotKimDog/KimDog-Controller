// Puts the installer on the GitHub release for a version that has already been tagged and pushed.
// Signs in with the same saved GitHub login `git push` uses; it is never printed or written anywhere.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { basename } from "node:path";

function savedToken(root) {
  const answer = execFileSync("git", ["credential", "fill"], {
    cwd: root,
    input: "protocol=https\nhost=github.com\n\n",
    encoding: "utf8",
  });
  const token = answer.match(/^password=(.+)$/m)?.[1]?.trim();
  if (!token) throw new Error("Git has no saved GitHub sign-in.");
  return token;
}

function repository(root) {
  const remote = execFileSync("git", ["remote", "get-url", "origin"], { cwd: root, encoding: "utf8" }).trim();
  const name = remote.match(/github\.com[:/]([^/]+\/[^/]+?)(\.git)?$/)?.[1];
  if (!name) throw new Error("The origin remote is not a GitHub repository.");
  return name;
}

export async function attachInstaller(root, version, file, notes, { token, repo, request = fetch } = {}) {
  token ??= savedToken(root);
  repo ??= repository(root);
  const api = `https://api.github.com/repos/${repo}`;
  const headers = {
    Accept: "application/vnd.github+json",
    Authorization: `Bearer ${token}`,
    "User-Agent": "KimDog-Controller-publish",
  };
  const call = async (url, options = {}, allow = []) => {
    const response = await request(url, { ...options, headers: { ...headers, ...options.headers } });
    if (allow.includes(response.status)) return null;
    if (!response.ok) throw new Error(`GitHub answered ${response.status} ${response.statusText}.`);
    return response.status === 204 ? null : response.json();
  };

  const tag = `v${version}`;
  const release =
    (await call(`${api}/releases/tags/${tag}`, {}, [404])) ??
    (await call(`${api}/releases`, {
      method: "POST",
      body: JSON.stringify({
        tag_name: tag,
        name: `KimDog Controller ${version}`,
        body: notes.map((note) => `- ${note}`).join("\n"),
      }),
    }));

  // Publishing the same version again replaces its installer.
  const name = basename(file);
  const old = release.assets?.find((asset) => asset.name === name);
  if (old) await call(`${api}/releases/assets/${old.id}`, { method: "DELETE" });
  const upload = release.upload_url.replace(/\{.*\}$/, "");
  await call(`${upload}?name=${encodeURIComponent(name)}`, {
    method: "POST",
    headers: { "Content-Type": "application/octet-stream" },
    body: readFileSync(file),
  });
  return release.html_url;
}

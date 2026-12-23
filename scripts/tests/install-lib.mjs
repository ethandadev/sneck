// What the tests of both install scripts share: a stand-in for the app, and a
// local server that answers like GitHub and can misbehave.

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { after } from "node:test";

const leftovers = [];
after(() => leftovers.forEach((remove) => remove()));

// The name has spaces, so every test also proves that paths with spaces work.
export function temporaryFolder() {
  const folder = mkdtempSync(join(tmpdir(), "sneck install test "));
  leftovers.push(() => rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
  return folder;
}

let program;
export function fakeProgram() {
  if (!program) {
    program = join(temporaryFolder(), process.platform === "win32" ? "fake.exe" : "fake");
    const source = fileURLToPath(new URL("fake-sneck.rs", import.meta.url));
    const result = spawnSync("rustc", ["--edition", "2021", "-o", program, source], { encoding: "utf8" });
    if (result.status !== 0) throw new Error(`rustc: ${result.error ?? result.stderr}`);
  }
  return program;
}

// releases: { "0.2.0": { name, file, cut, wrongSum, noSum, noRecord } }
export async function startServer(releases) {
  const requests = [];
  const server = createServer((request, response) => {
    requests.push(request.url);
    if (request.url === "/releases") {
      const list = Object.keys(releases).map((version) => ({ tag_name: `v${version}`, prerelease: true }));
      response.end(JSON.stringify([{ tag_name: "nightly" }, ...list], null, 2));
      return;
    }
    const [, version, file] = /^\/download\/v([^/]+)\/(.+)$/.exec(request.url) ?? [];
    const release = releases[version];
    if (release && file === "SHA256SUMS") {
      const sum = createHash("sha256").update(readFileSync(release.file)).digest("hex");
      const shown = release.wrongSum ? "0".repeat(64) : sum;
      response.end(`${"1".repeat(64)}  another-file\n${release.noSum ? "" : `${shown}  ${release.name}\n`}`);
    } else if (release && !release.noRecord && file === `sneck-${version}.sigstore.json`) {
      response.end("{}");
    } else if (release && file === release.name) {
      const content = readFileSync(release.file);
      response.writeHead(200, { "content-length": content.length });
      if (release.cut) {
        response.write(content.subarray(0, content.length >> 1), () => response.destroy());
      } else {
        response.end(content);
      }
    } else {
      response.writeHead(404).end();
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  leftovers.push(() => server.close());
  return { address: `http://127.0.0.1:${server.address().port}`, requests };
}

// Waits for the script itself and not for its output to close, because the app
// that it starts may keep that open.
export function start(command, args, options) {
  const child = spawn(command, args, { stdio: ["ignore", "pipe", "pipe"], ...options });
  let output = "";
  child.stdout.on("data", (data) => { output += data; });
  child.stderr.on("data", (data) => { output += data; });
  const ended = new Promise((resolve, reject) => {
    child.on("error", reject);
    child.on("exit", (status, signal) => setTimeout(() => {
      child.stdout.destroy();
      child.stderr.destroy();
      resolve({ status, signal, output });
    }, 50));
  });
  return { child, ended };
}

export async function until(check) {
  const end = Date.now() + 60_000;
  while (!check()) {
    if (Date.now() > end) throw new Error(`This never came true: ${check}`);
    await new Promise((done) => setTimeout(done, 20));
  }
}

export function stateFolder(folder) {
  const state = join(folder, "state");
  if (!existsSync(state)) mkdirSync(state);
  return state;
}

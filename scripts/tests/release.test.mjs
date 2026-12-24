// Tests of the scripts that the release workflow runs.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { after, test } from "node:test";

import { start } from "./install-lib.mjs";
import { appVersion, sha256 } from "../release/lib.mjs";
import { packageApp } from "../release/package.mjs";

const release = fileURLToPath(new URL("../release/", import.meta.url));
const skip = process.platform === "win32" ? "uses Linux and macOS tools" : false;
const folders = [];
after(() => folders.forEach((folder) => rmSync(folder, { recursive: true, force: true })));

function temporaryFolder() {
  const folder = mkdtempSync(join(tmpdir(), "sneck release test "));
  folders.push(folder);
  return folder;
}

function run(command, args, options) {
  const result = spawnSync(command, args, { encoding: "utf8", ...options });
  return { status: result.status, output: result.stdout + result.stderr };
}

test("a release needs the version in Cargo.toml and a tag that is still free", () => {
  const script = join(release, "version.mjs");
  const version = appVersion();
  const folder = temporaryFolder();
  const git = (...args) => {
    const { status, output } = run("git", args, { cwd: folder, input: "" });
    assert.equal(status, 0, output);
    return output.trim();
  };
  const print = (...tag) => run(process.execPath, [script, ...tag], { cwd: folder });
  git("init", "--quiet");

  assert.equal(print().status, 1, "no answer from the repository counted as no tag");
  git("remote", "add", "origin", folder);
  assert.deepEqual(print(), { status: 0, output: `${version}\n` });
  git("update-ref", `refs/tags/v${version}`, git("hash-object", "-w", "--stdin"));
  const taken = print();
  assert.equal(taken.status, 1);
  assert.match(taken.output, /exists already/);

  // Started by pushing that tag, it is there of course.
  assert.deepEqual(print(`v${version}`), { status: 0, output: `${version}\n` });
  for (const tag of [version, `v${version}.1`, "v99.0.0", `v${version}-beta`]) {
    assert.equal(print(tag).status, 1, tag);
  }
});

test("only the version of the workspace counts", () => {
  const folder = temporaryFolder();
  const write = (text) => writeFileSync(join(folder, "Cargo.toml"), text);
  write('[package]\nversion = "9.9.9"\n[workspace.package]\nedition = "2024"\nversion = "1.2.3"\n[other]\nversion = "8.8.8"\n');
  assert.equal(appVersion(folder), "1.2.3");
  write('[workspace.package]\nversion = "1.2.3-beta"\n');
  assert.throws(() => appVersion(folder), /no workspace version/);
  write('[workspace.package]\nedition = "2024"\n[other]\nversion = "8.8.8"\n');
  assert.throws(() => appVersion(folder), /no workspace version/);
});

test("Node is used only if its checksum is right", { skip }, async () => {
  const folder = temporaryFolder();
  const inside = join(folder, "node-v1.0.0-test");
  mkdirSync(join(inside, "bin"), { recursive: true });
  writeFileSync(join(inside, "bin", "node"), "program", { mode: 0o755 });
  writeFileSync(join(inside, "LICENSE"), "license");
  const file = join(folder, "node-v1.0.0-test.tar.xz");
  assert.equal(run("tar", ["-cJf", file, "-C", folder, "node-v1.0.0-test"]).status, 0);

  let answers = 0;
  const server = createServer((request, response) => {
    answers += 1;
    if (request.url !== "/v1.0.0/node-v1.0.0-test.tar.xz") response.writeHead(404);
    response.end(readFileSync(file));
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  after(() => server.close());

  // In a process of its own, because it blocks and the server must answer.
  const store = join(folder, "store");
  const fetch = async (sum) => {
    const code = `
      import { fetchNode } from ${JSON.stringify(join(release, "fetch-node.mjs"))};
      const [folder, source, sha256] = process.argv.slice(1);
      const runtime = { version: "1.0.0", archives: { test: { file: "node-v1.0.0-test.tar.xz", sha256 } } };
      process.stdout.write(fetchNode("test", { runtime, folder, source, protocol: "=http" }));`;
    return start(process.execPath,
      ["--input-type=module", "--eval", code, store, `http://127.0.0.1:${server.address().port}`, sum],
      { env: { ...process.env, no_proxy: "127.0.0.1" } }).ended;
  };

  const wrong = await fetch("0".repeat(64));
  assert.equal(wrong.status, 1);
  assert.match(wrong.output, /has checksum .* expected 0000/);
  assert.deepEqual(readdirSync(store), []);

  const good = await fetch(sha256(file));
  assert.equal(good.status, 0, good.output);
  assert.equal(readFileSync(join(good.output, "node"), "utf8"), "program");
  assert.equal(readFileSync(join(good.output, "LICENSE"), "utf8"), "license");
  assert.equal(readdirSync(store).length, 1);

  answers = 0;
  assert.equal((await fetch(sha256(file))).output, good.output);
  assert.equal(answers, 0, "the second run downloaded it again");
});

test("the pinned Node files belong to one version", () => {
  const pinned = JSON.parse(readFileSync(join(release, "node-runtime.json"), "utf8"));
  for (const [target, { file, sha256: sum }] of Object.entries(pinned.archives)) {
    assert.match(file, new RegExp(`^node-v${pinned.version}-${target}\\.(tar\\.xz|zip)$`));
    assert.match(sum, /^[0-9a-f]{64}$/);
  }
});

function fakeNode(folder) {
  const node = join(folder, "node files");
  mkdirSync(node);
  for (const name of ["node", "node.exe", "LICENSE"]) writeFileSync(join(node, name), name);
  return node;
}

test("the Mac package holds the app, Node and its license", { skip }, () => {
  const folder = temporaryFolder();
  const app = join(folder, "Sneck.app");
  mkdirSync(join(app, "Contents/MacOS"), { recursive: true });
  writeFileSync(join(app, "Contents/MacOS/sneck"), "program", { mode: 0o755 });
  writeFileSync(join(app, "Contents/Info.plist"),
    "<dict><key>CFBundleShortVersionString</key>\n\t<string>1.2.3</string></dict>");
  const node = fakeNode(folder);
  const output = join(folder, "out");
  assert.throws(() => packageApp("macos", app, output, { version: "1.2.4", node }), /says it is 1\.2\.3/);

  const file = packageApp("macos", app, output, { version: "1.2.3", node });
  assert.equal(file, join(output, "sneck-1.2.3-macos-arm64.tar.gz"));
  const unpacked = join(folder, "unpacked");
  mkdirSync(unpacked);
  assert.equal(run("tar", ["-xzf", file, "-C", unpacked]).status, 0);
  assert.deepEqual(readdirSync(unpacked), ["Sneck.app"]);
  const contents = join(unpacked, "Sneck.app/Contents");
  assert.equal(readFileSync(join(contents, "Resources/licenses/node.txt"), "utf8"), "LICENSE");
  for (const program of ["MacOS/sneck", "Helpers/node"]) {
    assert.ok(statSync(join(contents, program)).mode & 0o100, `${program} cannot run`);
  }
  assert.ok(!existsSync(join(app, "Contents/Helpers")), "the built app was changed");
});

test("the Windows package holds the app, Node and its license", { skip }, () => {
  const folder = temporaryFolder();
  const built = join(folder, "sneck.exe");
  writeFileSync(built, "program");
  const node = fakeNode(folder);
  const output = join(folder, "out");
  const file = packageApp("windows", built, output, { version: "1.2.3", node });
  assert.equal(file, join(output, "sneck-1.2.3-windows-x64.zip"));
  const list = run("unzip", ["-Z1", file]).output.trim().split("\n").sort();
  assert.deepEqual(list, ["licenses/", "licenses/node.txt", "node.exe", "sneck.exe"]);

  writeFileSync(built, "something VCRUNTIME140.dll something");
  assert.throws(() => packageApp("windows", built, output, { version: "1.2.3", node }), /Visual C\+\+ runtime/);
  assert.throws(() => packageApp("linux", built, output), /Name macos or windows/);
  assert.throws(() => packageApp("windows", join(folder, "nothing"), output), /no built app/);
});

test("a package can hold further programs and files", { skip }, () => {
  const folder = temporaryFolder();
  const node = fakeNode(folder);
  const more = join(folder, "more");
  writeFileSync(more, "more");
  const options = {
    version: "1.2.3", node, programs: { esbuild: more }, files: { "data.gz": more, "licenses/esbuild.txt": more },
  };

  const app = join(folder, "Sneck.app");
  mkdirSync(join(app, "Contents/MacOS"), { recursive: true });
  writeFileSync(join(app, "Contents/Info.plist"), "<key>CFBundleShortVersionString</key><string>1.2.3</string>");
  const mac = run("tar", ["-tzf", packageApp("macos", app, join(folder, "out"), options)]).output;
  for (const name of ["Helpers/esbuild", "Resources/data.gz", "Resources/licenses/esbuild.txt"]) {
    assert.ok(mac.includes(`Sneck.app/Contents/${name}\n`), name);
  }

  const built = join(folder, "sneck.exe");
  writeFileSync(built, "program");
  const windows = run("unzip", ["-Z1", packageApp("windows", built, join(folder, "out"), options)]).output;
  assert.deepEqual(windows.trim().split("\n").sort(), [
    "data.gz", "esbuild.exe", "licenses/", "licenses/esbuild.txt", "licenses/node.txt", "node.exe", "sneck.exe",
  ]);
});

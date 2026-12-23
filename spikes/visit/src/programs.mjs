// Runs in the Node that ships with Sneck. It starts esbuild, loads a native
// module and prints what it found as one line of JSON.
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { gunzipSync } from "node:zlib";

const [esbuild, packed, folder] = process.argv.slice(2);
const found = { node: process.versions.node, esbuild: null, esbuildError: null, module: false };

const options = { encoding: "utf8", timeout: 20_000, windowsHide: true };
const built = spawnSync(esbuild, ["--loader=ts"], { ...options, input: "let ready: boolean = true;" });
found.esbuildError = built.error?.errno ?? null;
if (built.stdout?.trim() === "let ready = true;") {
  found.esbuild = spawnSync(esbuild, ["--version"], options).stdout.trim();
}

// The module is packed so that the install script does not sign it. Extensions
// bring modules that others signed, or nobody.
try {
  const file = join(folder, "module.node");
  writeFileSync(file, gunzipSync(readFileSync(packed)));
  const loaded = { exports: {} };
  process.dlopen(loaded, file);
  found.module = loaded.exports.answer === 42;
} catch {
  found.module = false;
}

console.log(JSON.stringify(found));

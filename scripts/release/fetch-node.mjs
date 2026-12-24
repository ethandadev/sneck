// Downloads the Node that ships with Sneck, checks it against the checksum in
// node-runtime.json and prints the folder that holds the program and its license.
//
// Usage: node scripts/release/fetch-node.mjs darwin-arm64|linux-x64|win-x64

import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync } from "node:fs";
import { join } from "node:path";

import { isMain, root, run, sha256, system } from "./lib.mjs";

const pinned = JSON.parse(readFileSync(new URL("node-runtime.json", import.meta.url), "utf8"));

export function fetchNode(target, options = {}) {
  const { runtime = pinned, folder = join(root, ".local", "node") } = options;
  const { source = "https://nodejs.org/dist", protocol = "=https" } = options;
  const archive = Object.hasOwn(runtime.archives, target) ? runtime.archives[target] : undefined;
  if (!archive) {
    throw new Error(`Name one of ${Object.keys(runtime.archives).join(", ")}`);
  }
  // The checksum is part of the name, so a changed pin never finds an old copy.
  const ready = join(folder, `${target}-${archive.sha256.slice(0, 16)}`);
  if (existsSync(ready)) return ready;

  mkdirSync(folder, { recursive: true });
  const work = mkdtempSync(join(folder, "download-"));
  try {
    const file = join(work, archive.file);
    run(system("curl"), [
      "--proto", protocol, "--tlsv1.2", "--fail", "--silent", "--show-error", "--location",
      "--retry", "3", "--output", file, `${source}/v${runtime.version}/${archive.file}`,
    ]);
    const actual = sha256(file);
    if (actual !== archive.sha256) {
      throw new Error(`${archive.file} has checksum ${actual}, expected ${archive.sha256}`);
    }

    const zip = archive.file.endsWith(".zip");
    const inside = archive.file.replace(/\.(zip|tar\.xz)$/, "");
    const wanted = [zip ? "node.exe" : "bin/node", "LICENSE"];
    const members = wanted.map((name) => `${inside}/${name}`);
    if (zip && process.platform !== "win32") {
      run("unzip", ["-q", file, ...members, "-d", work]);
    } else {
      run(system("tar"), ["-xf", file, "-C", work, ...members]);
    }

    const result = join(work, "result");
    mkdirSync(result);
    renameSync(join(work, members[0]), join(result, zip ? "node.exe" : "node"));
    renameSync(join(work, members[1]), join(result, "LICENSE"));
    renameSync(result, ready);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
  return ready;
}

if (isMain(import.meta.url)) console.log(fetchNode(process.argv[2]));

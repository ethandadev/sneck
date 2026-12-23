// Puts the built test app into the same package as a release of Sneck, together
// with esbuild and the native module that it tries to load.
//
// Usage: node spikes/visit/tools/package.mjs macos|windows VERSION FOLDER [debug]

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { gzipSync } from "node:zlib";

import { isMain, root } from "../../../scripts/release/lib.mjs";
import { packageApp } from "../../../scripts/release/package.mjs";

const systems = {
  macos: {
    app: "bundle/macos/Sneck.app",
    module: "libsneck_visit_module.dylib",
    esbuild: "@esbuild/darwin-arm64/bin/esbuild",
  },
  windows: {
    app: "sneck.exe",
    module: "sneck_visit_module.dll",
    esbuild: "@esbuild/win32-x64/esbuild.exe",
  },
};

export function packageVisit(kind, version, output, profile = "release") {
  const system = systems[kind];
  if (!system) throw new Error("Name macos or windows");
  const built = join(root, "target", profile);
  // pnpm keeps the program for this system next to the esbuild package.
  const own = createRequire(import.meta.url).resolve("esbuild/package.json");
  const esbuild = createRequire(own).resolve(system.esbuild);
  const work = mkdtempSync(join(tmpdir(), "sneck-visit-"));
  try {
    const module = join(work, "module.node.gz");
    writeFileSync(module, gzipSync(readFileSync(join(built, system.module))));
    return packageApp(kind, join(built, system.app), output, {
      version,
      programs: { esbuild },
      files: { "module.node.gz": module, "licenses/esbuild.txt": join(dirname(own), "LICENSE.md") },
    });
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (isMain(import.meta.url)) console.log(packageVisit(...process.argv.slice(2, 6)));

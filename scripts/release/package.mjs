// Puts the built app and Node into one file.
//
// Usage: node scripts/release/package.mjs macos path/to/Sneck.app folder
//        node scripts/release/package.mjs windows path/to/sneck.exe folder

import {
  chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

import { fetchNode } from "./fetch-node.mjs";
import { appVersion, isMain, run, system } from "./lib.mjs";

function addNode(node, program, licenses) {
  copyFileSync(join(node, program.endsWith(".exe") ? "node.exe" : "node"), program);
  chmodSync(program, 0o755);
  mkdirSync(licenses, { recursive: true });
  copyFileSync(join(node, "LICENSE"), join(licenses, "node.txt"));
}

// Puts further files into the package. The keys are paths from where resources go.
function addFiles(files, folder) {
  for (const [name, from] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, name)), { recursive: true });
    copyFileSync(from, join(folder, name));
  }
}

function packageMac(built, stage, output, { version, node, programs, files }) {
  const app = join(stage, "Sneck.app");
  cpSync(built, app, { recursive: true, verbatimSymlinks: true });
  const information = readFileSync(join(app, "Contents/Info.plist"), "utf8");
  const found = /<key>CFBundleShortVersionString<\/key>\s*<string>([^<]*)</.exec(information)?.[1];
  if (found !== version) throw new Error(`The app says it is ${found}, expected ${version}`);

  mkdirSync(join(app, "Contents/Helpers"));
  addNode(node, join(app, "Contents/Helpers/node"), join(app, "Contents/Resources/licenses"));
  for (const [name, from] of Object.entries(programs)) {
    copyFileSync(from, join(app, "Contents/Helpers", name));
    chmodSync(join(app, "Contents/Helpers", name), 0o755);
  }
  addFiles(files, join(app, "Contents/Resources"));

  const file = join(output, `sneck-${version}-macos-arm64.tar.gz`);
  // Without this, tar on macOS adds a hidden ._ file next to files with attributes.
  const env = { ...process.env, COPYFILE_DISABLE: "1" };
  run("tar", ["--no-xattrs", "-czf", file, "-C", stage, "Sneck.app"], { env });
  return file;
}

function packageWindows(built, stage, output, { version, node, programs, files }) {
  if (readFileSync(built).toString("latin1").toLowerCase().includes("vcruntime140.dll")) {
    throw new Error("sneck.exe needs the Visual C++ runtime, which a new PC does not have");
  }
  copyFileSync(built, join(stage, "sneck.exe"));
  addNode(node, join(stage, "node.exe"), join(stage, "licenses"));
  for (const [name, from] of Object.entries(programs)) copyFileSync(from, join(stage, `${name}.exe`));
  addFiles(files, stage);

  const file = join(output, `sneck-${version}-windows-x64.zip`);
  rmSync(file, { force: true });
  const contents = readdirSync(stage);
  if (process.platform === "win32") {
    run(system("tar"), ["-a", "-cf", file, "-C", stage, ...contents]);
  } else {
    run("zip", ["-q", "-X", "-r", file, ...contents], { cwd: stage });
  }
  return file;
}

// `programs` and `files` add to a package. Only the test app of milestone 0 does.
export function packageApp(kind, built, output, options = {}) {
  if (!["macos", "windows"].includes(kind)) throw new Error("Name macos or windows");
  if (!built || !existsSync(built)) throw new Error(`There is no built app at ${built}`);
  if (!output) throw new Error("Name the folder to write to");
  const mac = kind === "macos";
  const { version = appVersion(), programs = {}, files = {} } = options;
  const node = options.node ?? fetchNode(mac ? "darwin-arm64" : "win-x64");
  mkdirSync(output, { recursive: true });
  const stage = mkdtempSync(join(tmpdir(), "sneck-package-"));
  try {
    const make = mac ? packageMac : packageWindows;
    return make(resolve(built), stage, resolve(output), { version, node, programs, files });
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}

if (isMain(import.meta.url)) console.log(packageApp(...process.argv.slice(2, 5)));

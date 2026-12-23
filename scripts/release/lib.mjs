import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const root = fileURLToPath(new URL("../..", import.meta.url));

const windows = process.platform === "win32";

// Git for Windows brings a tar and a curl that behave differently, so take the
// ones that are part of Windows.
export function system(name) {
  return windows ? join(process.env.SystemRoot, "System32", `${name}.exe`) : name;
}

export function run(command, args, options = {}) {
  execFileSync(command, args, { stdio: ["ignore", "ignore", "inherit"], ...options });
}

export function sha256(file) {
  return createHash("sha256").update(readFileSync(file)).digest("hex");
}

// The version in Cargo.toml is the version of every release.
export function appVersion(folder = root) {
  const manifest = readFileSync(join(folder, "Cargo.toml"), "utf8");
  const section = manifest.split(/^\[workspace\.package\]$/m)[1]?.split(/^\[/m)[0] ?? "";
  const version = /^version = "(\d+\.\d+\.\d+)"$/m.exec(section)?.[1];
  if (!version) throw new Error("Cargo.toml has no workspace version such as 0.2.0");
  return version;
}

export function isMain(url) {
  return Boolean(process.argv[1]) && url === pathToFileURL(process.argv[1]).href;
}

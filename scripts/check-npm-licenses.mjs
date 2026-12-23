// Fails if an installed npm package has a license that is not on the list.
// deny.toml does the same for Rust crates.
//
// Some packages are installed on one system only, so checks.yml runs this on
// Linux and native.yml runs it on macOS and Windows.

import { execSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const allowed = new Set([
  "0BSD",
  "Apache-2.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "MIT",
  "MPL-2.0",
  "OFL-1.1",
]);

// Permissive, and only used by jsdom in tests.
const exceptions = new Map([["lru-cache", "BlueOak-1.0.0"]]);

function permitted(expression) {
  const terms = expression.replace(/[()]/g, "").trim();
  const choice = terms.includes(" OR ");
  const all = terms.includes(" AND ");
  // A mix depends on the brackets, so a person has to read it.
  if (choice && all) return false;
  if (choice) return terms.split(" OR ").some((term) => allowed.has(term));
  return terms.split(" AND ").every((term) => allowed.has(term));
}

const root = new URL("..", import.meta.url);
// Goes through a shell, because pnpm is a .cmd file on Windows.
const output = execSync("pnpm licenses list --json", {
  cwd: fileURLToPath(root),
  encoding: "utf8",
  maxBuffer: 64 * 1024 * 1024,
});

const lockFile = readFileSync(new URL("pnpm-lock.yaml", root), "utf8");
const [, locked] = lockFile.split(/^(?:packages|snapshots):$/m);
const total = locked.match(/^  \S.*:$/gm).length;

let checked = 0;
let rejected = 0;
for (const [license, packages] of Object.entries(JSON.parse(output))) {
  checked += packages.flatMap(({ versions }) => versions).length;
  if (permitted(license)) continue;
  for (const { name, versions } of packages) {
    if (exceptions.get(name) === license) continue;
    console.error(`${name} ${versions.join(", ")}: ${license}`);
    rejected += 1;
  }
}

if (checked === 0) {
  console.error("No packages were found. Run pnpm install first.");
  process.exitCode = 1;
} else if (rejected > 0) {
  process.exitCode = 1;
} else {
  console.log(`All ${checked} installed npm packages have an allowed license.`);
  console.log(`Not checked here: ${total - checked} for other systems.`);
}

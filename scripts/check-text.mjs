// Fails if a text file contains an em dash, typed directly or as an escape.
// It covers comments and documents too, because the writing rules are the same.
//
// Usage: node scripts/check-text.mjs [folder of another repository]
//
// Code that has to handle the character as data can say so in a comment on the
// same line or the line above: em-dash-ok, then the reason.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const skipped = [
  /^tests\/extensions\//, // written by other people and kept byte for byte
  /^(Cargo\.lock|pnpm-lock\.yaml)$/,
];
const typed = String.fromCodePoint(0x2014);
const escaped = [
  /&(?:mdash|#0*8212|#x0*2014);/i, // HTML
  /\\(?:u|U0000)2014|\\[ux]\{0*2014\}/, // JSON, TypeScript, TOML and Rust
  /\\0{0,2}2014(?![0-9a-f])/i, // CSS
];
const allowed = "em-dash-ok";

const root = process.argv[2] ?? fileURLToPath(new URL("..", import.meta.url));
const files = execFileSync(
  "git",
  ["ls-files", "-z", "--cached", "--others", "--exclude-standard"],
  { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
)
  .split("\0")
  .filter((file) => file && !skipped.some((pattern) => pattern.test(file)));

let checked = 0;
let found = 0;
for (const file of files) {
  let content;
  try {
    content = readFileSync(join(root, file));
  } catch (error) {
    // A deleted file stays in the list until the deletion is staged. A folder
    // here is a nested repository or a linked folder.
    if (error.code === "ENOENT" || error.code === "EISDIR") continue;
    throw error;
  }
  if (content.includes(0)) continue;
  checked += 1;
  const lines = content.toString("utf8").split("\n");
  lines.forEach((line, index) => {
    if (!line.includes(typed) && !escaped.some((form) => form.test(line))) return;
    if (line.includes(allowed) || lines[index - 1]?.includes(allowed)) return;
    console.error(`${file}:${index + 1}: em dash`);
    found += 1;
  });
}

if (checked === 0) {
  console.error("No files were checked.");
  process.exitCode = 1;
} else if (found > 0) {
  console.error(`${found} found. Use a comma, a colon or a new sentence.`);
  process.exitCode = 1;
} else {
  console.log(`No em dashes in ${checked} files.`);
}

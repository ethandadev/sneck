// Prints the version of the next release. With a tag, it fails unless the tag
// is that version. Without one, it fails if that version already has a tag,
// because the release would use the tag as it is, even if it names another commit.
//
// Usage: node scripts/release/version.mjs [tag]

import { execFileSync } from "node:child_process";

import { appVersion } from "./lib.mjs";

const version = appVersion();
const tag = process.argv[2];
let problem;
if (tag) {
  if (tag !== `v${version}`) problem = `The tag ${tag} does not match version ${version} in Cargo.toml.`;
} else {
  // This throws if git cannot reach the repository, so no answer never counts as no tag.
  const found = execFileSync("git", ["ls-remote", "origin", `refs/tags/v${version}`], { encoding: "utf8" });
  if (found) problem = `v${version} exists already. Raise the version in Cargo.toml first.`;
}
if (problem) {
  console.error(problem);
  process.exit(1);
}
console.log(version);

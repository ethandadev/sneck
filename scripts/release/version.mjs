// Prints the version of the next release. With a tag, it fails unless the tag
// is that version.
//
// Usage: node scripts/release/version.mjs [tag]

import { appVersion } from "./lib.mjs";

const version = appVersion();
const tag = process.argv[2];
if (tag && tag !== `v${version}`) {
  console.error(`The tag ${tag} does not match version ${version} in Cargo.toml.`);
  process.exit(1);
}
console.log(version);

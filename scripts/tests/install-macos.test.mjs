// Runs the real install script for macOS against a local server. Apple's tools
// are replaced by stand-ins that write down how they were called. On a Mac only
// the ones that need a certificate or a screen are, so there the test also
// proves that the script works with that system's bash, tar, ps and plutil.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

import { fakeProgram, startServer, start, stateFolder, temporaryFolder } from "./install-lib.mjs";

const script = fileURLToPath(new URL("../install/install-macos.sh", import.meta.url));
const mac = process.platform === "darwin";
const skip = process.platform === "win32" ? "bash script for macOS" : false;

const development = "Apple Development: Test Person (AAAAAAAAAA)";
const developerId = "Developer ID Application: Test Person (BBBBBBBBBB)";
const fingerprints = {
  [development]: "A".repeat(40),
  [developerId]: "B".repeat(40),
  "Apple Development: Second Person (CCCCCCCCCC)": "C".repeat(40),
};

const everywhere = {
  open: `"$1/Contents/MacOS/sneck" >/dev/null 2>&1 &`,
  security: `
number=0
while IFS= read -r line; do
  number=$((number + 1))
  printf '  %s) %s\\n' "$number" "$line"
done <"$FAKES/identities"
printf '     %s valid identities found\\n' "$number"`,
  // A signature is a file with the name of the certificate.
  codesign: `
printf '%s\\n' "codesign $*" >>"$FAKES/log"
for last in "$@"; do :; done
if [ -d "$last" ]; then mark=$last/Contents/signed-by; else mark=$last.signed-by; fi
rule() { sed 's/^/identifier "sneck.launcher" and signer /' "$mark"; }
case $* in
  "--display --verbose=2 "*) [ -f "$mark" ] && sed 's/^/Authority=/' "$mark" >&2 && echo 'Authority=Apple Root CA' >&2 ;;
  "--display --requirements - "*) [ -f "$mark" ] && rule | sed 's/^/designated => /' ;;
  "--verify -R="*) [ "$2" = "-R==$(rule)" ] || [ "$2" = "-R=$(rule)" ] ;;
  "--verify --deep --strict "*) [ -f "$mark" ] && [ ! -e "$last/Contents/damaged" ] && [ ! -e "$FAKES/check-fails" ] ;;
  "--force --sign "*)
    [ ! -e "$FAKES/signing-fails" ] || exit 1
    sed -n "s/^$3 \\"\\(.*\\)\\"$/\\1/p" "$FAKES/identities" >"$mark" ;;
  *) exit 9 ;;
esac`,
  xcrun: `
printf '%s\\n' "xcrun $*" >>"$FAKES/log"
case $1-$2 in
  notarytool-history) [ -e "$FAKES/notary" ] ;;
  notarytool-submit) echo "  status: $(cat "$FAKES/notary")" ;;
  stapler-staple) ;;
  *) exit 9 ;;
esac`,
};
const onLinux = {
  id: "echo 501",
  sysctl: "echo 1",
  sw_vers: `cat "$FAKES/system"`,
  xattr: ":",
  ditto: `: >"\${@: -1}"`,
  plutil: `sed -n '/CFBundleShortVersionString/{n;s/.*<string>\\(.*\\)<.*/\\1/p;}' "\${@: -1}"`,
};

function setUp({ identities = [development], notary, system = "26.5" } = {}) {
  const folder = temporaryFolder();
  const fakes = join(folder, "fakes");
  mkdirSync(fakes);
  for (const [name, body] of Object.entries({ ...everywhere, ...(mac ? {} : onLinux) })) {
    writeFileSync(join(fakes, name), `#!/bin/bash\n${body}\n`, { mode: 0o755 });
  }
  writeFileSync(join(fakes, "identities"), identities.map((name) => `${fingerprints[name]} "${name}"\n`).join(""));
  writeFileSync(join(fakes, "system"), `${system}\n`);
  if (notary) writeFileSync(join(fakes, "notary"), `${notary}\n`);
  const applications = join(folder, "Applications");
  return {
    folder, fakes, applications,
    app: join(applications, "Sneck.app"),
    kept: join(applications, ".sneck"),
    state: stateFolder(folder),
  };
}

function pack(place, version, { behavior = version, inside = version } = {}) {
  const stage = join(place.folder, `stage ${version}`);
  const contents = join(stage, "Sneck.app", "Contents");
  for (const name of ["MacOS", "Helpers"]) mkdirSync(join(contents, name), { recursive: true });
  mkdirSync(join(stage, "signing"));
  copyFileSync(fakeProgram(), join(contents, "MacOS", "sneck"));
  writeFileSync(join(contents, "MacOS", "behavior.txt"), behavior);
  copyFileSync(fakeProgram(), join(contents, "Helpers", "node"));
  writeFileSync(join(contents, "Info.plist"), `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
<key>CFBundleShortVersionString</key>
<string>${inside}</string>
</dict>
</plist>
`);
  for (const name of ["sneck", "node"]) writeFileSync(join(stage, "signing", `${name}.entitlements`), "");
  const name = `sneck-${version}-macos-arm64.tar.gz`;
  const file = join(place.folder, name);
  assert.equal(spawnSync("tar", ["-czf", file, "-C", stage, "Sneck.app", "signing"]).status, 0);
  rmSync(stage, { recursive: true });
  return { name, file };
}

// Sourcing the script defines its functions. Then the test points them at the
// stand-ins and either calls main or a function of its own choice.
function install(place, address, options = [], { body = 'main "$@"', path = "" } = {}) {
  const code = `
    source "$SCRIPT"
    tools=$FAKES:$tools
    applications=$APPLICATIONS
    release_list=$ADDRESS/releases
    release_files=$ADDRESS/download
    protocols='=http'
    seconds_to_close=2
    seconds_to_appear=2
    seconds_to_settle=0.4
    ${mac ? "" : "eval \"$(declare -f is_code | sed 's/cafebabe/cafebabe | 7f454c46/')\""}
    ${body}`;
  return start("/bin/bash", ["-c", code, "test", ...options], {
    env: {
      HOME: place.folder,
      PATH: `${path ? `${path}:` : ""}/usr/bin:/bin`,
      TMPDIR: place.folder,
      no_proxy: "127.0.0.1",
      SCRIPT: script,
      FAKES: place.fakes,
      APPLICATIONS: place.applications,
      ADDRESS: address,
      SNECK_TEST_STATE: place.state,
      SNECK_TEST_NODE: process.execPath,
    },
  });
}

const run = (...args) => install(...args).ended;
const log = (place) => existsSync(join(place.fakes, "log")) ? readFileSync(join(place.fakes, "log"), "utf8") : "";
const version = (bundle) => existsSync(bundle)
  ? readFileSync(join(bundle, "Contents/MacOS/behavior.txt"), "utf8") : undefined;
const contents = (folder) => existsSync(folder) ? readdirSync(folder).sort() : [];

async function installed(options, versions = ["0.1.0"]) {
  const place = setUp(options);
  const releases = { [versions[0]]: pack(place, versions[0]) };
  const server = await startServer(releases);
  for (const one of versions) {
    releases[one] ??= pack(place, one);
    const result = await run(place, server.address, ["--version", one]);
    assert.equal(result.status, 0, result.output);
  }
  return { place, releases, server };
}

async function stopped(result, words, place, before) {
  const { status, output } = await result;
  assert.equal(status, 1, output);
  assert.match(output, words);
  assert.equal(version(place.app), before, output);
  assert.ok(!existsSync(join(place.kept, "lock")), "the lock was left behind");
  assert.ok(!existsSync(join(place.kept, "work")), "the download was left behind");
  assert.ok(!existsSync(join(place.kept, "aside")), "a half finished replacement was left behind");
}

test("versions are compared as numbers", { skip }, async () => {
  const place = setUp();
  const { output, status } = await run(place, "", [], {
    body: `
      check() { if is_newer "$1" "$2"; then echo yes; else echo no; fi; }
      check 0.10.0 0.9.0; check 0.9.0 0.10.0; check 1.0.0 0.99.99; check 0.1.0 0.1.0
      check 0.0.10 0.0.9; check 2.0.0 10.0.0
      for text in 1.2.3 0.10.0 01.2.3 1.2 1.2.3.4 1.2.3-beta v1.2.3 "1.2.3 " 9999999.0.0 ""; do
        if is_version "$text"; then echo "good"; else echo "bad"; fi
      done`,
  });
  assert.equal(status, 0, output);
  assert.deepEqual(output.trim().split("\n"), [
    "yes", "no", "yes", "no", "yes", "no",
    "good", "good", "bad", "bad", "bad", "bad", "bad", "bad", "bad", "bad",
  ]);
});

test("first install, second run, update, going back and forth", { skip }, async () => {
  const place = setUp();
  const releases = { "0.9.0": pack(place, "0.9.0"), "0.1.0": pack(place, "0.1.0") };
  const { address, requests } = await startServer(releases);

  let result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /Sneck 0\.9\.0 is installed and running/);
  assert.equal(version(place.app), "0.9.0");
  assert.equal(readFileSync(join(place.state, "started"), "utf8"), "0.9.0");
  assert.deepEqual(contents(place.kept), []);

  requests.length = 0;
  result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /0\.9\.0 is already installed\. Nothing to do/);
  assert.deepEqual(requests, ["/releases"]);

  releases["0.10.0"] = pack(place, "0.10.0");
  result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /Closing Sneck[^]*0\.10\.0 is installed and running[^]*0\.9\.0 was kept/);
  assert.equal(version(place.app), "0.10.0");
  assert.equal(version(join(place.kept, "previous")), "0.9.0");
  assert.equal(readFileSync(join(place.state, "started"), "utf8"), "0.10.0");

  for (const [now, before] of [["0.9.0", "0.10.0"], ["0.10.0", "0.9.0"]]) {
    result = await run(place, address, ["--back"]);
    assert.equal(result.status, 0, result.output);
    assert.equal(version(place.app), now);
    assert.equal(version(join(place.kept, "previous")), before);
    assert.equal(readFileSync(join(place.state, "started"), "utf8"), now);
  }
  assert.deepEqual(contents(place.kept), ["previous"]);
});

test("an installed version that is newer than every release stays", { skip }, async () => {
  const { place, releases, server } = await installed({}, ["0.3.0"]);
  delete releases["0.3.0"];
  releases["0.2.0"] = pack(place, "0.2.0");
  const result = await run(place, server.address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /newest release is 0\.2\.0\. Nothing to do/);
  assert.equal(version(place.app), "0.3.0");
});

test("a bad download changes nothing, and the next run works", { skip }, async () => {
  const { place, releases, server } = await installed();
  const good = pack(place, "0.2.0");
  const other = pack(place, "0.3.0", { inside: "0.1.0" });
  for (const [bad, words] of [
    [{ ...good, wrongSum: true }, /does not match its checksum/],
    [{ ...good, noSum: true }, /has no checksum for/],
    [{ ...good, cut: true }, /stopped before it was complete/],
    [{ ...good, name: "sneck-0.2.0-macos-x64.tar.gz" }, /has no checksum for/],
    [{ ...good, file: other.file }, /is not Sneck 0\.2\.0/],
    [{ ...good, file: join(place.fakes, "open") }, /could not be unpacked/],
  ]) {
    releases["0.2.0"] = bad;
    await stopped(run(place, server.address), words, place, "0.1.0");
    assert.equal(readFileSync(join(place.state, "started"), "utf8"), "0.1.0");
    assert.ok(!existsSync(join(place.state, "quit")), "Sneck was closed");
  }
  releases["0.2.0"] = good;
  const result = await run(place, server.address);
  assert.equal(result.status, 0, result.output);
  assert.equal(version(place.app), "0.2.0");
});

test("no network and no release change nothing", { skip }, async () => {
  const { place, releases, server } = await installed();
  await stopped(run(place, "http://127.0.0.1:1"), /could not be downloaded/, place, "0.1.0");
  delete releases["0.1.0"];
  await stopped(run(place, server.address), /There is no release yet/, place, "0.1.0");
  await stopped(run(place, server.address, ["--version", "0.7.0"]), /0\.7\.0 could not be downloaded/, place, "0.1.0");
});

test("a copy that cannot start is never put in place", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0", { behavior: "9.9.9" });
  await stopped(run(place, server.address), /0\.2\.0 does not start on this Mac/, place, "0.1.0");
  const { status, output } = await run(place, server.address, [], {
    body: `try_copy() { :; }; main "$@"`,
  });
  assert.equal(status, 0, output);
});

test("a copy that does not stay open is replaced by the one before", { skip }, async () => {
  const { place, releases, server } = await installed({}, ["0.1.0", "0.2.0"]);
  releases["0.3.0"] = pack(place, "0.3.0", { behavior: "0.3.0 crashes" });
  await stopped(run(place, server.address), /did not stay open, so version 0\.2\.0 was put back/, place, "0.2.0");
  assert.equal(version(join(place.kept, "previous")), "0.1.0");
  assert.equal(readFileSync(join(place.state, "started"), "utf8"), "0.2.0");

  const first = setUp();
  const broken = await startServer({ "0.3.0": pack(first, "0.3.0", { behavior: "0.3.0 crashes" }) });
  await stopped(run(first, broken.address), /so it was removed again/, first, undefined);
});

test("a running copy that does not close is left alone", { skip }, async () => {
  const place = setUp();
  const releases = { "0.1.0": pack(place, "0.1.0", { behavior: "0.1.0 stays" }) };
  const { address } = await startServer(releases);
  assert.equal((await run(place, address)).status, 0);
  releases["0.2.0"] = pack(place, "0.2.0");
  await stopped(run(place, address), /still running, so it was not replaced/, place, "0.1.0 stays");
});

test("going back needs a previous version that is whole", { skip }, async () => {
  const { place, server } = await installed();
  await stopped(run(place, server.address, ["--back"]), /no previous version/, place, "0.1.0");
  const updated = await installed({}, ["0.1.0", "0.2.0"]);
  writeFileSync(join(updated.place.kept, "previous", "Contents", "damaged"), "");
  await stopped(run(updated.place, updated.server.address, ["--back"]), /previous version is damaged/, updated.place, "0.2.0");
});

test("a replacement that stops at any point is repaired", { skip }, async () => {
  // Each line is a state of app, previous and aside between two renames, then
  // what app and previous must be afterward.
  const states = [
    ["new", "old", "older", "new", "old"], // all three moves done, not yet confirmed
    ["old", "", "older", "old", "older"], // update, after the first move
    ["", "old", "older", "old", "older"], // update, after the second move
    ["", "old", "", "old", ""], // first update, after its first move
    ["", "older", "old", "older", "old"], // going back, after the first move
    ["older", "", "old", "older", "old"], // going back, after the second move
    ["old", "older", "", "old", "older"], // nothing to repair
    ["", "", "", "", ""],
  ];
  for (const [app, previous, aside, appAfter, previousAfter] of states) {
    const place = setUp();
    const paths = { app: place.app, previous: join(place.kept, "previous"), aside: join(place.kept, "aside") };
    mkdirSync(place.kept, { recursive: true });
    for (const [name, content] of Object.entries({ app, previous, aside })) {
      if (!content) continue;
      mkdirSync(join(paths[name], "Contents/MacOS"), { recursive: true });
      writeFileSync(join(paths[name], "Contents/MacOS/behavior.txt"), content);
    }
    const { status, output } = await run(place, "", [], { body: `update() { :; }; main` });
    assert.equal(status, 0, output);
    const label = JSON.stringify([app, previous, aside]);
    assert.equal(version(paths.app), appAfter || undefined, label);
    assert.equal(version(paths.previous), previousAfter || undefined, label);
    assert.ok(!existsSync(paths.aside), label);
  }
});

test("a script that was killed during the download does not block the next", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0");
  const killed = install(place, server.address, [], { body: `check_origin() { : >"$FAKES/here"; sleep 5; }; main` });
  while (!existsSync(join(place.fakes, "here"))) await new Promise((done) => setTimeout(done, 50));

  const second = await run(place, server.address);
  assert.equal(second.status, 1, second.output);
  assert.match(second.output, /Another installation is still running/);

  killed.child.kill("SIGKILL");
  await killed.ended;
  assert.ok(existsSync(join(place.kept, "lock")));
  const result = await run(place, server.address);
  assert.equal(result.status, 0, result.output);
  assert.equal(version(place.app), "0.2.0");
  assert.deepEqual(contents(place.kept), ["previous"]);
});

test("macOS refusing the replacement leaves the installed copy running", { skip }, async () => {
  const { place, releases, server } = await installed({}, ["0.1.0", "0.2.0"]);
  releases["0.3.0"] = pack(place, "0.3.0");
  for (const failing of [1, 2, 3]) {
    for (const options of [[], ["--back"]]) {
      rmSync(join(place.state, "started"));
      const body = `
        moves=0
        eval "real_$(declare -f rename)"
        rename() { moves=$((moves + 1)); [ "$moves" != ${failing} ] && real_rename "$@"; }
        main "$@"`;
      await stopped(run(place, server.address, options, { body }), /App Management/, place, "0.2.0");
      assert.equal(version(join(place.kept, "previous")), "0.1.0", `${options} move ${failing}`);
      assert.equal(readFileSync(join(place.state, "started"), "utf8"), "0.2.0");
    }
  }
});

test("nested code is signed before the app, each with its own rights", { skip }, async () => {
  const { place } = await installed();
  const calls = log(place).split("\n").filter((line) => line.startsWith("codesign --force"));
  assert.equal(calls.length, 2, calls.join("\n"));
  const common = `codesign --force --sign ${"A".repeat(40)} --timestamp --options runtime --identifier`;
  assert.ok(calls[0].startsWith(`${common} sneck.launcher.node --entitlements `), calls[0]);
  assert.match(calls[0], /signing\/node\.entitlements .*Contents\/Helpers\/node$/);
  assert.ok(calls[1].startsWith(`${common} sneck.launcher --entitlements `), calls[1]);
  assert.match(calls[1], /signing\/sneck\.entitlements .*Sneck\.app$/);
  assert.ok(!calls.some((line) => line.includes("--deep")));
});

test("the deepest code comes first, and only code is signed", { skip }, async () => {
  const place = setUp();
  const inside = join(place.folder, "Any.app", "Contents");
  const code = Buffer.from("cffaedfe0c000001", "hex");
  const files = {
    "MacOS/sneck": code, "Helpers/node": code, "Frameworks/a/b/deep one.dylib": code,
    "Frameworks/fat": Buffer.from("cafebabe00000002", "hex"), "Resources/readme.txt": "text", "Resources/empty": "",
  };
  for (const [name, content] of Object.entries(files)) {
    mkdirSync(join(inside, name, ".."), { recursive: true });
    writeFileSync(join(inside, name), content);
  }
  const { output, status } = await run(place, "", [], { body: `nested_code "$HOME/Any.app"` });
  assert.equal(status, 0, output);
  const names = output.trim().split("\n").map((line) => line.slice(inside.length + 1));
  assert.equal(names[0], "Frameworks/a/b/deep one.dylib");
  assert.deepEqual(names.slice(1).sort(), ["Frameworks/fat", "Helpers/node"]);
});

test("without a certificate it stops with steps", { skip }, async () => {
  const place = setUp({ identities: [] });
  const { address, requests } = await startServer({ "0.1.0": pack(place, "0.1.0") });
  await stopped(run(place, address), /no certificate to sign Sneck with[^]*Manage Certificates/, place, undefined);
  assert.deepEqual(requests, ["/releases"]);
});

test("a Developer ID is preferred and notarized", { skip }, async () => {
  const place = setUp({ identities: [development, developerId], notary: "Accepted" });
  const releases = { "0.1.0": pack(place, "0.1.0") };
  const { address } = await startServer(releases);
  let result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(log(place), /--sign B{40} [^]*notarytool submit .*--keychain-profile sneck-notary --wait\nxcrun stapler staple /);

  releases["0.2.0"] = pack(place, "0.2.0");
  writeFileSync(join(place.fakes, "notary"), "Invalid\n");
  await stopped(run(place, address), /Apple did not notarize this copy/, place, "0.1.0");
  rmSync(join(place.fakes, "notary"));
  await stopped(run(place, address), /notarytool store-credentials sneck-notary/, place, "0.1.0");

  // Asking for the free one is a choice the owner can make.
  result = await run(place, address, ["--identity", "Apple Development"]);
  assert.equal(result.status, 0, result.output);
  assert.equal(readFileSync(join(place.app, "Contents/signed-by"), "utf8").trim(), development);
});

test("updates keep the certificate of the installed copy", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0");
  const list = (...names) => writeFileSync(join(place.fakes, "identities"),
    names.map((name) => `${fingerprints[name]} "${name}"\n`).join(""));

  list(developerId, development);
  let result = await run(place, server.address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /also has a Developer ID/);
  assert.equal(readFileSync(join(place.app, "Contents/signed-by"), "utf8").trim(), development);

  // Another person's certificate would make macOS ask for everything again.
  const second = "Apple Development: Second Person (CCCCCCCCCC)";
  releases["0.3.0"] = pack(place, "0.3.0");
  list(second);
  await stopped(run(place, server.address), /not the one that signed the installed copy/, place, "0.2.0");
  result = await run(place, server.address, ["--identity", second]);
  assert.equal(result.status, 0, result.output);
  assert.equal(version(place.app), "0.3.0");
});

test("two certificates that fit are not guessed between", { skip }, async () => {
  const second = "Apple Development: Second Person (CCCCCCCCCC)";
  const place = setUp({ identities: [development, second] });
  const { address } = await startServer({ "0.1.0": pack(place, "0.1.0") });
  await stopped(run(place, address), /more than one certificate that fits/, place, undefined);
  for (const wanted of [second, "C".repeat(40)]) {
    const result = await run(place, address, ["--identity", wanted]);
    assert.equal(result.status, 0, result.output);
    assert.equal(readFileSync(join(place.app, "Contents/signed-by"), "utf8").trim(), second);
  }
  await stopped(run(place, address, ["--identity", "Nobody"]), /No valid signing certificate/, place, "0.1.0");
});

test("a signature that fails changes nothing", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0");
  for (const failure of ["signing-fails", "check-fails"]) {
    writeFileSync(join(place.fakes, failure), "");
    await stopped(run(place, server.address), /could not be signed/, place, "0.1.0");
    rmSync(join(place.fakes, failure));
  }
});

test("GitHub's tool, if signed in, must confirm the origin", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0");
  const path = join(place.folder, "tools");
  mkdirSync(path);
  const gh = join(path, "gh");
  const write = (auth, verify) => {
    writeFileSync(gh, `#!/bin/bash
printf '%s\\n' "gh $*" >>"$FAKES/log"
case $1 in auth) exit ${auth} ;; attestation) echo "gh says no"; exit ${verify} ;; esac\n`);
    chmodSync(gh, 0o755);
  };
  write(0, 1);
  await stopped(run(place, server.address, [], { path }), /does not confirm[^]*gh says no/, place, "0.1.0");
  assert.match(log(place), /attestation verify .*sneck-0\.2\.0-macos-arm64\.tar\.gz --repo \S+ --signer-workflow \S+release\.yml/);
  write(0, 0);
  let result = await run(place, server.address, [], { path });
  assert.match(result.output, /GitHub confirms that the release workflow built it/);
  assert.equal(result.status, 0, result.output);
  releases["0.3.0"] = pack(place, "0.3.0");
  write(1, 1);
  result = await run(place, server.address, [], { path });
  assert.match(result.output, /To also check who built it/);
  assert.equal(result.status, 0, result.output);
});

test("other systems are refused", { skip: skip || (mac && "needs stand-ins for system tools") }, async () => {
  const old = setUp({ system: "15.7" });
  await stopped(run(old, ""), /needs macOS 26 or later\. This Mac has 15\.7/, old, undefined);
  const place = setUp();
  writeFileSync(join(place.fakes, "sysctl"), "#!/bin/bash\nexit 1\n");
  await stopped(run(place, ""), /Apple silicon/, place, undefined);
  writeFileSync(join(place.fakes, "id"), "#!/bin/bash\necho 0\n");
  await stopped(run(place, ""), /without sudo/, place, undefined);
});

test("options are checked, and a script that arrived in part does nothing", { skip }, async () => {
  const place = setUp();
  await stopped(run(place, "", ["--what"]), /Unknown option: --what/, place, undefined);
  await stopped(run(place, "", ["--version"]), /needs a value/, place, undefined);
  await stopped(run(place, "", ["--version", "../../x"]), /A version looks like/, place, undefined);

  // The start of the work is swapped for a mark, so that running it is visible.
  const mark = join(place.folder, "started working");
  const text = readFileSync(script, "utf8").replace('\n  main "$@"\n', `\n  : >"${mark}"\n`);
  const cut = join(place.folder, "cut.sh");
  const runs = (length) => {
    writeFileSync(cut, text.slice(0, length));
    spawnSync("/bin/bash", [cut], { env: { HOME: place.folder, PATH: "/usr/bin:/bin" } });
    return existsSync(mark);
  };
  for (const missing of [2, 5, 12, 100, 3000, 12000]) assert.ok(!runs(text.length - missing), `${missing}`);
  assert.ok(runs(text.length));
});

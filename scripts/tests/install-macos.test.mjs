// Runs the real install script for macOS against a local server. Apple's tools
// are replaced by stand-ins that write down how they were called. On a Mac only
// the ones that need a certificate or a screen are, so there the test also
// proves that the script works with that system's bash, tar, ps and plutil.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

import {
  buildRecord, fakeProgram, releaseWorkflow, snappy, startServer, start, stateFolder, temporaryFolder, until,
} from "./install-lib.mjs";

const script = fileURLToPath(new URL("../install/install-macos.sh", import.meta.url));
const mac = process.platform === "darwin";
const skip = process.platform === "win32" ? "bash script for macOS" : false;
// Names another bash to run the script with, for example 3.2 on Linux.
const bash = process.env.SNECK_TEST_BASH ?? "/bin/bash";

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
    [ "$9" != --entitlements ] || sed -n 's,.*<key>\\(.*\\)</key>,right \\1,p' "\${10}" >>"$FAKES/log"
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
  copyFileSync(fakeProgram(), join(fakes, "gh"));
  const applications = join(folder, "Applications");
  return {
    folder, fakes, applications,
    app: join(applications, "Sneck.app"),
    kept: join(applications, ".sneck"),
    previous: join(applications, ".sneck", "previous"),
    state: stateFolder(folder),
  };
}

function bundle(app, version, { behavior = version, inside = version, node } = {}) {
  const contents = join(app, "Contents");
  for (const name of ["MacOS", "Helpers"]) mkdirSync(join(contents, name), { recursive: true });
  copyFileSync(fakeProgram(), join(contents, "MacOS", "sneck"));
  writeFileSync(join(contents, "MacOS", "behavior.txt"), behavior);
  if (node) writeFileSync(join(contents, "Helpers", "node"), `#!/bin/bash\n${node}\n`, { mode: 0o755 });
  else copyFileSync(fakeProgram(), join(contents, "Helpers", "node"));
  writeFileSync(join(contents, "Info.plist"), `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
<key>CFBundleShortVersionString</key>
<string>${inside}</string>
</dict>
</plist>
`);
}

function pack(place, version, options) {
  const stage = join(place.folder, `stage ${version}`);
  bundle(join(stage, "Sneck.app"), version, options);
  const name = `sneck-${version}-macos-arm64.tar.gz`;
  const file = join(place.folder, name);
  assert.equal(spawnSync("tar", ["-czf", file, "-C", stage, "Sneck.app"]).status, 0);
  rmSync(stage, { recursive: true });
  return { name, file };
}

// Puts signed copies where a run would have left them, without running it.
function lay(place, copies) {
  mkdirSync(place.kept, { recursive: true });
  for (const [name, behavior] of Object.entries(copies)) {
    const folder = name === "app" ? place.app : join(place.kept, name);
    if (name === "unconfirmed") {
      writeFileSync(folder, `${behavior}\n`);
    } else if (behavior) {
      bundle(folder, behavior.split(" ")[0], { behavior });
      writeFileSync(join(folder, "Contents/signed-by"), `${development}\n`);
    }
  }
}

// Sourcing the script defines its functions. Then the test points them at the
// stand-ins and either calls main or a function of its own choice.
function install(place, address, options = [], { body = 'main "$@"', detached = false } = {}) {
  const code = `
    source "$SCRIPT"
    tools=$FAKES:$tools
    github_folders=$FAKES
    applications=$APPLICATIONS
    release_list=$ADDRESS/releases
    release_files=$ADDRESS/download
    build_records=$ADDRESS/attestations
    protocols='=http'
    seconds_to_close=2
    seconds_to_appear=2
    seconds_to_settle=0.4
    ${mac ? "" : "eval \"$(declare -f is_code | sed 's/cafebabe/cafebabe | 7f454c46/')\""}
    ${body}`;
  return start(bash, ["-c", code, "test", ...options], {
    detached,
    env: {
      HOME: place.folder,
      PATH: `${place.fakes}:/usr/bin:/bin`,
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
const note = (place, name) => existsSync(join(place.state, name)) ? readFileSync(join(place.state, name), "utf8") : "";
const running = (place) => note(place, "started");
const nowhere = "http://127.0.0.1:1";

function wholeState(place, app, previous, label) {
  assert.equal(version(place.app), app, `${label}: app`);
  assert.equal(version(place.previous), previous, `${label}: previous`);
  assert.deepEqual(contents(place.kept), previous ? ["previous"] : [], `${label}: something was left behind`);
}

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
  const left = contents(place.kept).filter((name) => name !== "previous");
  assert.deepEqual(left, [], "something was left behind");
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
  assert.equal(running(place), "0.9.0");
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
  assert.equal(version(place.previous), "0.9.0");
  assert.equal(running(place), "0.10.0");

  for (const [now, before] of [["0.9.0", "0.10.0"], ["0.10.0", "0.9.0"]]) {
    result = await run(place, address, ["--back"]);
    assert.equal(result.status, 0, result.output);
    assert.equal(version(place.app), now);
    assert.equal(version(place.previous), before);
    assert.equal(running(place), now);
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
    assert.equal(running(place), "0.1.0");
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
  for (const wrong of [
    { behavior: "9.9.9" },
    { node: "exit 1" },
    // This Node starts, but may not compile, as if its memory rights were missing.
    { node: 'exec "$SNECK_TEST_NODE" --jitless "$@"' },
  ]) {
    releases["0.2.0"] = pack(place, "0.2.0", wrong);
    await stopped(run(place, server.address), /0\.2\.0, or the Node in it, does not start on this Mac/, place, "0.1.0");
    assert.ok(!existsSync(join(place.state, "quit")), "Sneck was closed");
  }
});

test("a copy that does not answer is ended, by a time limit or by Ctrl+C", { skip }, async () => {
  const place = setUp();
  lay(place, { app: "0.1.0" });
  const { address } = await startServer({ "0.2.0": pack(place, "0.2.0", { behavior: "0.2.0 slow" }) });
  // It would answer after a minute, and then be installed.
  const slow = () => spawnSync("pgrep", ["-f", `${place.folder}.*/sneck --version`]).status === 0;
  await stopped(run(place, address, [], { body: `
    eval "real_$(declare -f within)"
    within() {
      case $* in *--version) set -- 1 "\${@:2}" ;; esac
      real_within "$@"
    }
    main` }), /0\.2\.0, or the Node in it, does not start on this Mac/, place, "0.1.0");
  await until(() => !slow());

  const waiting = install(place, address, [], { detached: true });
  await until(slow);
  const begin = Date.now();
  process.kill(-waiting.child.pid, "SIGINT");
  const { status, output } = await waiting.ended;
  assert.equal(status, 130, output);
  assert.ok(Date.now() - begin < 20_000, "Ctrl+C had to wait for that copy");
  await until(() => !slow());
  assert.equal(version(place.app), "0.1.0");
  assert.deepEqual(contents(place.kept), []);
});

test("a copy that does not stay open is replaced by the one before", { skip }, async () => {
  const { place, releases, server } = await installed({}, ["0.1.0", "0.2.0"]);
  releases["0.3.0"] = pack(place, "0.3.0", { behavior: "0.3.0 crashes" });
  await stopped(run(place, server.address), 
    /did not stay open, so version 0\.2\.0 was put back[^]*If 0\.3\.0 changed how your data is stored/, place, "0.2.0");
  assert.equal(version(place.previous), "0.1.0");
  assert.equal(running(place), "0.2.0");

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
  writeFileSync(join(updated.place.previous, "Contents", "damaged"), "");
  await stopped(run(updated.place, updated.server.address, ["--back"]), /previous version is damaged/, updated.place, "0.2.0");
});

test("half a replacement is repaired, whatever the last step was", { skip }, async () => {
  // Each line is a state of app, previous, aside and the mark between two steps,
  // then what app and previous must be afterward.
  const states = [
    ["0.2.0", "", "0.1.0", "", "0.2.0", "0.1.0"], // after previous to aside
    ["", "0.2.0", "0.1.0", "", "0.2.0", "0.1.0"], // after app to previous
    ["", "0.2.0", "0.1.0", "update", "0.2.0", "0.1.0"], // after the mark
    ["", "0.2.0", "0.1.0", "back", "0.2.0", "0.1.0"],
    ["", "0.2.0", "", "update", "0.2.0", ""], // the same without an older copy
    ["", "", "", "update", "", ""], // a first installation
    ["0.3.0", "0.2.0", "0.1.0", "", "0.3.0", "0.2.0"], // seen to stay open, not cleaned up
    ["0.2.0", "0.1.0", "", "", "0.2.0", "0.1.0"], // nothing to repair
    ["", "", "", "", "", ""],
  ];
  for (const [app, previous, aside, unconfirmed, appAfter, previousAfter] of states) {
    const place = setUp();
    lay(place, { app, previous, aside, ...(unconfirmed && { unconfirmed }) });
    const { status, output } = await run(place, nowhere, [], { body: `update() { :; }; main` });
    assert.equal(status, 0, output);
    const label = JSON.stringify([app, previous, aside, unconfirmed]);
    wholeState(place, appAfter || undefined, previousAfter || undefined, label);
    assert.equal(running(place), "", label);
  }
});

test("a run that is killed after any rename loses nothing", { skip }, async () => {
  for (const [options, copies, after] of [
    [[], { app: "0.2.0", previous: "0.1.0" }, { app: "0.3.0", previous: "0.2.0" }],
    [["--back"], { app: "0.2.0", previous: "0.1.0" }, { app: "0.1.0", previous: "0.2.0" }],
  ]) {
    for (const last of [1, 2, 3]) {
      const place = setUp();
      lay(place, copies);
      const { address } = await startServer({ "0.3.0": pack(place, "0.3.0") });
      const killed = await run(place, address, options, { body: `
        moves=0
        eval "real_$(declare -f rename)"
        rename() { real_rename "$@"; moves=$((moves + 1)); [ "$moves" != ${last} ] || kill -KILL $$; }
        main "$@"` });
      assert.equal(killed.signal, "SIGKILL", killed.output);
      // Without a network, so that this run can only repair.
      const { output } = await run(place, nowhere);
      const expected = last === 3 ? after : copies;
      wholeState(place, expected.app, expected.previous, `${options} ${last} ${output}`);
      if (last === 3) assert.equal(running(place), expected.app);
    }
  }
});

test("Ctrl+C after a rename does not stop it halfway", { skip }, async () => {
  // Six renames: three to put the new copy in place, three to undo them.
  const place = setUp();
  lay(place, { app: "0.2.0", previous: "0.1.0" });
  const { address } = await startServer({ "0.3.0": pack(place, "0.3.0", { behavior: "0.3.0 crashes" }) });
  await stopped(run(place, address, [], { body: `
    eval "real_$(declare -f rename)"
    rename() { real_rename "$@"; printf 'x' >>"$FAKES/moves"; kill -INT $$; }
    main` }), /version 0\.2\.0 was put back/, place, "0.2.0");
  assert.equal(version(place.previous), "0.1.0");
  assert.equal(readFileSync(join(place.fakes, "moves"), "utf8"), "xxxxxx");
});

test("a run that ends while it waits leaves nothing unproven", { skip }, async () => {
  for (const signal of ["SIGINT", "SIGKILL"]) {
    for (const [behavior, options] of [["0.3.0", []], ["0.3.0 crashes", []], ["0.1.0 crashes", ["--back"]]]) {
      const label = `${signal} ${behavior}`;
      const [started, habit] = behavior.split(" ");
      const place = setUp();
      lay(place, { app: "0.2.0", previous: options.length ? behavior : "0.1.0" });
      const { address } = await startServer(options.length ? {} : { "0.3.0": pack(place, "0.3.0", { behavior }) });
      const waiting = install(place, address, options,
        { detached: true, body: `seconds_to_appear=30; seconds_to_settle=30; main "$@"` });
      await until(() => running(place) === started);
      // A terminal sends Ctrl+C to every program of the command.
      if (signal === "SIGINT") process.kill(-waiting.child.pid, signal);
      else waiting.child.kill(signal);
      const ended = await waiting.ended;
      assert.match(ended.output, new RegExp(`Starting Sneck ${started}`), label);
      if (signal === "SIGINT") {
        assert.match(ended.output, /\.\n\nThis stopped before it had seen Sneck stay open\. Run it again to finish\.\n$/, label);
      }
      assert.equal(version(place.app), behavior, label);
      writeFileSync(join(place.state, "quit"), "");
      rmSync(join(place.state, "started"));

      // The next run finds out first, whatever it is asked to do.
      const next = await run(place, nowhere, options);
      assert.match(next.output, /stopped before it had seen Sneck stay open/, label);
      if (habit) {
        assert.equal(next.status, 1, next.output);
        assert.match(next.output, new RegExp(`${started} did not stay open, so version 0\\.2\\.0 was put back`), label);
        wholeState(place, "0.2.0", options.length ? behavior : "0.1.0", label);
        assert.equal(running(place), "0.2.0", label);
      } else {
        wholeState(place, "0.3.0", "0.2.0", label);
        assert.equal(running(place), "0.3.0", label);
      }
    }
  }
});

test("Ctrl+C counts even if the program it also reaches ends normally", { skip }, async () => {
  const place = setUp();
  lay(place, { app: "0.2.0" });
  const { address } = await startServer({ "0.3.0": pack(place, "0.3.0") });
  // The key press comes while the script waits for this command, which succeeds.
  writeFileSync(join(place.fakes, "open"), `#!/bin/bash\n${everywhere.open}\nkill -INT "$PPID"\n`);
  const { status, output } = await run(place, address);
  assert.equal(status, 130, output);
  assert.match(output, /Run it again to finish/);
  assert.equal(version(place.app), "0.3.0");
});

test("an installed copy is checked before it counts as installed", { skip }, async () => {
  const place = setUp();
  const { address } = await startServer({ "0.2.0": pack(place, "0.2.0") });
  const program = join(place.app, "Contents/MacOS/sneck");
  lay(place, { app: "0.2.0", previous: "0.1.0" });

  // It was not running, so it is started.
  let result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /already installed\. Nothing to do/);
  assert.equal(running(place), "0.2.0");

  // A damaged copy is replaced, and never becomes the previous version.
  for (const damage of [
    () => rmSync(program),
    () => writeFileSync(join(place.app, "Contents/damaged"), ""),
    () => rmSync(join(place.app, "Contents/Info.plist")),
  ]) {
    damage();
    result = await run(place, address);
    assert.equal(result.status, 0, result.output);
    assert.match(result.output, /0\.2\.0 is installed and running/);
    wholeState(place, "0.2.0", "0.1.0", result.output);
  }

  writeFileSync(join(place.app, "Contents/MacOS/behavior.txt"), "0.2.0 crashes");
  writeFileSync(join(place.state, "quit"), "");
  await until(() => spawnSync("pgrep", ["-f", program]).status !== 0);
  await stopped(run(place, address), /it does not stay open[^]*--back/, place, "0.2.0 crashes");
});

test("a second run waits its turn, in any language and time zone", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0");
  const killed = install(place, server.address, [], { body: `find_build_record() { : >"$FAKES/here"; sleep 60; }; main` });
  await until(() => existsSync(join(place.fakes, "here")));

  for (const zone of ["", "export TZ=America/New_York LC_ALL=C.UTF-8;", "export TZ=Asia/Kolkata LANG=pt_PT.UTF-8;"]) {
    const second = await run(place, server.address, [], { body: `${zone} main` });
    assert.equal(second.status, 1, second.output);
    assert.match(second.output, /Another installation is still running/);
  }

  killed.child.kill("SIGKILL");
  await killed.ended;
  assert.equal(contents(place.kept).length, 1);
  const result = await run(place, server.address);
  assert.equal(result.status, 0, result.output);
  wholeState(place, "0.2.0", "0.1.0", result.output);
});

test("runs that start together are never both inside", { skip }, async () => {
  const place = setUp();
  const turns = join(place.folder, "turns");
  const leftover = "work-999999-Wed-Dec-23-09-30-00-2026";
  let entered = 0;
  for (let round = 0; round < 12; round += 1) {
    // What a killed run leaves behind, which each of them wants to remove.
    mkdirSync(join(place.kept, leftover, "new"), { recursive: true });
    writeFileSync(turns, "");
    const body = `update() { echo in >>"$HOME/turns"; sleep 0.2; echo out >>"$HOME/turns"; }; main`;
    const results = await Promise.all([1, 2, 3].map(() => run(place, nowhere, [], { body })));
    const lines = readFileSync(turns, "utf8").trim().split("\n").filter(Boolean);
    lines.forEach((line, index) => assert.equal(line, index % 2 ? "out" : "in", `round ${round}: ${lines}`));
    entered += lines.length / 2;
    for (const { status, output } of results) {
      if (status !== 0) assert.match(output, /still running, or has just started/);
    }
    assert.equal(results.filter(({ status }) => status === 0).length, lines.length / 2);
    // It stays only if every run stopped before it came to that.
    if (lines.length) assert.deepEqual(contents(place.kept), []);
    else assert.deepEqual(contents(place.kept), [leftover]);
  }
  assert.ok(entered > 0, "no run ever got its turn");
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
      await stopped(run(place, server.address, options, { body }), /new copy in place\. Sneck 0\.2\.0 is still there[^]*App Management/, place, "0.2.0");
      assert.equal(version(place.previous), "0.1.0", `${options} move ${failing}`);
      assert.equal(running(place), "0.2.0");
    }
  }

  // It may also refuse to put everything back.
  const refused = await run(place, server.address, [], { body: `
    moves=0
    eval "real_$(declare -f rename)"
    rename() { moves=$((moves + 1)); [ "$moves" -lt 3 ] && real_rename "$@"; }
    main` });
  assert.equal(refused.status, 1, refused.output);
  assert.match(refused.output, /cannot be opened until you run this again[^]*App Management/);
  assert.doesNotMatch(refused.output, /still there/);
  const { output } = await run(place, nowhere);
  wholeState(place, "0.2.0", "0.1.0", output);
});

test("whatever macOS refuses to move, it says what is there and what to do", { skip }, async () => {
  const steps = "Open System Settings, then Privacy & Security, then App Management, and allow\n" +
    "the app you run this in, for example Terminal. Then run this again.\n";
  const damaged = "macOS did not let this script replace the damaged copy.";
  const crashed = "Sneck 0.3.0 did not stay open, and macOS did not let this script undo the change.";
  const gone = "Sneck cannot be opened until you run this again, which puts the one from before back.";
  // Refuses every rename from a number on. Then come the message, the copy that is
  // left, whether it is opened again, and what the next run makes of it.
  for (const [state, number, words, left, opened, after] of [
    ["damaged", 1, `${damaged} Sneck 0.2.0 is still there.`, "0.2.0", true, ["0.2.0", "0.1.0"]],
    ["nameless", 1, `${damaged} Sneck is still there.`, "0.2.0", true, ["0.2.0", "0.1.0"]],
    ["damaged", 2, `${damaged} ${gone}`, undefined, false, ["0.1.0", undefined]],
    // The damaged copy is gone, and the one before it cannot be replaced.
    ["damaged", 3, "macOS did not let this script put the new copy in place. Sneck 0.1.0 is still there.",
      "0.1.0", true, ["0.1.0", undefined]],
    // The first three renames put a copy in place that does not stay open.
    ["crashes", 4, `${crashed} Sneck 0.3.0 is still there.`, "0.3.0 crashes", false, ["0.2.0", "0.1.0"]],
    ["crashes", 5, `${crashed} ${gone}`, undefined, false, ["0.2.0", "0.1.0"]],
    ["crashes", 6, `${crashed} Sneck 0.2.0 is still there.`, "0.2.0", true, ["0.2.0", "0.1.0"]],
  ]) {
    const label = `${state}, rename ${number}`;
    const place = setUp();
    lay(place, { app: "0.2.0", previous: "0.1.0" });
    const behavior = state === "crashes" ? "0.3.0 crashes" : "0.3.0";
    const { address } = await startServer({ "0.3.0": pack(place, "0.3.0", { behavior }) });
    if (state === "damaged") writeFileSync(join(place.app, "Contents/damaged"), "");
    if (state === "nameless") rmSync(join(place.app, "Contents/Info.plist"));
    const { status, output } = await run(place, address, [], { body: `
      (app=$APPLICATIONS/Sneck.app; start_sneck)
      moves=0
      eval "real_$(declare -f rename)"
      rename() { moves=$((moves + 1)); [ "$moves" -lt ${number} ] && real_rename "$@"; }
      main` });
    assert.equal(status, 1, `${label}: ${output}`);
    assert.match(output, /Closing Sneck/, label);
    assert.ok(output.includes(`\n\n${words}\n${steps}`), `${label}: ${output}`);
    assert.equal(version(place.app), left, `${label}: ${output}`);
    // Once before the update, perhaps the new copy, and perhaps the one that is left.
    const starts = 1 + (state === "crashes" ? 1 : 0) + (opened ? 1 : 0);
    assert.equal(output.match(/Starting Sneck/g).length, starts, `${label}: ${output}`);
    if (opened) assert.equal(running(place), left, label);

    // Without a network, so that the next run can only repair.
    const next = await run(place, nowhere);
    wholeState(place, ...after, `${label}: ${next.output}`);
  }
});

test("a rename never merges two folders or replaces a link", { skip }, async () => {
  const place = setUp();
  const { status, output } = await run(place, "", [], { body: `
    cd "$HOME"
    mkdir from to
    ln -s nowhere link
    for target in to link new; do
      if rename from "$target"; then echo "moved to $target"; else echo "refused $target"; fi
    done
    ls to` });
  assert.equal(status, 0, output);
  assert.equal(output, "refused to\nrefused link\nmoved to new\n");
});

test("nested code is signed before the app, each with its own rights", { skip }, async () => {
  const { place } = await installed();
  const calls = log(place).split("\n").filter((line) => line.startsWith("codesign --force"));
  assert.equal(calls.length, 2, calls.join("\n"));
  const common = `codesign --force --sign ${"A".repeat(40)} --timestamp --options runtime --identifier`;
  assert.ok(calls[0].startsWith(`${common} sneck.launcher.node --entitlements `), calls[0]);
  assert.match(calls[0], /Contents\/Helpers\/node$/);
  assert.ok(calls[1].startsWith(`${common} sneck.launcher --entitlements `), calls[1]);
  assert.match(calls[1], /Sneck\.app$/);
  assert.ok(!calls.some((line) => line.includes("--deep")));
  const rights = log(place).split("\n").filter((line) => line.startsWith("right "));
  assert.deepEqual(rights, [
    "right com.apple.security.cs.allow-jit",
    "right com.apple.security.cs.disable-library-validation",
    "right com.apple.security.automation.apple-events",
  ]);
});

test("the rights are a property list, and only our Node gets those of Node", { skip }, async () => {
  const place = setUp();
  const folder = join(place.folder, "Any.app", "Contents");
  bundle(join(place.folder, "Any.app"), "0.1.0");
  mkdirSync(join(folder, "Resources"));
  copyFileSync(fakeProgram(), join(folder, "Resources", "node"));
  const { output, status } = await run(place, "", [], {
    body: `
      certificate=${"A".repeat(40)}
      work=$HOME
      sign_app "$HOME/Any.app"
      cat "$HOME/sneck.entitlements"
      ${mac ? "plutil -lint \"$HOME/sneck.entitlements\" \"$HOME/node.entitlements\" >/dev/null" : ""}`,
  });
  assert.equal(status, 0, output);
  assert.equal(output, `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
\t<key>com.apple.security.automation.apple-events</key>
\t<true/>
</dict>
</plist>
`);
  const other = log(place).split("\n").find((line) => line.endsWith("Resources/node"));
  assert.ok(!other.includes("--entitlements"), other);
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
  // One empty line, then no others between the steps.
  await stopped(run(place, address), /^\n\S.*no certificate to sign Sneck with.*\n\S.*\n(  \d\. .*\n){4}$/, place, undefined);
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

test("GitHub's records must say who built the download", { skip }, async () => {
  const place = setUp();
  lay(place, { app: "0.1.0" });
  rmSync(join(place.fakes, "gh"));
  // Nor may it find a real one. GitHub's Linux machines have it in /usr/bin.
  const without = { body: 'PATH=$FAKES; main "$@"' };
  const releases = { "0.2.0": pack(place, "0.2.0") };
  const { address, requests } = await startServer(releases);
  const main = `${releaseWorkflow}@refs/heads/main`;

  // Whoever replaces a release can replace its checksums too, so nothing may run.
  const none = /no record that the release workflow of \S+ built this download/;
  for (const [records, words] of [
    [[], none],
    [404, none],
    [[{ signer: main.replace("release.yml", "checks.yml") }], none],
    [[{ signer: main.replace("ethandadev/", "someone/") }], none],
    [[{ signer: `${main}-2` }, { signer: `${releaseWorkflow}@refs/tags/v0.1.0` }], none],
    [[{ digest: "0".repeat(64) }], none],
    [[{ damaged: true }], /record of who built Sneck 0\.2\.0 cannot be read/],
    [[{ status: 404 }], /did not arrive\. Nothing was changed\.\s+The answer was error 404\. Run this again later/],
    [[{ status: 403 }], /did not arrive\. Nothing was changed\.\s+The answer was error 403\. Your network may block/],
    [[{ cut: true }], /did not arrive\. Nothing was changed\.\s+Check that you are online/],
    [403, /could not be asked who built Sneck 0\.2\.0[^]*may have used them up\. Wait an hour[^]*network may block GitHub/],
    [429, /may have used them up\. Wait an hour, then run this again/],
    [503, /answer was error 503\. Run this again later/],
  ]) {
    releases["0.2.0"].records = records;
    requests.length = 0;
    await stopped(run(place, address, [], without), words, place, "0.1.0");
    assert.ok(!requests.some((url) => url.includes("macos-arm64")), "it downloaded what it cannot trust");
  }
  assert.doesNotMatch(note(place, "ran.log"), /0\.2\.0/, "an unproven program ran");

  // One good record among others is enough. A release can also start from its tag.
  for (const [next, signer] of [["0.2.0", main], ["0.3.0", `${releaseWorkflow}@refs/tags/v0.3.0`]]) {
    releases[next] ??= pack(place, next);
    releases[next].records = [{ signer: main.replace("release.yml", "checks.yml") }, { signer }];
    const result = await run(place, address, [], without);
    assert.equal(result.status, 0, result.output);
    assert.match(result.output, /GitHub's records say that the release workflow of \S+ built it/);
    assert.doesNotMatch(result.output, /gh tool/);
    assert.equal(version(place.app), next);
  }
});

test("without an answer from GitHub's records, nothing is installed", { skip }, async () => {
  const place = setUp();
  const { address } = await startServer({ "0.2.0": pack(place, "0.2.0") });
  await stopped(run(place, address, [], { body: "build_records=http://127.0.0.1:1; main" }),
    /could not be asked who built Sneck 0\.2\.0[^]*Check that you are online, then run this again/, place, undefined);
});

test("if GitHub's tool is there, it has to confirm the record", { skip }, async () => {
  const place = setUp();
  lay(place, { app: "0.1.0" });
  const { address } = await startServer({ "0.2.0": pack(place, "0.2.0") });
  const refuse = (command) => writeFileSync(join(place.state, "refused-by-gh"), command);
  refuse("verify");
  await stopped(run(place, address), /gh does not confirm that record[^]*gh says no/, place, "0.1.0");
  refuse("trusted-root");
  await stopped(run(place, address), /signature of that record could not be checked[^]*gh says no/, place, "0.1.0");
  assert.doesNotMatch(note(place, "ran.log"), /0\.2\.0/, "an unproven program ran");

  refuse("");
  // Homebrew's folder is not on the PATH of a script that an app starts. The one here
  // has no gh at all, while /usr/bin has a real one on GitHub's Linux machines.
  const result = await run(place, address, [], { body: "PATH=$HOME; main" });
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /gh tool confirmed the signature/);
  const commands = note(place, "gh.log").trim().split("\n");
  assert.ok(commands.every((line) => /^attestation (trusted-root|verify) /.test(line)), commands.join("\n"));
  assert.match(commands.at(-1), new RegExp("verify .*/sneck-0\\.2\\.0-macos-arm64\\.tar\\.gz --hostname github\\.com " +
    "--repo \\S+ --cert-identity \\S+/release\\.yml@refs/heads/main --bundle .*/record\\.json$"));
});

test("a record is unpacked exactly, or refused", { skip }, async () => {
  const place = setUp();
  const text = `${buildRecord({ digest: "0".repeat(64), signer: releaseWorkflow })}${"z".repeat(300)}`;
  const packed = snappy(text);
  const unpack = async (content) => {
    writeFileSync(join(place.folder, "packed"), content);
    const { status } = await run(place, "", [], { body: `unpack_record "$HOME/packed" >"$HOME/unpacked"` });
    return status === 0 ? readFileSync(join(place.folder, "unpacked"), "utf8") : undefined;
  };
  assert.equal(await unpack(packed), text);
  const [first, ...rest] = packed;
  for (const damaged of [
    packed.subarray(0, -1), Buffer.from([first ^ 1, ...rest]), Buffer.concat([packed, Buffer.from([0, 97])]),
    Buffer.from([4, 1, 9]), Buffer.from([4, 1, 0]), Buffer.from([4, 63 << 2, 255, 255, 255, 255, 97]),
  ]) assert.equal(await unpack(damaged), undefined);
});

test("nothing is asked for without encryption", { skip }, async () => {
  const place = setUp();
  const { address, requests } = await startServer({});
  // Reading the script again brings back its own value, which the other tests replace.
  const { output } = await run(place, address, [], { body: `
    source "$SCRIPT"
    work=$HOME
    fetch "$ADDRESS/releases" "$HOME/list" || echo "curl refused with $?"` });
  assert.match(output, /curl refused with 1$/m);
  assert.deepEqual(requests, []);
});

test("a download that stalls is ended", { skip }, async () => {
  // Waiting for that takes a minute, so this looks at what curl is asked for.
  const place = setUp();
  writeFileSync(join(place.fakes, "curl"), '#!/bin/bash\nprintf "%s\\n" "$*" >"$FAKES/curl.log"\nprintf 200\n', { mode: 0o755 });
  const { status, output } = await run(place, "", [], { body: 'work=$HOME; fetch "$ADDRESS/releases" "$HOME/list"' });
  assert.equal(status, 0, output);
  const asked = readFileSync(join(place.fakes, "curl.log"), "utf8");
  for (const limit of ["--connect-timeout 20", "--speed-limit 1000 --speed-time 60", "--retry-max-time 60"]) {
    assert.ok(asked.includes(` ${limit} `), `${limit} is missing: ${asked}`);
  }
});

test("a download counts only if the answer was 200, whatever curl says", { skip }, async () => {
  const place = setUp();
  writeFileSync(join(place.fakes, "curl"), '#!/bin/bash\nprintf "%s" "${!#}"\n', { mode: 0o755 });
  const { status, output } = await run(place, "", [], { body: `
    work=$HOME
    for answer in 200 429 000 ""; do
      if fetch "$answer" "$HOME/list"; then echo complete; else echo "failed $answer"; fi
    done` });
  assert.equal(status, 0, output);
  assert.equal(output, "complete\nfailed 429\nfailed 000\nfailed \n");
});

test("curl ignores the settings of the user", { skip }, async () => {
  const place = setUp();
  writeFileSync(join(place.folder, ".curlrc"), `output = "${place.folder}/from the settings"\nurl = "file:///etc/hosts"\nproto = "=file,http"\n`);
  const { address } = await startServer({});
  const { status, output } = await run(place, address, [], { body: `work=$HOME; fetch "$ADDRESS/releases" "$HOME/list"` });
  assert.equal(status, 0, output);
  assert.match(readFileSync(join(place.folder, "list"), "utf8"), /nightly/);
  assert.ok(!existsSync(join(place.folder, "from the settings")), "it read .curlrc");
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
    spawnSync(bash, [cut], { env: { HOME: place.folder, PATH: "/usr/bin:/bin" } });
    return existsSync(mark);
  };
  for (const missing of [2, 5, 12, 100, 3000, 12000]) assert.ok(!runs(text.length - missing), `${missing}`);
  assert.ok(runs(text.length));
});

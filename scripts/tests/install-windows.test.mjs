// Runs the real install script for Windows against a local server. On Windows it
// uses Windows PowerShell 5.1, the version the owner has. Elsewhere it uses the
// newer pwsh if there is one: on the PATH, or named by SNECK_TEST_PWSH. That
// proves the steps, but not that 5.1 accepts the script.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

import {
  buildRecord, fakeProgram, releaseWorkflow, snappy, startServer, start, stateFolder, temporaryFolder, until,
} from "./install-lib.mjs";

const script = fileURLToPath(new URL("../install/install-windows.ps1", import.meta.url));
const driver = fileURLToPath(new URL("install-windows.ps1", import.meta.url));
const windows = process.platform === "win32";
const powershell = windows ? "powershell.exe" : process.env.SNECK_TEST_PWSH ?? "pwsh";
const works = spawnSync(powershell, ["-NoProfile", "-Command", "exit 0"]).status === 0;
// GitHub's Macs have pwsh too, but what a Mac does with this script proves nothing.
const skip = process.platform === "darwin" ? "script for Windows" : !works && "there is no PowerShell";

function setUp() {
  const folder = temporaryFolder();
  const base = join(folder, "Programs", "Sneck");
  mkdirSync(join(folder, "Start Menu"));
  const tools = join(folder, "tools");
  mkdirSync(tools);
  copyFileSync(fakeProgram(), join(tools, windows ? "gh.exe" : "gh"));
  return {
    folder, tools, base, app: join(base, "app"), previous: join(base, "previous"), aside: join(base, "aside"),
    shortcut: join(folder, "Start Menu", "Sneck.lnk"), state: stateFolder(folder),
  };
}

function copy(folder, version, { behavior = version, programs = ["sneck.exe", "node.exe"] } = {}) {
  mkdirSync(folder, { recursive: true });
  for (const name of programs) copyFileSync(fakeProgram(), join(folder, name));
  writeFileSync(join(folder, "behavior.txt"), behavior);
}

function pack(place, version, options) {
  const stage = join(place.folder, `stage ${version}`);
  copy(stage, version, options);
  const name = `sneck-${version}-windows-x64.zip`;
  const file = join(place.folder, name);
  const [command, args] = windows
    ? [join(process.env.SystemRoot, "System32", "tar.exe"), ["-a", "-cf", file, "."]]
    : ["zip", ["-q", "-r", file, "."]];
  assert.equal(spawnSync(command, args, { cwd: stage }).status, 0);
  rmSync(stage, { recursive: true });
  return { name, file };
}

// Puts copies where a run would have left them, without running it.
function lay(place, copies) {
  mkdirSync(place.base, { recursive: true });
  for (const [name, behavior] of Object.entries(copies)) {
    if (name === "unconfirmed") {
      writeFileSync(join(place.base, name), behavior);
    } else if (behavior) {
      const [version] = behavior.split(" ");
      copy(place[name], version, { behavior });
      writeFileSync(join(place[name], "version.txt"), version);
    }
  }
}

function install(place, address, body = "Install") {
  const args = ["-NoProfile", ...(windows ? ["-ExecutionPolicy", "Bypass"] : []), "-File", driver, script, body];
  const env = {
    ...process.env,
    SNECK_TEST_FOLDER: place.folder,
    SNECK_TEST_ADDRESS: address,
    SNECK_TEST_STATE: place.state,
    SNECK_TEST_NODE: process.execPath,
    no_proxy: "127.0.0.1",
  };
  const key = Object.keys(env).find((name) => name.toUpperCase() === "PATH");
  env[key] = `${place.tools}${windows ? ";" : ":"}${env[key]}`;
  return start(powershell, args, { env });
}

const run = (...args) => install(...args).ended;
const read = (file) => existsSync(file) ? readFileSync(file, "utf8").trim() : undefined;
const version = (folder) => read(join(folder, "behavior.txt"));
const note = (place, name) => read(join(place.state, name)) ?? "";
const running = (place) => note(place, "started");
const nowhere = "http://127.0.0.1:1";

function nothingLeft(place, label) {
  const known = ["app", "install.lock", "previous"];
  const left = existsSync(place.base) ? readdirSync(place.base).filter((name) => !known.includes(name)) : [];
  assert.deepEqual(left, [], `${label}: something was left behind`);
}

function wholeState(place, app, previous, label) {
  assert.equal(version(place.app), app, `${label}: app`);
  assert.equal(version(place.previous), previous, `${label}: previous`);
  nothingLeft(place, label);
}

async function installed(versions = ["0.1.0"]) {
  const place = setUp();
  const releases = {};
  const server = await startServer(releases);
  for (const one of versions) {
    releases[one] = pack(place, one);
    const result = await run(place, server.address, `Install ${one}`);
    assert.equal(result.status, 0, result.output);
  }
  return { place, releases, server };
}

async function stopped(result, words, place, before) {
  const { status, output } = await result;
  assert.equal(status, 1, output);
  assert.match(output, words);
  assert.equal(version(place.app), before, output);
  nothingLeft(place, output);
}

test("the file is plain ASCII, because 5.1 reads anything else wrongly", () => {
  assert.match(readFileSync(script, "latin1"), /^[\n\x20-\x7e]*$/);
});

// GitHub starts these tests from PowerShell 7, so there the rest of them proves it too.
test("the script uses no command that 5.1 loses when PowerShell 7 is behind it", () => {
  const lost = /\b(Get-FileHash|New-TemporaryFile|New-Guid|Format-Hex|Import-PowerShellDataFile|ConvertFrom-SddlString)\b/;
  const code = readFileSync(script, "latin1").split("\n").filter((line) => !line.trimStart().startsWith("#"));
  assert.deepEqual(code.filter((line) => lost.test(line)), []);
});

test("versions are compared as numbers", { skip }, async () => {
  const { status, output } = await run(setUp(), "", `
    foreach ($pair in @('0.10.0','0.9.0'), @('0.9.0','0.10.0'), @('1.0.0','0.99.99'), @('0.1.0','0.1.0')) {
      Write-Host (Test-Newer $pair[0] $pair[1])
    }
    foreach ($text in '1.2.3','0.10.0','01.2.3','1.2','1.2.3.4','1.2.3-beta','v1.2.3',"1.2.3\`n",'9999999.0.0','') {
      Write-Host (Test-Version $text)
    }`);
  assert.equal(status, 0, output);
  assert.deepEqual(output.trim().split(/\r?\n/), [
    "True", "False", "True", "False",
    "True", "True", "False", "False", "False", "False", "False", "False", "False", "False",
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
  assert.ok(existsSync(place.shortcut));

  requests.length = 0;
  result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /0\.9\.0 is already installed\. Nothing to do/);
  assert.deepEqual(requests, ["/releases"]);

  releases["0.10.0"] = pack(place, "0.10.0");
  result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /Closing Sneck[^]*0\.10\.0 is installed and running[^]*0\.9\.0 was kept/);
  assert.equal(running(place), "0.10.0");

  for (const [now, before] of [["0.9.0", "0.10.0"], ["0.10.0", "0.9.0"]]) {
    result = await run(place, address, "Install -Back");
    assert.equal(result.status, 0, result.output);
    assert.equal(version(place.app), now);
    assert.equal(version(place.previous), before);
    assert.equal(running(place), now);
  }
  assert.deepEqual(readdirSync(place.base).sort(), ["app", "install.lock", "previous"]);

  delete releases["0.10.0"];
  result = await run(place, address);
  assert.match(result.output, /newest release is 0\.9\.0\. Nothing to do/);
  assert.equal(version(place.app), "0.10.0");
});

test("a bad download changes nothing, and the next run works", { skip }, async () => {
  const { place, releases, server } = await installed();
  const good = pack(place, "0.2.0");
  const partial = pack(place, "0.3.0", { programs: ["sneck.exe"] });
  for (const [bad, words] of [
    [{ ...good, wrongSum: true }, /does not match its checksum/],
    [{ ...good, noSum: true }, /has no checksum for/],
    [{ ...good, cut: true }, /stopped before it was complete/],
    [{ ...good, file: partial.file }, /is not Sneck 0\.2\.0/],
    [{ ...good, file: driver }, /could not be unpacked/],
  ]) {
    releases["0.2.0"] = bad;
    await stopped(run(place, server.address), words, place, "0.1.0");
    assert.equal(running(place), "0.1.0");
    assert.ok(!existsSync(join(place.state, "quit")), "Sneck was closed");
  }
  await stopped(run(place, "http://127.0.0.1:1"), /could not be downloaded/, place, "0.1.0");
  await stopped(run(place, server.address, "Install 0.7.0"), /0\.7\.0 could not be downloaded/, place, "0.1.0");
  releases["0.2.0"] = good;
  const result = await run(place, server.address);
  assert.equal(result.status, 0, result.output);
  assert.equal(version(place.app), "0.2.0");
});

test("a copy that cannot start is never put in place", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0", { behavior: "9.9.9" });
  await stopped(run(place, server.address), /0\.2\.0 does not start on this PC/, place, "0.1.0");
  await stopped(run(place, server.address, "function Get-SmartAppControl { 'on' }; Install"),
    /Smart App Control is on, and it blocks programs that are not signed/, place, "0.1.0");
});

test("going back needs a previous version that starts", { skip }, async () => {
  const place = setUp();
  lay(place, { app: "0.2.0", previous: "0.1.0" });
  rmSync(join(place.previous, "node.exe"));
  const { status, output } = await run(place, nowhere, "Install -Back");
  assert.equal(status, 1, output);
  assert.match(output, /0\.1\.0 does not start on this PC[^]*Nothing was changed/);
  wholeState(place, "0.2.0", "0.1.0", output);
  assert.equal(running(place), "", output);
});

test("a copy that does not answer is ended after a while", { skip }, async () => {
  const place = setUp();
  lay(place, { app: "0.1.0" });
  const { address } = await startServer({ "0.2.0": pack(place, "0.2.0", { behavior: "0.2.0 slow" }) });
  // It would answer after a minute, and then be installed.
  await stopped(run(place, address, `
    $real = \${function:Invoke-Program}
    function Invoke-Program($Program, $Arguments, $Seconds) {
      if ($Arguments[0] -eq '--version') { $Seconds = 1 }
      & $real $Program $Arguments $Seconds
    }
    Install`), /0\.2\.0 does not start on this PC\.\s+It did not finish within 1 seconds/, place, "0.1.0");
});

test("a copy that does not stay open is replaced by the one before", { skip }, async () => {
  const { place, releases, server } = await installed(["0.1.0", "0.2.0"]);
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

test("Windows refusing the replacement leaves the installed copy running", { skip }, async () => {
  const { place, releases, server } = await installed(["0.1.0", "0.2.0"]);
  releases["0.3.0"] = pack(place, "0.3.0");
  const refuse = (number, then) => `
    $real = \${function:Rename-Folder}
    $script:moves = 0
    function Rename-Folder($From, $To) {
      $script:moves++
      if ($script:moves -eq ${number}) { throw 'refused' }
      & $real $From $To
    }
    ${then}`;
  for (const number of [1, 2, 3]) {
    for (const then of ["Install", "Install -Back"]) {
      rmSync(join(place.state, "started"), { force: true });
      await stopped(run(place, server.address, refuse(number, then)),
        /did not let this script put the new copy in place\. The one from before is still there/, place, "0.2.0");
      assert.equal(version(place.previous), "0.1.0", `${then}, move ${number}`);
      assert.equal(running(place), "0.2.0");
    }
  }
});

test("a rename that Windows refuses at first is tried again", { skip }, async () => {
  // The script waits after each refusal. During the second wait, the folder that is
  // in the way disappears.
  const { status, output } = await run(setUp(), "", `
    $old, $new = 'old', 'new' | ForEach-Object { Join-Path $env:SNECK_TEST_FOLDER $_ }
    $null = New-Item -ItemType Directory -Path $old, $new
    $script:waits = 0
    function Start-Sleep {
      $script:waits++
      if ($script:waits -eq 2) { [IO.Directory]::Delete($new) }
    }
    Rename-Folder $old $new
    Write-Host "waits: $script:waits, old: $(Test-Path $old), new: $(Test-Path $new)"`);
  assert.equal(status, 0, output);
  assert.equal(output.trim(), "waits: 2, old: False, new: True");
});

test("a folder that stays locked is named in plain words, and the next run goes on", { skip }, async () => {
  const locked = "function Rename-Folder { throw 'in use' }; Install";
  const place = setUp();
  lay(place, { previous: "0.2.0" });
  let result = await run(place, nowhere, locked);
  assert.equal(result.status, 1, result.output);
  assert.match(result.output, /could not be repaired\.\r?\nClose programs[^]*in use/);

  lay(place, { app: "0.3.0 crashes", unconfirmed: "update" });
  result = await run(place, nowhere, locked);
  assert.equal(result.status, 1, result.output);
  assert.match(result.output, /0\.3\.0 did not stay open, and Windows did not let this script take it away[^]*in use/);
  result = await run(place, nowhere);
  assert.match(result.output, /0\.3\.0 did not stay open, so version 0\.2\.0 was put back/);
  wholeState(place, "0.2.0", undefined, result.output);
});

test("Sneck is opened again if Windows refuses to move anything back, or it says why not", { skip }, async () => {
  // Refuses every rename from this one on.
  const refuse = (number) => `
    $allowed = \${function:Rename-Folder}
    $script:tries = 0
    function Rename-Folder($From, $To) {
      $script:tries++
      if ($script:tries -ge ${number}) { throw 'in use' }
      & $allowed $From $To
    }
    $null = Start-Sneck @{ App = 'APP' }
    Install`;
  const advice = "Close programs that may use its folder, then run this again\\.";
  const undo = `not finished, and Windows did not let this script undo it\\.\\s+${advice}\\s+`;
  const damaged = `damaged copy of Sneck could not be taken away\\.\\s+${advice}\\s+`;
  await Promise.all([
    ["", refuse(2), `${undo}in use`, true],
    ["", refuse(3), `${undo}Sneck cannot be opened until then\\.\\s+in use`, false],
    ["damaged", refuse(1), `${damaged}in use`, true],
    ["damaged", refuse(2), `${damaged}Sneck cannot be opened until then\\.\\s+in use`, false],
  ].map(async ([state, body, words, opened]) => {
    const place = setUp();
    lay(place, { app: "0.2.0", previous: "0.1.0" });
    if (state) rmSync(join(place.app, "node.exe"));
    const { address } = await startServer({ "0.3.0": pack(place, "0.3.0") });
    const { status, output } = await run(place, address, body.replace("APP", place.app));
    assert.equal(status, 1, output);
    assert.match(output, new RegExp(words));
    assert.match(output, /Closing Sneck/);
    assert.equal(output.match(/Starting Sneck 0\.2\.0/g)?.length, opened ? 2 : 1, output);
    assert.equal(version(place.app), opened ? "0.2.0" : undefined, output);

    // Without a network, so that the next run can only repair.
    const next = await run(place, nowhere);
    if (state && !opened) wholeState(place, "0.1.0", undefined, next.output);
    else wholeState(place, "0.2.0", "0.1.0", next.output);
  }));
});

test("half a replacement is repaired, whatever the last step was", { skip }, async () => {
  // Each line is a state of app, previous, aside and the mark between two steps,
  // then what app and previous must be afterward.
  const states = [
    ["0.2.0", "", "0.1.0", "", "0.2.0", "0.1.0"], // after previous to aside
    ["", "0.2.0", "0.1.0", "", "0.2.0", "0.1.0"], // after app to previous
    ["", "0.2.0", "0.1.0", "back", "0.2.0", "0.1.0"], // after the mark
    ["", "0.2.0", "", "update", "0.2.0", ""], // the same without an older copy
    ["", "", "", "update", "", ""], // a first installation
    ["0.3.0", "0.2.0", "0.1.0", "", "0.3.0", "0.2.0"], // seen to stay open, not cleaned up
    ["0.2.0", "0.1.0", "", "", "0.2.0", "0.1.0"], // nothing to repair
  ];
  await Promise.all(states.map(async ([app, previous, aside, unconfirmed, appAfter, previousAfter]) => {
    const place = setUp();
    lay(place, { app, previous, aside, ...(unconfirmed && { unconfirmed }) });
    const { status, output } = await run(place, "", "function Update-Sneck {}; Install");
    assert.equal(status, 0, output);
    const label = JSON.stringify([app, previous, aside, unconfirmed]);
    wholeState(place, appAfter || undefined, previousAfter || undefined, label);
    assert.equal(running(place), "", label);
  }));
});

const moves = [
  ["Install", { app: "0.2.0", previous: "0.1.0" }, { app: "0.3.0", previous: "0.2.0" }],
  ["Install -Back", { app: "0.2.0", previous: "0.1.0" }, { app: "0.1.0", previous: "0.2.0" }],
].flatMap((line) => [1, 2, 3].map((last) => [...line, last]));

test("a run that is killed after any rename loses nothing", { skip }, async () => {
  await Promise.all(moves.map(async ([body, copies, after, last]) => {
    const place = setUp();
    lay(place, copies);
    const { address } = await startServer({ "0.3.0": pack(place, "0.3.0") });
    const killed = await run(place, address, `
      After-Each-Move { param($Count) if ($Count -eq ${last}) { [Diagnostics.Process]::GetCurrentProcess().Kill(); Start-Sleep 60 } }
      ${body}`);
    assert.notEqual(killed.status, 0, killed.output);
    // Without a network, so that this run can only repair.
    const { output } = await run(place, nowhere);
    const expected = last === 3 ? after : copies;
    wholeState(place, expected.app, expected.previous, `${body} ${last} ${output}`);
    if (last === 3) assert.equal(running(place), expected.app);
  }));
});

test("Ctrl+C after any rename puts everything back", { skip: skip || (windows && "only Linux can send it to one program") }, async () => {
  await Promise.all(moves.map(async ([body, copies, , last]) => {
    const place = setUp();
    lay(place, copies);
    const { address } = await startServer({ "0.3.0": pack(place, "0.3.0") });
    const { output } = await run(place, address, `
      $null = Start-Sneck @{ App = '${place.app}' }
      After-Each-Move { param($Count) if ($Count -eq ${last}) { /bin/kill -INT $PID; Start-Sleep 60 } }
      ${body}
      Write-Host 'it went on'`);
    assert.doesNotMatch(output, /it went on/);
    wholeState(place, copies.app, copies.previous, `${body} ${last} ${output}`);
    assert.equal(running(place), copies.app, output);
    assert.equal(output.match(/Starting Sneck 0\.2\.0/g)?.length, 2, output);
  }));
});

test("a run that ends while it waits leaves nothing unproven", { skip }, async () => {
  const cases = ["SIGINT", "SIGKILL"].flatMap((signal) =>
    [["0.3.0", "Install"], ["0.3.0 crashes", "Install"], ["0.1.0 crashes", "Install -Back"]].map((one) => [signal, ...one]));
  await Promise.all(cases.map(async ([signal, behavior, body]) => {
    const label = `${signal} ${behavior}`;
    const back = body.endsWith("-Back");
    const [started, habit] = behavior.split(" ");
    const place = setUp();
    lay(place, { app: "0.2.0", previous: back ? behavior : "0.1.0" });
    const { address } = await startServer(back ? {} : { "0.3.0": pack(place, "0.3.0", { behavior }) });
    const waiting = install(place, address, `$SecondsToSettle = 60; ${body}`);
    await until(() => running(place) === started);
    waiting.child.kill(signal);
    const ended = await waiting.ended;
    assert.match(ended.output, new RegExp(`Starting Sneck ${started}`), label);
    // On Windows, Node can only end the program, as SIGKILL does.
    if (signal === "SIGINT" && !windows) assert.match(ended.output, /Run it again to finish/, label);
    assert.equal(version(place.app), behavior, label);
    writeFileSync(join(place.state, "quit"), "");
    rmSync(join(place.state, "started"));

    // The next run finds out first, whatever it is asked to do.
    const next = await run(place, nowhere, body);
    assert.match(next.output, /stopped before it had seen Sneck stay open/, label);
    if (habit) {
      assert.equal(next.status, 1, next.output);
      assert.match(next.output, new RegExp(`${started} did not stay open, so version 0\\.2\\.0 was put back`), label);
      wholeState(place, "0.2.0", back ? behavior : "0.1.0", label);
      assert.equal(running(place), "0.2.0", label);
    } else {
      wholeState(place, "0.3.0", "0.2.0", label);
      assert.equal(running(place), "0.3.0", label);
    }
  }));
});

test("an installed copy is checked before it counts as installed", { skip }, async () => {
  const place = setUp();
  const { address } = await startServer({ "0.2.0": pack(place, "0.2.0") });
  lay(place, { app: "0.2.0", previous: "0.1.0" });

  // It was not running, so it is started.
  let result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /already installed\. Nothing to do/);
  assert.equal(running(place), "0.2.0");

  // A damaged copy is replaced, and never becomes the previous version.
  const close = async () => {
    writeFileSync(join(place.state, "quit"), "");
    await new Promise((done) => setTimeout(done, 1000));
  };
  for (const name of ["sneck.exe", "node.exe", "version.txt"]) {
    await close();
    rmSync(join(place.app, name));
    result = await run(place, address);
    assert.equal(result.status, 0, result.output);
    assert.match(result.output, /0\.2\.0 is installed and running/);
    wholeState(place, "0.2.0", "0.1.0", result.output);
  }

  await close();
  writeFileSync(join(place.app, "behavior.txt"), "0.2.0 crashes");
  await stopped(run(place, address), /it does not stay open[^]*-Back/, place, "0.2.0 crashes");
});

test("a folder that Windows does not let go of never stops a run", { skip }, async () => {
  // Refuses to delete a folder a number of times, as when a virus scanner reads it.
  const refuse = (folder, times) => `
    $script:left = ${times}
    function Remove-Item([string]$LiteralPath, [switch]$Recurse, [switch]$Force) {
      if ((Split-Path $LiteralPath -Leaf) -like '${folder}' -and $script:left -gt 0) { $script:left--; throw 'in use' }
      Microsoft.PowerShell.Management\\Remove-Item -LiteralPath $LiteralPath -Recurse -Force
    }
    Install`;
  await Promise.all(["aside", "work-*"].map(async (folder) => {
    const place = setUp();
    lay(place, { app: "0.2.0", previous: "0.1.0" });
    const releases = { "0.3.0": pack(place, "0.3.0") };
    const { address } = await startServer(releases);
    let result = await run(place, address, refuse(folder, 1));
    assert.equal(result.status, 0, result.output);
    wholeState(place, "0.3.0", "0.2.0", `${folder} ${result.output}`);

    releases["0.4.0"] = pack(place, "0.4.0");
    result = await run(place, address, refuse(folder, 1000));
    assert.equal(result.status, 0, result.output);
    assert.match(result.output, /0\.4\.0 is installed and running/);
    assert.match(result.output, /could not be deleted yet/);
    assert.equal(version(place.app), "0.4.0");
    assert.equal(version(place.previous), "0.3.0");

    result = await run(place, address, "Install -Back");
    assert.equal(result.status, 0, result.output);
    wholeState(place, "0.3.0", "0.4.0", `${folder} ${result.output}`);
  }));
});

test("Sneck does not inherit the policy or the folder of this script", { skip }, async () => {
  const place = setUp();
  const { address } = await startServer({ "0.1.0": pack(place, "0.1.0") });
  const { status, output } = await run(place, address, `
    $env:PSExecutionPolicyPreference = 'Bypass'
    Install
    Write-Host "afterward: $env:PSExecutionPolicyPreference"
    Write-Host "folder: $([Environment]::CurrentDirectory)"`);
  assert.equal(status, 0, output);
  const [folder, policy = ""] = note(place, "inherited").split(/\r?\n/);
  assert.equal(policy, "");
  assert.equal(folder.toLowerCase(), homedir().toLowerCase());
  assert.match(output, /afterward: Bypass/, "the rest of the script lost its policy");
  assert.ok(output.toLowerCase().includes(`folder: ${homedir()}`.toLowerCase()), output);
});

test("a program that Sneck opened does not block the next update", { skip: skip || (!windows && "Linux does not lock folders") }, async () => {
  const place = setUp();
  const releases = { "0.1.0": pack(place, "0.1.0", { behavior: "0.1.0 opens" }) };
  const { address } = await startServer(releases);
  assert.equal((await run(place, address)).status, 0);
  writeFileSync(join(place.state, "quit"), "");
  await new Promise((done) => setTimeout(done, 1000));
  rmSync(join(place.state, "started"));

  // From the Start menu, so in the folder that the shortcut names.
  const opened = await run(place, "", `Start-Process '${place.shortcut}'`);
  assert.equal(opened.status, 0, opened.output);
  await until(() => running(place) === "0.1.0");
  releases["0.2.0"] = pack(place, "0.2.0");
  const result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.equal(version(place.app), "0.2.0");
});

test("a script that was killed during the download does not block the next", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0");
  const here = join(place.folder, "here");
  const killed = install(place, server.address,
    "function Find-BuildRecord { [IO.File]::WriteAllText((Join-Path $env:SNECK_TEST_FOLDER 'here'), ''); Start-Sleep 60 }; Install");
  await until(() => existsSync(here));
  const second = await run(place, server.address);
  assert.equal(second.status, 1, second.output);
  assert.match(second.output, /Another installation is still running/);

  killed.child.kill("SIGKILL");
  await killed.ended;
  const result = await run(place, server.address);
  assert.equal(result.status, 0, result.output);
  wholeState(place, "0.2.0", "0.1.0", result.output);
});

test("other computers are refused", { skip }, async () => {
  const place = setUp();
  for (const [computer, words] of [
    ["Build = 22631; Processor = 'AMD64'; Elevated = $false", /build 26100.*This PC has build 22631/],
    ["Build = 26200; Processor = 'ARM64'; Elevated = $false", /x64 processor/],
    ["Build = 26200; Processor = 'AMD64'; Elevated = $true", /not as administrator/],
  ]) {
    await stopped(run(place, "", `function Get-Computer { @{ ${computer} } }; Install`), words, place, undefined);
  }
  await stopped(run(place, "", "Install '..\\..\\x'"), /A version looks like/, place, undefined);
  await stopped(run(place, "", "Install -Back"), /no previous version/, place, undefined);
});

test("GitHub's records must say who built the download", { skip }, async () => {
  const main = `${releaseWorkflow}@refs/heads/main`;
  // Without gh, which the script looks up with this command.
  const without = "function Get-Command {}; Install";

  // Whoever replaces a release can replace its checksums too, so nothing may run.
  const none = /no record that the release workflow of \S+ built this download/;
  await Promise.all([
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
    [403, /could not be asked who built Sneck 0\.2\.0[^]*may have used them up\.\s+Wait an hour[^]*network may block GitHub/],
    [429, /may have used them up\.\s+Wait an hour, then run this again/],
    [503, /answer was error 503\. Run this again later/],
  ].map(async ([records, words]) => {
    const place = setUp();
    lay(place, { app: "0.1.0" });
    const { address, requests } = await startServer({ "0.2.0": { ...pack(place, "0.2.0"), records } });
    await stopped(run(place, address, without), words, place, "0.1.0");
    assert.ok(!requests.some((url) => url.includes("windows-x64")), "it downloaded what it cannot trust");
    assert.doesNotMatch(note(place, "ran.log"), /0\.2\.0/, "an unproven program ran");
  }));

  // One good record among others is enough. A release can also start from its tag.
  const place = setUp();
  const releases = {};
  const { address } = await startServer(releases);
  for (const [next, signer] of [["0.2.0", main], ["0.3.0", `${releaseWorkflow}@refs/tags/v0.3.0`]]) {
    releases[next] = { ...pack(place, next), records: [{ signer: main.replace("release.yml", "checks.yml") }, { signer }] };
    await stopped(run(place, address, `$BuildRecords = '${nowhere}'; Install ${next}`),
      /could not be asked who built[^]*Check that you are online, then run this again/, place, version(place.app));
    const result = await run(place, address, without);
    assert.equal(result.status, 0, result.output);
    assert.match(result.output, /GitHub's records say that the release workflow of \S+ built it/);
    assert.doesNotMatch(result.output, /gh tool/);
    assert.equal(version(place.app), next);
  }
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
  const result = await run(place, address);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /gh tool confirmed the signature/);
  const commands = note(place, "gh.log").split(/\r?\n/);
  assert.ok(commands.every((line) => /^attestation (trusted-root|verify) /.test(line)), commands.join("\n"));
  assert.match(commands.at(-1), new RegExp("verify .*sneck-0\\.2\\.0-windows-x64\\.zip --hostname github\\.com " +
    "--repo \\S+ --cert-identity \\S+/release\\.yml@refs/heads/main --bundle .*record\\.json$"));
});

test("a record is unpacked exactly, or refused", { skip }, async () => {
  const place = setUp();
  const text = `${buildRecord({ digest: "0".repeat(64), signer: releaseWorkflow })}${"z".repeat(300)}`;
  const packed = snappy(text);
  const [first, ...rest] = packed;
  const files = [
    packed, packed.subarray(0, -1), Buffer.from([first ^ 1, ...rest]), Buffer.concat([packed, Buffer.from([0, 97])]),
    Buffer.from([4, 1, 9]), Buffer.from([4, 1, 0]), Buffer.from([4, 63 << 2, 255, 255, 255, 255, 97]),
  ];
  files.forEach((content, index) => writeFileSync(join(place.folder, `packed-${index}`), content));
  const { status, output } = await run(place, "", `
    foreach ($index in 0..${files.length - 1}) {
      $file = Join-Path $env:SNECK_TEST_FOLDER "packed-$index"
      try { [IO.File]::WriteAllBytes("$file.txt", (Expand-Record ([IO.File]::ReadAllBytes($file)))) } catch { Write-Host "refused $index" }
    }`);
  assert.equal(status, 0, output);
  assert.equal(readFileSync(join(place.folder, "packed-0.txt"), "utf8"), text);
  assert.deepEqual(output.trim().split(/\r?\n/), files.slice(1).map((_, index) => `refused ${index + 1}`));
});

test("nothing is asked for without encryption", { skip }, async () => {
  const { address, requests } = await startServer({});
  // Reading the script again brings back its own value, which the other tests replace.
  const { status, output } = await run(setUp(), address, `
    . $Script
    $answer = Receive-File $folders "$env:SNECK_TEST_ADDRESS/releases" (Join-Path $env:SNECK_TEST_FOLDER 'list')
    Write-Host "complete: $($answer.Complete), status: $($answer.Status)"`);
  assert.equal(status, 0, output);
  assert.match(output, /http[^]*complete: False, status: 000/);
  assert.deepEqual(requests, []);
});

test("a download counts only if the answer was 200, whatever curl says", { skip }, async () => {
  const { status, output } = await run(setUp(), "", `foreach ($answer in '200', '429', '000', '') {
    function Invoke-Program { @{ Code = 0; Output = $answer; Errors = '' } }
    Write-Host (Receive-File $folders 'address' 'file').Complete
  }`);
  assert.equal(status, 0, output);
  assert.deepEqual(output.trim().split(/\r?\n/), ["True", "False", "False", "False"]);
});

test("curl ignores the settings of the user", { skip }, async () => {
  const place = setUp();
  const list = join(place.folder, "list");
  writeFileSync(join(place.folder, ".curlrc"), `output = "${list} from the settings"\nurl = "file:///nothing"\nproto = "=file,http"\n`);
  const { address } = await startServer({});
  const { status, output } = await run(place, address, `
    $env:CURL_HOME = $env:SNECK_TEST_FOLDER
    if (-not (Receive-File $folders "$env:SNECK_TEST_ADDRESS/releases" '${list}').Complete) { throw 'curl failed' }`);
  assert.equal(status, 0, output);
  assert.match(read(list), /nightly/);
});

test("the shortcut carries the folder, the app id and the activator", { skip: skip || (!windows && "shortcuts exist only on Windows") }, async () => {
  const { place } = await installed();
  // One that an older script made is corrected.
  const { status, output } = await run(place, "",
    `$at = @{ App = '${place.app}'; Shortcut = '${place.shortcut}' }; Set-Shortcut $at
     [Sneck.Shortcut]::Save($at.Shortcut, "$($at.App)\\sneck.exe", $at.App, $AppId, $ToastActivator)
     Set-Shortcut $at; [Sneck.Shortcut]::Read('${place.shortcut}') | Write-Host`);
  assert.equal(status, 0, output);
  const [program, folder, id, activator] = output.trim().split(/\r?\n/);
  // The temporary folder can have a short name, and Windows writes the long one.
  assert.equal(program.toLowerCase(), realpathSync.native(join(place.app, "sneck.exe")).toLowerCase());
  assert.equal(folder.toLowerCase(), homedir().toLowerCase());
  assert.equal(id, "sneck.launcher");
  assert.equal(activator, "7edcf83a-caa6-4e5b-9c36-ed31d9be9f2a");
});

test("the shortcut code compiles as C# 5, all that 5.1 knows", { skip: skip || (windows && "5.1 compiles it itself") }, async () => {
  const { status, output } = await run(setUp(), "",
    "Add-Type -TypeDefinition $ShortcutCode -CompilerOptions '-langversion:5'; [Sneck.Shortcut].GetMethods().Name -join ' ' | Write-Host");
  assert.equal(status, 0, output);
  assert.match(output, /^Save Read /);
});

test("a script that arrived in part does nothing", { skip }, async () => {
  // The start of the work is swapped for a mark, so that running it is visible.
  const place = setUp();
  const mark = join(place.folder, "started working");
  const text = readFileSync(script, "utf8")
    .replace("\n        Install-Sneck $Version $Back.IsPresent\n", `\n        [IO.File]::WriteAllText('${mark}', '')\n`);
  const cut = join(place.folder, "cut.ps1");
  const runs = (length) => {
    writeFileSync(cut, text.slice(0, length));
    spawnSync(powershell, ["-NoProfile", ...(windows ? ["-ExecutionPolicy", "Bypass"] : []), "-File", cut]);
    return existsSync(mark);
  };
  for (const missing of [2, 30, 120, 3000, 12000]) assert.ok(!runs(text.length - missing), `${missing}`);
  assert.ok(runs(text.length));
});

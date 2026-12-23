// Runs the real install script for Windows against a local server. On Windows it
// uses Windows PowerShell 5.1, the version the owner has. Elsewhere it uses the
// newer pwsh if there is one: on the PATH, or named by SNECK_TEST_PWSH. That
// proves the steps, but not that 5.1 accepts the script.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

import { fakeProgram, startServer, start, stateFolder, temporaryFolder } from "./install-lib.mjs";

const script = fileURLToPath(new URL("../install/install-windows.ps1", import.meta.url));
const driver = fileURLToPath(new URL("install-windows.ps1", import.meta.url));
const windows = process.platform === "win32";
const powershell = windows ? "powershell.exe" : process.env.SNECK_TEST_PWSH ?? "pwsh";
const skip = spawnSync(powershell, ["-NoProfile", "-Command", "exit 0"]).status === 0 ? false : "there is no PowerShell";

function setUp() {
  const folder = temporaryFolder();
  const base = join(folder, "Programs", "Sneck");
  mkdirSync(join(folder, "Start Menu"));
  return {
    folder, base, app: join(base, "app"), previous: join(base, "previous"), aside: join(base, "aside"),
    shortcut: join(folder, "Start Menu", "Sneck.lnk"), state: stateFolder(folder),
  };
}

function pack(place, version, { behavior = version, programs = ["sneck.exe", "node.exe"] } = {}) {
  const stage = join(place.folder, `stage ${version}`);
  mkdirSync(stage);
  for (const name of programs) copyFileSync(fakeProgram(), join(stage, name));
  writeFileSync(join(stage, "behavior.txt"), behavior);
  const name = `sneck-${version}-windows-x64.zip`;
  const file = join(place.folder, name);
  const [command, args] = windows
    ? [join(process.env.SystemRoot, "System32", "tar.exe"), ["-a", "-cf", file, "."]]
    : ["zip", ["-q", "-r", file, "."]];
  assert.equal(spawnSync(command, args, { cwd: stage }).status, 0);
  rmSync(stage, { recursive: true });
  return { name, file };
}

function install(place, address, body = "Install", path = "") {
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
  if (path) env[key] = `${path}${windows ? ";" : ":"}${env[key]}`;
  return start(powershell, args, { env });
}

const run = (...args) => install(...args).ended;
const read = (file) => existsSync(file) ? readFileSync(file, "utf8").trim() : undefined;
const version = (folder) => read(join(folder, "behavior.txt"));
const running = (place) => read(join(place.state, "started"));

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
  assert.ok(!existsSync(join(place.base, "work")), "the download was left behind");
  assert.ok(!existsSync(place.aside), "a half finished replacement was left behind");
}

test("the file is plain ASCII, because 5.1 reads anything else wrongly", () => {
  assert.match(readFileSync(script, "latin1"), /^[\n\x20-\x7e]*$/);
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

test("a copy that does not stay open is replaced by the one before", { skip }, async () => {
  const { place, releases, server } = await installed(["0.1.0", "0.2.0"]);
  releases["0.3.0"] = pack(place, "0.3.0", { behavior: "0.3.0 crashes" });
  await stopped(run(place, server.address), /did not stay open, so version 0\.2\.0 was put back/, place, "0.2.0");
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
      await stopped(run(place, server.address, refuse(number, then)), /did not let this script replace/, place, "0.2.0");
      assert.equal(version(place.previous), "0.1.0", `${then}, move ${number}`);
      assert.equal(running(place), "0.2.0");
    }
  }
});

test("a replacement that stops at any point is repaired", { skip }, async () => {
  // Each line is a state of app, previous and aside between two renames, then
  // what app and previous must be afterward.
  const states = [
    ["new", "old", "older", "new", "old"],
    ["old", "", "older", "old", "older"],
    ["", "old", "older", "old", "older"],
    ["", "old", "", "old", ""],
    ["", "older", "old", "older", "old"],
    ["older", "", "old", "older", "old"],
    ["old", "older", "", "old", "older"],
    ["", "", "", "", ""],
  ];
  for (const [app, previous, aside, appAfter, previousAfter] of states) {
    const place = setUp();
    for (const [folder, content] of [[place.app, app], [place.previous, previous], [place.aside, aside]]) {
      if (!content) continue;
      mkdirSync(folder, { recursive: true });
      writeFileSync(join(folder, "behavior.txt"), content);
    }
    const { status, output } = await run(place, "", "function Update-Sneck {}; Install");
    assert.equal(status, 0, output);
    const label = JSON.stringify([app, previous, aside]);
    assert.equal(version(place.app), appAfter || undefined, label);
    assert.equal(version(place.previous), previousAfter || undefined, label);
    assert.ok(!existsSync(place.aside), label);
  }
});

test("a script that was killed during the download does not block the next", { skip }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0");
  const here = join(place.folder, "here");
  const killed = install(place, server.address,
    "function Assert-Origin { [IO.File]::WriteAllText((Join-Path $env:SNECK_TEST_FOLDER 'here'), ''); Start-Sleep 60 }; Install");
  while (!existsSync(here)) await new Promise((done) => setTimeout(done, 50));
  const second = await run(place, server.address);
  assert.equal(second.status, 1, second.output);
  assert.match(second.output, /Another installation is still running/);

  killed.child.kill("SIGKILL");
  await killed.ended;
  const result = await run(place, server.address);
  assert.equal(result.status, 0, result.output);
  assert.equal(version(place.app), "0.2.0");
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

test("GitHub's tool, if signed in, must confirm the origin", { skip: skip || (windows && "the stand-in is a Linux script") }, async () => {
  const { place, releases, server } = await installed();
  releases["0.2.0"] = pack(place, "0.2.0");
  const path = join(place.folder, "tools");
  mkdirSync(path);
  const write = (verify) => writeFileSync(join(path, "gh"),
    `#!/bin/sh\n[ "$1" = auth ] && exit 0\necho "gh says no"\nexit ${verify}\n`, { mode: 0o755 });
  write(1);
  await stopped(run(place, server.address, "Install", path), /does not confirm[^]*gh says no/, place, "0.1.0");
  write(0);
  const result = await run(place, server.address, "Install", path);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /GitHub confirms that the release workflow built it/);
});

test("the shortcut carries the app id and the activator", { skip: skip || (!windows && "shortcuts exist only on Windows") }, async () => {
  const { place } = await installed();
  const { status, output } = await run(place, "",
    `Set-Shortcut @{ App = '${place.app}'; Shortcut = '${place.shortcut}' }; [Sneck.Shortcut]::Read('${place.shortcut}') | Write-Host`);
  assert.equal(status, 0, output);
  const [program, id, activator] = output.trim().split(/\r?\n/);
  assert.equal(program.toLowerCase(), join(place.app, "sneck.exe").toLowerCase());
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

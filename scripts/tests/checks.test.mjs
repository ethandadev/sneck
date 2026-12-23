// Proves that each check fails when it should. Run with:
// node --test 'scripts/tests/*.test.mjs'

import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { after, test } from "node:test";

const scripts = fileURLToPath(new URL("..", import.meta.url));
const folders = [];

// The git settings of this machine must not decide whether a test passes.
process.env.GIT_CONFIG_GLOBAL = "/dev/null";
process.env.GIT_CONFIG_NOSYSTEM = "1";
after(() => folders.forEach((folder) => rmSync(folder, { recursive: true, force: true })));

function temporaryFolder() {
  const folder = mkdtempSync(join(tmpdir(), "sneck-checks-"));
  folders.push(folder);
  return folder;
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", ...options });
  if (result.error) throw result.error;
  return { status: result.status, output: result.stdout + result.stderr };
}

function repository() {
  const folder = temporaryFolder();
  assert.equal(run("git", ["init", "--quiet", folder]).status, 0);
  for (const [key, value] of [["user.name", "Test"], ["user.email", noReply]]) {
    assert.equal(run("git", ["config", key, value], { cwd: folder }).status, 0);
  }
  return folder;
}

function write(folder, files) {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, name)), { recursive: true });
    writeFileSync(join(folder, name), text);
  }
}

function commit(folder, author, committer = author, message = "test") {
  const result = run(
    "git",
    ["-c", "commit.gpgSign=false", "commit", "--quiet", "--allow-empty", "--message", message],
    {
      cwd: folder,
      env: {
        ...process.env,
        GIT_AUTHOR_NAME: "Test",
        GIT_AUTHOR_EMAIL: author,
        GIT_COMMITTER_NAME: "Test",
        GIT_COMMITTER_EMAIL: committer,
      },
    },
  );
  assert.equal(result.status, 0, result.output);
}

const checkEmails = (folder) => run(join(scripts, "check-commit-emails.sh"), [folder]);
const checkText = (folder) => run("node", [join(scripts, "check-text.mjs"), folder]);
const checkSecrets = (folder) => run(join(scripts, "check-secrets.sh"), [folder]);
const checkCoreCrates = (folder) => run(join(scripts, "check-core-crates.sh"), [folder]);

const noReply = "1+someone@users.noreply.github.com";

test("no-reply addresses pass", () => {
  const folder = repository();
  assert.equal(checkEmails(folder).status, 0);
  commit(folder, noReply);
  commit(folder, "noreply@anthropic.com");
  commit(folder, noReply, "noreply@github.com"); // made on github.com
  const result = checkEmails(folder);
  assert.equal(result.status, 0, result.output);
  assert.match(result.output, /All 3 commits/);
});

for (const [name, author, committer] of [
  ["a private author", "someone@example.com", noReply],
  ["a private committer", noReply, "someone@example.com"],
  ["a look-alike domain", "someone@users.noreply.github.com.example.com", noReply],
  ["a look-alike name", "someone+noreply@anthropic.com", noReply],
  ["GitHub's own address as author", "noreply@github.com", noReply],
]) {
  test(`${name} fails, even in an older commit`, () => {
    const folder = repository();
    commit(folder, author, committer);
    commit(folder, noReply);
    const result = checkEmails(folder);
    assert.equal(result.status, 1);
    assert.doesNotMatch(result.output, /example\.com/);
  });
}

test("a private address in a commit message fails and is not printed", () => {
  for (const message of [
    "Fix\n\nCo-authored-by: Someone <someone@example.com>",
    "Fix\n\nCo-authored-by: Bot <noreply@anthropic.com>\nReported by someone@example.com.",
    "Fix\n\nCo-authored-by: Someone <someone@users.noreply.github.com.example.com>",
  ]) {
    const folder = repository();
    commit(folder, noReply, noReply, message);
    commit(folder, noReply);
    const result = checkEmails(folder);
    assert.equal(result.status, 1, message);
    assert.match(result.output, /message/);
    assert.doesNotMatch(result.output, /example\.com/);
  }
});

test("no-reply co-authors, versions and icon names in a message pass", () => {
  const folder = repository();
  commit(
    folder,
    noReply,
    noReply,
    `Use pnpm@10.34.10, @types/node.js and 128x128@2x.png\n\nCo-authored-by: Someone <${noReply}>\nCo-authored-by: Claude <noreply@anthropic.com>`,
  );
  const result = checkEmails(folder);
  assert.equal(result.status, 0, result.output);
});

test("a partial history fails instead of passing unread", () => {
  const folder = repository();
  commit(folder, "someone@example.com");
  commit(folder, noReply);
  const copy = join(temporaryFolder(), "copy");
  assert.equal(run("git", ["clone", "--quiet", "--depth=1", `file://${folder}`, copy]).status, 0);
  assert.equal(checkEmails(copy).status, 1);
});

test("the usual ways to write an em dash are found", () => {
  const code = "2014";
  const forms = {
    "typed.ts": `const a = "one ${String.fromCodePoint(0x2014)} two";`,
    "escape.ts": `const a = "one\\u${code}two";`,
    "before-a-hex-letter.ts": `const a = "one\\u${code}and two";`,
    "escape.toml": `title = "one \\U0000${code} two"`,
    "escape.rs": `let a = "one \\u{${code}} two";`,
    "entity.html": "one &" + "mdash; two",
    "number.html": "one &#" + "8212; two",
    "hexadecimal.html": `one &#x${code}; two`,
    "style.css": `a::after { content: "\\${code}"; }`,
  };
  for (const [name, text] of Object.entries(forms)) {
    const folder = repository();
    writeFileSync(join(folder, name), `first line\n${text}\n`);
    const result = checkText(folder);
    assert.equal(result.status, 1, name);
    assert.match(result.output, new RegExp(`${name}:2`));
  }
});

test("ordinary dashes, years and explained uses pass", () => {
  const folder = repository();
  const dash = String.fromCodePoint(0x2014);
  writeFileSync(
    join(folder, "a.rs"),
    `// well-known since 2014, 1-2\n// em-dash-ok: separates words\nlet a = '${dash}';\nlet b = '${dash}'; // em-dash-ok: same\n`,
  );
  const result = checkText(folder);
  assert.equal(result.status, 0, result.output);
});

// Put together here so that this file does not contain a secret itself.
const secret = ["ghp", "x7Kq2mVb9TzR4nLw8YcJ5dHs1FgP6eAu3BiC"].join("_");

test("a secret is found in a new file and in old history", () => {
  const folder = repository();
  writeFileSync(join(folder, "a.txt"), "nothing here\n");
  assert.equal(checkSecrets(folder).status, 0);

  writeFileSync(join(folder, "a.txt"), `token = "${secret}"\n`);
  const uncommitted = checkSecrets(folder);
  assert.equal(uncommitted.status, 1, uncommitted.output);
  assert.ok(!uncommitted.output.includes(secret));

  run("git", ["add", "a.txt"], { cwd: folder });
  commit(folder, noReply);
  writeFileSync(join(folder, "a.txt"), "nothing here\n");
  run("git", ["add", "a.txt"], { cwd: folder });
  commit(folder, noReply);
  const history = checkSecrets(folder);
  assert.equal(history.status, 1, history.output);
});

test("a secret that a merge commit added is found after it was deleted", () => {
  const folder = repository();
  const git = (...args) => assert.equal(run("git", args, { cwd: folder }).status, 0, args[0]);
  commit(folder, noReply);
  git("switch", "--quiet", "--create", "side");
  commit(folder, noReply, noReply, "on the side");
  git("switch", "--quiet", "-");
  git("merge", "--quiet", "--no-ff", "--no-commit", "side");
  write(folder, { "a.txt": `token = "${secret}"\n` });
  git("add", "a.txt");
  commit(folder, noReply);
  git("rev-parse", "--verify", "--quiet", "HEAD^2");
  git("rm", "--quiet", "a.txt");
  commit(folder, noReply);
  const result = checkSecrets(folder);
  assert.equal(result.status, 1, result.output);
  assert.match(result.output, /leaks found/);
});

for (const name of ["art/a.svg", "art/B.SVG", ".gitleaks.toml"]) {
  test(`a secret in ${name} is found, which the default rules skip`, () => {
    const folder = repository();
    const git = (...args) => assert.equal(run("git", args, { cwd: folder }).status, 0, args[0]);
    commit(folder, noReply);
    write(folder, { [name]: `<!-- token = "${secret}" -->\n` });
    const uncommitted = checkSecrets(folder);
    assert.equal(uncommitted.status, 1, uncommitted.output);
    assert.ok(!uncommitted.output.includes(secret));

    // Added and deleted on a side branch, which git log leaves out by default
    // when it is asked about one file.
    git("switch", "--quiet", "--create", "side");
    git("add", name);
    commit(folder, noReply);
    git("rm", "--quiet", name);
    commit(folder, noReply);
    git("switch", "--quiet", "-");
    commit(folder, noReply);
    git("merge", "--quiet", "--no-ff", "--message", "test", "side");
    const history = checkSecrets(folder);
    assert.equal(history.status, 1, history.output);
    assert.ok(!history.output.includes(secret));
  });
}

const manifest = (name, more = "") =>
  `[package]\nname = "${name}"\nversion = "1.0.0"\nedition = "2024"\n${more}`;

test("a GPL crate fails as a normal, build and test dependency", () => {
  const { output } = run("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"], {
    cwd: scripts,
  });
  const cargoDeny = join(dirname(output.trim()), ".local/bin/cargo-deny");
  for (const [license, status] of [["MIT", 0], ["GPL-3.0-or-later", 4]]) {
    for (const kind of ["dependencies", "build-dependencies", "dev-dependencies"]) {
      const folder = temporaryFolder();
      cpSync(join(scripts, "../deny.toml"), join(folder, "deny.toml"));
      write(folder, {
        "Cargo.toml": `${manifest("ours", "publish = false\n")}[${kind}]\ntheirs = { path = "theirs" }\n[workspace]\nexclude = ["theirs"]\n`,
        "src/lib.rs": "",
        "theirs/Cargo.toml": manifest("theirs", `license = "${license}"\n`),
        "theirs/src/lib.rs": "",
      });
      const result = run(cargoDeny, ["--offline", "check", "licenses"], { cwd: folder });
      assert.equal(result.status, status, `${license} in ${kind}: ${result.output}`);
    }
  }
});

test("a core crate may not depend on Tauri, not even through a plugin", () => {
  for (const [kind, dependency, status] of [
    ["dependencies", "plain", 0],
    ["dependencies", "tauri", 1],
    ["dependencies", "tauri-plugin-new", 1],
    ["dev-dependencies", "tauri-plugin-new", 1],
    ["build-dependencies", "tauri-build", 1],
    ["target.'cfg(windows)'.dependencies", "wry", 1],
  ]) {
    const folder = repository();
    const use = (name) => `${name} = { path = "../../other/${name}" }\n`;
    write(folder, {
      "Cargo.toml": `[workspace]\nresolver = "3"\nmembers = ["app", "crates/*", "other/*"]\n`,
      "app/Cargo.toml": manifest("app", `[dependencies]\ntauri = { path = "../other/tauri" }\n`),
      "app/src/lib.rs": "",
      "crates/core/Cargo.toml": manifest("core", `[${kind}]\n${use(dependency)}`),
      "crates/core/src/lib.rs": "",
      "other/tauri-plugin-new/Cargo.toml": manifest("tauri-plugin-new", `[dependencies]\n${use("tauri")}`),
      "other/tauri-plugin-new/src/lib.rs": "",
    });
    for (const name of ["plain", "tauri", "tauri-build", "wry"]) {
      write(folder, {
        [`other/${name}/Cargo.toml`]: manifest(name),
        [`other/${name}/src/lib.rs`]: "",
      });
    }
    assert.equal(run("cargo", ["generate-lockfile", "--offline"], { cwd: folder }).status, 0);
    const result = checkCoreCrates(folder);
    assert.equal(result.status, status, `${dependency} in ${kind}: ${result.output}`);
  }
});

function locked(slots, command) {
  const { SNECK_COMPILE_SLOT: _, ...env } = process.env;
  return spawn(join(scripts, "with-compile-lock.sh"), ["bash", "-c", command], {
    env: { ...env, SNECK_COMPILE_LOCK_DIR: slots },
    stdio: "ignore",
  });
}

const ended = (child) =>
  child.exitCode ?? child.signalCode ?? new Promise((done) => child.on("exit", done));

async function until(condition, message) {
  for (let i = 0; i < 100; i += 1) {
    if (condition()) return;
    await wait(100);
  }
  assert.fail(message);
}

test("at most two locked commands run at once, and all finish", async () => {
  const slots = temporaryFolder();
  const marks = temporaryFolder();
  const command = `touch ${marks}/$$; ls ${marks} | wc -l >> ${slots}/seen; sleep 0.4; rm ${marks}/$$`;
  const children = Array.from({ length: 6 }, () => locked(slots, command));
  assert.deepEqual(await Promise.all(children.map(ended)), [0, 0, 0, 0, 0, 0]);
  const seen = run("cat", [join(slots, "seen")]).output.trim().split("\n").map(Number);
  assert.equal(seen.length, 6);
  assert.equal(Math.max(...seen), 2);
});

test("a killed command frees its slot, but not while its compiler still runs", async () => {
  const slots = temporaryFolder();
  const marks = temporaryFolder();
  // Each holder starts a child, as cargo starts rustc.
  const holders = [1, 2].map((n) =>
    locked(slots, `sleep 30 & echo $! > ${marks}/child${n}; touch ${marks}/ready${n}; wait`),
  );
  await until(() => readdirSync(marks).filter((f) => f.startsWith("ready")).length === 2, "start");
  const waiting = locked(slots, `touch ${marks}/ran`);

  holders.forEach((holder) => holder.kill("SIGKILL"));
  await Promise.all(holders.map(ended));
  await wait(1500);
  assert.ok(!readdirSync(marks).includes("ran"), "ran while both compilers were still running");

  const child = Number(run("cat", [join(marks, "child1")]).output);
  process.kill(child, "SIGKILL");
  assert.equal(await ended(waiting), 0);
  assert.ok(readdirSync(marks).includes("ran"));
  process.kill(Number(run("cat", [join(marks, "child2")]).output), "SIGKILL");
});

test("a nested call uses the slot it already has", async () => {
  const slots = temporaryFolder();
  const nested = `${join(scripts, "with-compile-lock.sh")} true && sleep 0.3 && ${join(scripts, "with-compile-lock.sh")} true`;
  const children = [locked(slots, nested), locked(slots, nested)];
  assert.deepEqual(await Promise.all(children.map(ended)), [0, 0]);
});

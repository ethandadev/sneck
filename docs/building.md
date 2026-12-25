# Building and checking

Sneck runs on macOS (Apple silicon) and Windows 11 (x64). Linux is only used to build and test it.

## Set up Linux

Ubuntu 24.04, with rustup, Go 1.21 or later, Node (version in `.node-version`) and pnpm (version in `package.json`).

```
scripts/setup-linux.sh          # system libraries, needs apt
rustup toolchain install        # the version in rust-toolchain.toml
scripts/install-check-tools.sh  # gitleaks, actionlint and cargo-deny, into .local/bin
pnpm install --frozen-lockfile
```

## Check a branch

```
scripts/check.sh
```

It runs every step, then lists the ones that failed. CI runs the same file on every push. All worktrees of a clone share the tools and the compile slots in the main worktree's `.local` folder.

Run any other cargo build, check, test or clippy like this, so that at most two run at once:

```
scripts/with-compile-lock.sh cargo test -p sneck-search
```

Do not start the app that way. It would keep a slot until you quit it.

Every commit needs a GitHub no-reply address as author and committer, and its message may not contain any other address, for example in a `Co-authored-by` line. Commits and merges made on github.com have GitHub itself as committer, which is accepted. The first commit in this repository is the only exception.

All TypeScript in `apps/desktop/ui` and in each folder of `packages` is type-checked, and every `*.test.ts(x)` and `*.spec.ts(x)` file there is run. TypeScript anywhere else is not covered until it has its own `tsconfig.json` and `typecheck` script in a folder listed in `pnpm-workspace.yaml`.

## Before a release

Every operation that is due has to be ready. This test fails and lists the ones that are missing, here for milestone 1:

```
SNECK_MILESTONE=1 scripts/with-compile-lock.sh cargo test -p sneck-actions --test registry -- --ignored
```

The milestones are 1, 2a, 2b and 2c, and each one includes those before it. `scripts/check.sh` leaves this test out, because it fails until the milestone is done.

## Run the app

```
pnpm tauri dev                               # loads the interface from Vite
pnpm tauri build --debug --no-bundle         # target/debug/sneck, everything included
```

The same commands are meant for macOS and Windows, where CI runs the second one. Windows needs the Visual Studio C++ build tools, Perl and NASM on the PATH, because the encrypted database builds OpenSSL from source there. Without NASM the build still works, but encryption is several times slower. Set `OPENSSL_RUST_USE_NASM=1`, as CI does, to make it stop instead. macOS uses Apple's own encryption library and needs only the Xcode command line tools.

## Can Linux check the macOS and Windows code?

**Yes for types and lints. No for linking and running.** Tested on 2026-12-23 with Rust 1.97.0 on Ubuntu 24.04.

`rustup target add aarch64-apple-darwin x86_64-pc-windows-msvc` followed by plain `cargo check --target` gives:

| Crates | macOS | Windows |
|---|---|---|
| contracts, search, ranking, settings, policy, calc, ai, platform, actions | passes | passes |
| storage | fails: SQLCipher is C and needs Apple's headers | fails: OpenSSL needs Microsoft's build tools |
| desktop | fails: the same, plus a small Objective-C file | fails: the same |

The failures are all in C code. A type check never links, so `scripts/check-native-types.sh` gives those build steps an empty stand-in for the C compiler, and OpenSSL's Linux headers for the version number. With that, clippy passes for the whole workspace on both systems, Tauri included. A deliberate type mistake in macOS-only and Windows-only code was reported on Linux with the right file and line, while the normal Linux build did not notice either.

What it cannot show, so CI on real macOS and Windows machines still has to:

- whether the C code compiles, and whether the program links
- whether a system function exists on the user's version, or does what we expect
- anything about running: tests, permissions, focus, windows

`scripts/check.sh` includes this step. The first run takes under a minute after the Linux build and adds about 1 GB to `target`. Later runs take seconds.

## CI

| Workflow | Runs | Does |
|---|---|---|
| `checks.yml` | every push | `scripts/check.sh` on Linux. On main it also starts `native.yml` |
| `native.yml` | main, and branches that change the app shell, any crate, the extension host or builder, the install and release scripts, `spikes`, or dependencies | clippy, tests, licenses of the npm packages for that system, an unsigned debug build and the test app's own check on macOS arm64 and Windows x64 |
| `release.yml` | started by hand, or by a version tag | See below |
| `visit.yml` | only from `release.yml`, with the option `visit` | Builds and checks the test app for the visit in milestone 0, see `docs/manual-checks/milestone-0.md` |

Only the jobs of `release.yml` that publish may write to the repository, and none uses secrets. Pull requests from forks are not built.

Every job builds with the Node version in `.node-version`. The app ships another one, see below, so once the extension packages have code (task 0.5), CI also has to run their tests on that exact version. `node scripts/release/fetch-node.mjs linux-x64` prints a folder with it.

Known security advisories are not part of `check.sh`, because a new one would fail every open branch at once. Look them up with `.local/bin/cargo-deny check advisories`.

## Make a release

Once, before the first release: on GitHub open Settings of the repository, scroll to Releases and select Enable release immutability. The files and the tag of a published release can then no longer be changed. It applies only to releases made afterward, and does not stop anyone who can write to the repository from publishing a new one.

1. Raise `version` under `[workspace.package]` in `Cargo.toml`, run any cargo command so that `Cargo.lock` follows, and push to main.
2. Wait until `checks.yml` is green.
3. Start `release.yml` on main, or push the tag `v` followed by that version.

It builds both packages without restoring a cache, signs the Mac app without a certificate to prove that the install script can sign it, and starts both packages. Then it stores GitHub's record of who built them, called an attestation, checks it with `gh`, and publishes a prerelease with `SHA256SUMS`. Only the last job can write, and it runs none of the built code. Started on another branch, it stops before publishing. `docs/install.md` covers the other side.

A release holds:

| File | Contents |
|---|---|
| `sneck-VERSION-macos-arm64.tar.gz` | `Sneck.app` with Node in `Contents/Helpers`. The rights it is signed with are in the install script, not here |
| `sneck-VERSION-windows-x64.zip` | `sneck.exe`, `node.exe` and `licenses` |
| `SHA256SUMS` | The checksums of both |

`scripts/tests` covers the scripts for packaging, installing, updating and going back with stand-ins for Apple's tools and a local server. On Linux the PowerShell tests need `pwsh` on the PATH, or its location in `SNECK_TEST_PWSH`, and are skipped without it.

### Who can publish

Everyone who can write to this repository: the owner, the collaborators, and each app, token or deploy key that was given write access. A program that signs in as the owner counts as the owner. There are two ways, and the install scripts accept both:

- starting `release.yml` on main
- pushing a tag that starts with `v`. It can point at any commit, also one that was never on main, and GitHub then runs the `release.yml` of that commit

The scripts ask for GitHub's record of one of these two, so they refuse for example a release made by hand, or one that another workflow or another branch built.

**Optional, for the owner: a rule for tags.** It is worth it once somebody else, or a program, can write to the repository. GitHub offers it for free in public repositories.

1. On GitHub open Settings of the repository, then Rulesets under Code, planning, and automation, and then Rulesets again.
2. Choose New ruleset, then New tag ruleset. Name it, and set the enforcement status to Active.
3. Add Repository admin to the bypass list.
4. Under Target tags add a target by pattern: `v*`.
5. Select Restrict creations, Restrict updates and Restrict deletions, then Create.

Then only the owner can create such a tag, and not even the workflow can. So publish by pushing the tag. Started by hand on main, the workflow would build everything and then fail in the last step. This is what GitHub's description says, and nobody has tried it here yet.

The rule does not cover the main branch. Somebody who can push there can still change the code that you release next, unless main gets a rule of its own.

## The Node that ships with Sneck

Extension processes use only the Node inside the app, never one from the PATH. `scripts/release/node-runtime.json` pins version 26.15.1 and the checksum of each file. They were compared on 2026-12-23 with `SHASUMS256.txt` from nodejs.org, whose signature was checked with GnuPG against the release keys that the Node project lists. Do the same for a new version.

| System | Program | Compressed |
|---|---|---|
| macOS arm64 | 147.7 MB | 44.9 MB |
| Windows x64 | 100.5 MB | 38.8 MB |

| System | Where it is, seen from the main program |
|---|---|
| macOS | `../Helpers/node` |
| Windows | `node.exe` in the same folder |

On Windows it keeps the signature of the OpenJS Foundation. On a Mac the install script signs it again, because the original signature lets any debugger attach and lets variables such as `DYLD_INSERT_LIBRARIES` load code into it. Two rights remain: compiling JavaScript while it runs, and loading native modules that others signed. The script starts this Node and compiles something with it before it replaces an installed copy.

## App identity

The identifier is `sneck.launcher` and stays that way. macOS ties permissions and keychain access to it, both systems name the data folders after it, and Windows uses it as the app ID of notifications. It claims no internet domain that we do not own and contains no personal name.

Two more values are fixed for the same reason:

| Value | Used for |
|---|---|
| `sneck.launcher.node` | The identifier of the Node inside the Mac app |
| `7edcf83a-caa6-4e5b-9c36-ed31d9be9f2a` | The class that Windows starts when a notification is clicked. The Start menu shortcut names it. The code that shows notifications still has to register it under `HKCU\Software\Classes\CLSID` and implement it |

The install scripts depend on two options of the program: `--version` prints the version without opening a window, and `--quit` closes the running copy. Starting Sneck a second time shows the copy that already runs.

An update starts the new version for real, and puts the old one back if the new one does not stay open for a few seconds. By then the new version may already have upgraded the database, which the old one refuses to open. So before storage ships, the old version has to say so and offer the backup made before the upgrade.

`apps/desktop/src-tauri/Info.plist` holds the texts macOS shows when it asks for a permission. macOS has no such text for Accessibility and Screen Recording, so Sneck has to explain those two itself.

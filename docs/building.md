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

## Look at the interface without the app

```
pnpm --filter @sneck/ui dev                       # then open /samples.html, sample data only
pnpm --filter @sneck/ui exec playwright install chromium
pnpm --filter @sneck/ui test:browser              # Chromium, about 10 minutes
```

A fake launcher that speaks the real messages stands behind the pages. The tests take a picture of every state into `apps/desktop/ui/node_modules/.shots`, or into the folder in `SNECK_SHOTS`. `scripts/check.sh` does not run them. CI does, in `interface.yml`, with Chromium on Linux and WebKit on macOS, and keeps the pictures for 14 days.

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
| `native.yml` | main, and branches that change the app shell, any crate, the extension host or builder, or dependencies | clippy, tests, licenses of the npm packages for that system and an unsigned debug build on macOS arm64 and Windows x64 |

Both have read-only access to the repository and use no secrets. Pull requests from forks are not built.

Every job uses the Node version in `.node-version`. The app will ship Node 26, so once the extension packages have code (task 0.5), CI also has to run their tests on that exact version.

Known security advisories are not part of `check.sh`, because a new one would fail every open branch at once. Look them up with `.local/bin/cargo-deny check advisories`.

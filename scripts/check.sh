#!/usr/bin/env bash
# Runs everything a branch must pass on Linux. CI runs this same file.
# Every step runs even if an earlier one failed, and the end lists the failures.
#
# Set up once with scripts/setup-linux.sh and scripts/install-check-tools.sh.
set -uo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "$root" || exit 1

# Vitest accepts a leftover test.only and writes missing snapshots unless it
# thinks it runs in CI.
export CI=true

lock=scripts/with-compile-lock.sh
passed=()
failed=()

step() {
  local name=$1
  shift
  printf '\n== %s\n' "$name"
  if "$@"; then
    passed+=("$name")
  else
    failed+=("$name")
  fi
}

step "Commit addresses" scripts/check-commit-emails.sh
step "Secrets" scripts/check-secrets.sh
step "Text" node scripts/check-text.mjs
step "Workflow files" "$local_dir/bin/actionlint" -shellcheck= -pyflakes=
step "The checks themselves" node --test --test-reporter=dot 'scripts/tests/*.test.mjs'

step "npm packages" pnpm install --frozen-lockfile
step "npm licenses" node scripts/check-npm-licenses.mjs
step "TypeScript types" pnpm -r typecheck
step "TypeScript tests" pnpm -r test
step "Interface build" pnpm --filter @sneck/ui build

step "Rust format" cargo fmt --all --check
step "Rust licenses and sources" "$local_dir/bin/cargo-deny" --locked check bans licenses sources
step "Core crates without Tauri" scripts/check-core-crates.sh
step "Rust lints" "$lock" cargo clippy --locked --workspace --all-targets -- -D warnings
step "Rust tests" "$lock" cargo test --locked --workspace
step "macOS and Windows types" scripts/check-native-types.sh

printf '\n%s passed' "${#passed[@]}"
if [ "${#failed[@]}" -gt 0 ]; then
  printf ', %s failed:\n' "${#failed[@]}"
  printf '  %s\n' "${failed[@]}"
  exit 1
fi
printf ', none failed\n'

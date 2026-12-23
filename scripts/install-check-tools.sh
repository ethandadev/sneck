#!/usr/bin/env bash
# Installs the free command-line tools that scripts/check.sh needs into .local/bin.
# Each one is built from source at a pinned version. Go checks modules against its
# public checksum database, and cargo checks crates against the registry index.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
bin=$local_dir/bin
mkdir -p "$bin"

cargo_deny=0.22.3
gitleaks=v8.30.1
actionlint=v1.7.12

go_tool() {
  local name=$1 module=$2 version=$3
  if go version -m "$bin/$name" 2>/dev/null | grep -qE "^\s*mod\s\S+\s$version\s"; then
    echo "$name $version is already installed"
  else
    GOBIN=$bin go install "$module@$version"
    echo "$name $version installed"
  fi
}

go_tool gitleaks github.com/zricethezav/gitleaks/v8 "$gitleaks"
go_tool actionlint github.com/rhysd/actionlint/cmd/actionlint "$actionlint"

if [ "$("$bin/cargo-deny" --version 2>/dev/null)" = "cargo-deny $cargo_deny" ]; then
  echo "cargo-deny $cargo_deny is already installed"
else
  "$root/scripts/with-compile-lock.sh" \
    cargo install cargo-deny --version "=$cargo_deny" --locked --root "$local_dir"
fi

#!/usr/bin/env bash
# Fails if a crate in crates/ depends on Tauri, directly or through another crate
# such as a Tauri plugin. It looks at every system, feature, build script and test.
# Usage: scripts/check-core-crates.sh [folder of another workspace]
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "${1:-$root}"

checked=0
failed=0
for manifest in crates/*/Cargo.toml; do
  crate=$(dirname "$manifest")
  tree=$(cargo tree --locked --manifest-path "$manifest" --target all \
    --all-features --prefix none --format '{p}')
  found=$(awk '$1 ~ /^(tauri|tauri-build|tauri-utils|tao|wry)$/ { print $1 }' <<<"$tree" | sort -u)
  if [ -n "$found" ]; then
    echo "$crate depends on ${found//$'\n'/, }. Only apps/desktop/src-tauri may." >&2
    failed=1
  fi
  checked=$((checked + 1))
done

if [ "$failed" -eq 0 ]; then
  echo "None of the $checked core crates depends on Tauri."
fi
exit "$failed"

#!/usr/bin/env bash
# Runs one command while holding one of two compile slots, and waits if both are
# taken. Usage: scripts/with-compile-lock.sh cargo test -p sneck-search
#
# The slots are kernel file locks, so there is nothing to clean up. The command
# replaces this script and keeps the lock open, as do the compilers it starts,
# so a slot is freed when the last of them has ended, even after kill -9. For the
# same reason, do not start a program that keeps running this way.
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: $0 command [argument ...]" >&2
  exit 64
fi

# A nested call already has a slot. Taking a second one could deadlock.
if [ -n "${SNECK_COMPILE_SLOT:-}" ]; then
  exec "$@"
fi

if ! command -v flock >/dev/null; then
  echo "with-compile-lock: flock is missing. On Linux, install util-linux." >&2
  exit 69
fi

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
slots=${SNECK_COMPILE_LOCK_DIR:-$local_dir/compile-slots}
mkdir -p "$slots"

told=no
while true; do
  for slot in 1 2; do
    exec {fd}>>"$slots/$slot"
    if flock --nonblock "$fd"; then
      export SNECK_COMPILE_SLOT=$slot
      exec "$@"
    fi
    exec {fd}>&-
  done
  if [ "$told" = no ]; then
    echo "with-compile-lock: two builds are running, waiting for a slot" >&2
    told=yes
  fi
  sleep 1
done

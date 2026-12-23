#!/usr/bin/env bash
# Stands in for the macOS and Windows C compiler and archiver when
# check-native-types.sh runs. A type check never links, so the C objects may be
# empty. Preprocessing is real, because build scripts read versions from it.
set -euo pipefail

for arg in "$@"; do
  if [ "$arg" = "-E" ]; then
    exec cc "$@"
  fi
done

while [ "$#" -gt 0 ]; do
  case $1 in
    -o) : >"$2" && shift ;;
    -Fo*) : >"${1#-Fo}" ;;
    -out:*) : >"${1#-out:}" ;;
  esac
  shift
done

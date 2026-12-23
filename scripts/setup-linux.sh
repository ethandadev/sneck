#!/usr/bin/env bash
# Installs the system libraries that Tauri and SQLCipher need on Ubuntu 24.04.
# Linux is only used to build and test. Sneck itself ships for macOS and Windows.
set -euo pipefail

packages=(
  build-essential
  curl
  dbus-daemon # dbus-run-session, for the test that starts the app
  file
  libayatana-appindicator3-dev
  librsvg2-dev
  libssl-dev
  libwebkit2gtk-4.1-dev
  llvm # llvm-rc, for the Windows type check
  perl
  pkg-config
  valgrind
  xauth
  xvfb
)

as_root=()
if [ "$(id -u)" -ne 0 ]; then
  as_root=(sudo)
fi

"${as_root[@]}" apt-get update
"${as_root[@]}" env DEBIAN_FRONTEND=noninteractive \
  apt-get install --yes --no-install-recommends "${packages[@]}"

pkg-config --exists webkit2gtk-4.1 gtk+-3.0 ayatana-appindicator3-0.1
echo "webkit2gtk-4.1 $(pkg-config --modversion webkit2gtk-4.1)"

#!/usr/bin/env bash
# Runs clippy on the macOS and Windows code from Linux, with every warning an
# error. It proves that the Rust code type-checks for those systems. It does not
# compile their C code, link, or run anything, so CI still builds on both.
# See docs/building.md.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "$root"

mac=aarch64-apple-darwin
windows=x86_64-pc-windows-msvc
installed=$(rustup target list --installed)
for target in "$mac" "$windows"; do
  if ! grep -qx "$target" <<<"$installed"; then
    rustup target add "$target"
  fi
done

stub=$root/scripts/stub-compiler.sh
export CC_aarch64_apple_darwin=$stub AR_aarch64_apple_darwin=$stub
export CC_x86_64_pc_windows_msvc=$stub AR_x86_64_pc_windows_msvc=$stub

# Points the Windows build at the OpenSSL headers from libssl-dev, because
# building OpenSSL itself for Windows needs Microsoft's tools.
export X86_64_PC_WINDOWS_MSVC_OPENSSL_NO_VENDOR=1
export X86_64_PC_WINDOWS_MSVC_OPENSSL_INCLUDE_DIR=/usr/include
export X86_64_PC_WINDOWS_MSVC_OPENSSL_LIB_DIR=/usr/lib
export X86_64_PC_WINDOWS_MSVC_OPENSSL_LIBS=libcrypto
export X86_64_PC_WINDOWS_MSVC_OPENSSL_STATIC=0

failed=0
for target in "$mac" "$windows"; do
  "$root/scripts/with-compile-lock.sh" cargo clippy --locked --workspace \
    --all-targets --target "$target" -- -D warnings || failed=1
done
exit "$failed"

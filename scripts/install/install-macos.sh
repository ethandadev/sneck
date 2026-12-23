#!/bin/bash
# Installs or updates Sneck on a Mac with Apple silicon, or goes back to the
# version before.
#
#   bash install-macos.sh                    the newest release
#   bash install-macos.sh --version 0.2.0    one release
#   bash install-macos.sh --back             the previous version
#   bash install-macos.sh --identity NAME    sign with this certificate
#
# It downloads and checks a release, signs it with a certificate that is already
# on this Mac, and proves that it starts. Only then does it close Sneck and put
# the new copy in place. It never needs an administrator and never touches your
# data. The certificate, its name and your team id are not stored or sent, except
# that Apple sees them when it adds a timestamp or notarizes.
#
# This works with the bash 3.2 that macOS has. Everything is a function that the
# last line starts, so a script that arrived only in part does nothing, and the
# script may replace its own file.
set -euo pipefail

repository=ethandadev/sneck
release_list="https://api.github.com/repos/$repository/releases?per_page=100"
release_files="https://github.com/$repository/releases/download"
protocols='=https'
tools=/usr/bin:/bin:/usr/sbin:/sbin
identifier=sneck.launcher
notary_profile=sneck-notary
timestamp=--timestamp
applications=$HOME/Applications
seconds_to_close=20
seconds_to_appear=20
seconds_to_settle=4

say() {
  printf '%s\n' "$*"
}

stop() {
  printf '\n%s\n' "$@" >&2
  exit 1
}

usage() {
  sed -n '2,8s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"
}

# Runs a command, but ends it after a number of seconds.
within() {
  local limit=$(($1 * 5)) waited=0 process
  shift
  "$@" &
  process=$!
  while kill -0 "$process" 2>/dev/null; do
    if [ "$waited" -ge "$limit" ]; then
      kill "$process" 2>/dev/null || true
      wait "$process" 2>/dev/null || true
      return 124
    fi
    sleep 0.2
    waited=$((waited + 1))
  done
  wait "$process"
}

is_version() {
  [[ $1 =~ ^(0|[1-9][0-9]{0,5})\.(0|[1-9][0-9]{0,5})\.(0|[1-9][0-9]{0,5})$ ]]
}

# True if version $1 is higher than version $2.
is_newer() {
  local first second part
  IFS=. read -r -a first <<<"$1"
  IFS=. read -r -a second <<<"$2"
  for part in 0 1 2; do
    if [ "${first[part]}" -ne "${second[part]}" ]; then
      [ "${first[part]}" -gt "${second[part]}" ]
      return
    fi
  done
  return 1
}

check_mac() {
  local system
  [ "$(id -u)" -ne 0 ] ||
    stop "Run this without sudo. Sneck is installed for you alone and needs no administrator."
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] ||
    stop "Sneck needs a Mac with Apple silicon."
  system=$(sw_vers -productVersion)
  [ "${system%%.*}" -ge 26 ] ||
    stop "Sneck needs macOS 26 or later. This Mac has $system."
}

# When a process started, which tells two processes with the same number apart.
started() {
  ps -o lstart= -p "$1" 2>/dev/null || true
}

take_lock() {
  local holder
  if ! mkdir "$kept/lock" 2>/dev/null; then
    [ -s "$kept/lock/holder" ] || sleep 1
    holder=$(cat "$kept/lock/holder" 2>/dev/null || true)
    if [ -n "$holder" ] && [ "$(started "${holder%% *}")" = "${holder#* }" ]; then
      stop "Another installation is still running. Wait for it, then run this again."
    fi
    rm -rf "$kept/lock"
    mkdir "$kept/lock" 2>/dev/null ||
      stop "Another installation has just started. Wait for it, then run this again."
  fi
  trap 'rm -rf "$kept/work" "$kept/lock"' EXIT
  printf '%s %s\n' "$$" "$(started "$$")" >"$kept/lock/holder"
}

version_of() {
  if [ -e "$1" ]; then
    plutil -extract CFBundleShortVersionString raw -o - "$1/Contents/Info.plist" 2>/dev/null || true
  fi
}

# mv would move a folder into an existing one instead of failing.
rename() {
  if [ -e "$2" ] || [ -L "$2" ]; then
    return 1
  fi
  mv "$1" "$2"
}

# Finishes or undoes a replacement that stopped halfway, whatever the step was.
# Replacing is three renames: previous to aside, app to previous, new to app.
# Going back is: app to aside, previous to app, aside to previous.
repair() {
  if [ ! -e "$app" ] && [ -e "$previous" ]; then
    rename "$previous" "$app" || true
  fi
  if [ ! -e "$app" ] && [ -e "$aside" ]; then
    rename "$aside" "$app" || true
  fi
  if [ -e "$aside" ]; then
    if [ -e "$previous" ]; then
      rm -rf "$aside"
    else
      rename "$aside" "$previous"
    fi
  fi
}

# Prints the process ids of everything that runs from the installed app.
running() {
  ps -xww -o pid=,args= |
    FOLDER="$app/Contents/" awk '{
      process = $1
      sub(/^[ \t]*[0-9]+[ \t]/, "")
      if (index($0, ENVIRON["FOLDER"]) == 1) print process
    }'
}

close_sneck() {
  local waited=0
  if [ -z "$(running)" ]; then
    return
  fi
  say "Closing Sneck."
  within 30 "$app/Contents/MacOS/sneck" --quit >/dev/null 2>&1 || true
  while [ -n "$(running)" ]; do
    if [ "$waited" -ge $((seconds_to_close * 5)) ]; then
      stop "Sneck, or something it started, is still running, so it was not replaced." \
        "Choose Quit from its menu bar icon, then run this again."
    fi
    sleep 0.2
    waited=$((waited + 1))
  done
}

# Starts the installed app. True if it is still running after a few seconds.
start_sneck() {
  local waited=0
  open "$app" || return 1
  while [ -z "$(running)" ]; do
    if [ "$waited" -ge $((seconds_to_appear * 5)) ]; then
      return 1
    fi
    sleep 0.2
    waited=$((waited + 1))
  done
  sleep "$seconds_to_settle"
  [ -n "$(running)" ]
}

# Proves that a copy can run here, before it replaces anything.
try_copy() {
  local copy=$1 version=$2 printed
  printed=$(within 60 "$copy/Contents/MacOS/sneck" --version 2>/dev/null) || true
  [ "$printed" = "$version" ] ||
    stop "Sneck $version does not start on this Mac. Nothing was changed."
  # A loop that gets compiled and a WebAssembly module, because both need the
  # memory rights that the signature grants.
  printed=$(within 60 "$copy/Contents/Helpers/node" --eval '
    let sum = 0;
    for (let i = 0; i < 1e6; i += 1) sum += i % 7;
    new WebAssembly.Module(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));
    console.log(sum);
  ' 2>/dev/null) || true
  [ "$printed" = 2999997 ] ||
    stop "The Node that Sneck $version brings does not start on this Mac. Nothing was changed."
}

fetch() {
  curl --proto "$protocols" --tlsv1.2 --fail --silent --show-error --location \
    --connect-timeout 20 --speed-limit 1000 --speed-time 60 --retry 2 \
    --output "$2" "$1"
}

newest_release() {
  local version newest=''
  fetch "$release_list" "$work/releases.json" ||
    stop "The list of releases could not be downloaded. Nothing was changed. Try again later."
  while IFS= read -r version; do
    if is_version "$version" && { [ -z "$newest" ] || is_newer "$version" "$newest"; }; then
      newest=$version
    fi
  done < <(grep -oE '"tag_name": *"v[0-9.]+"' "$work/releases.json" | sed -E 's/.*"v([0-9.]+)"/\1/')
  [ -n "$newest" ] || stop "There is no release yet. Nothing was changed."
  printf '%s\n' "$newest"
}

download() {
  local version=$1 name=sneck-$1-macos-arm64.tar.gz expected actual
  say "Downloading Sneck $version."
  fetch "$release_files/v$version/SHA256SUMS" "$work/SHA256SUMS" ||
    stop "Sneck $version could not be downloaded. Nothing was changed." \
      "Check that this release exists and that you are online, then run this again."
  expected=$(awk -v name="$name" '$2 == name || $2 == "*" name { print $1 }' "$work/SHA256SUMS")
  [[ $expected =~ ^[0-9a-f]{64}$ ]] ||
    stop "Release $version has no checksum for $name. Nothing was changed."
  fetch "$release_files/v$version/$name" "$work/$name" ||
    stop "The download stopped before it was complete. Nothing was changed. Run this again."
  actual=$(shasum -a 256 <"$work/$name")
  [ "${actual%% *}" = "$expected" ] ||
    stop "The download does not match its checksum, so it was thrown away. Nothing was changed."
  check_origin "$work/$name"
  mkdir "$work/new"
  tar -xzf "$work/$name" -C "$work/new" || stop "The download could not be unpacked. Nothing was changed."
  if [ ! -x "$work/new/Sneck.app/Contents/MacOS/sneck" ] ||
    [ ! -x "$work/new/Sneck.app/Contents/Helpers/node" ] ||
    [ "$(version_of "$work/new/Sneck.app")" != "$version" ]; then
    stop "The download is not Sneck $version. Nothing was changed."
  fi
}

# The checksum proves that the download is complete. Who built it is proved by
# GitHub's attestation, and only GitHub's own tool can check that.
check_origin() {
  if [ -z "$github_tool" ] || ! "$github_tool" auth status >/dev/null 2>&1; then
    say "The checksum is right. To also check who built it, install GitHub's gh tool and sign in."
    return
  fi
  "$github_tool" attestation verify "$1" --repo "$repository" \
    --signer-workflow "$repository/.github/workflows/release.yml" >"$work/attestation.txt" 2>&1 ||
    stop "GitHub does not confirm that its workflow built this download. Nothing was changed." \
      "$(cat "$work/attestation.txt")"
  say "The checksum is right, and GitHub confirms that the release workflow built it."
}

# Prints "fingerprint name" for each valid signing certificate whose name, or
# fingerprint, starts with $1.
certificates() {
  security find-identity -v -p codesigning |
    sed -n -E 's/^ *[0-9]+\) ([0-9A-F]{40}) "(.*)"$/\1 \2/p' |
    WANTED=$1 awk 'index(substr($0, 42), ENVIRON["WANTED"]) == 1 || index($0, ENVIRON["WANTED"]) == 1'
}

# The name of the certificate that signed an app, or nothing.
signer_of() {
  { codesign --display --verbose=2 "$1" 2>&1 || true; } |
    awk '/^Authority=/ && !found { print substr($0, 11); found = 1 }'
}

choose_certificate() {
  local found='' signer=''
  if [ -n "$wanted_identity" ]; then
    found=$(certificates "$wanted_identity")
    [ -n "$found" ] || stop "No valid signing certificate on this Mac matches that. Nothing was changed."
  else
    # The certificate that signed the installed copy comes first, because
    # another one would make macOS ask for every permission again.
    if [ -e "$app" ]; then
      signer=$(signer_of "$app")
    fi
    if [ -n "$signer" ]; then
      found=$(certificates "$signer")
    fi
    [ -n "$found" ] || found=$(certificates "Developer ID Application: ")
    [ -n "$found" ] || found=$(certificates "Apple Development: ")
    [ -n "$found" ] || stop "This Mac has no certificate to sign Sneck with. Nothing was changed." \
      "A free one is enough:" \
      "  1. Install Xcode from the App Store and open it once." \
      "  2. In Xcode, choose Settings, then Accounts, and add your Apple account." \
      "  3. Select the account, choose Manage Certificates, then + and Apple Development." \
      "  4. Run this again."
  fi
  if [ "$(cut -c 42- <<<"$found" | sort -u | wc -l)" -gt 1 ]; then
    stop "This Mac has more than one certificate that fits. Nothing was changed." \
      "$(cut -c 42- <<<"$found" | sort -u)" \
      "Run this again and add --identity with the full name of one of them, in quotes."
  fi
  found=$(head -n 1 <<<"$found")
  certificate=${found%% *}
  certificate_name=${found#* }

  if [ -z "$wanted_identity" ] && [ -n "$signer" ] &&
    [[ $certificate_name != "Developer ID Application: "* ]] &&
    [ -n "$(certificates "Developer ID Application: ")" ]; then
    say "Sneck stays with the certificate it was signed with before. This Mac also has a" \
      "Developer ID. To move to it, add: --identity \"Developer ID Application\""
  fi
}

is_developer_id() {
  [[ $certificate_name == "Developer ID Application: "* ]]
}

check_notary() {
  if is_developer_id && ! xcrun notarytool history --keychain-profile "$notary_profile" >/dev/null 2>&1; then
    stop "This Mac has a Developer ID, but Apple's notary service is not set up. Nothing was changed." \
      "Save your sign-in for it once. It stays in your keychain:" \
      "  xcrun notarytool store-credentials $notary_profile" \
      "Then run this again. To use a free certificate instead, add: --identity \"Apple Development\""
  fi
}

# True for programs and libraries. Their first four bytes say so.
is_code() {
  case $(head -c 4 "$1" | od -An -tx1 | tr -d ' \n') in
    cffaedfe | cafebabe) return 0 ;;
  esac
  return 1
}

# Prints every program and library inside an app except its main program, the
# most deeply nested first.
nested_code() {
  find "$1/Contents" -type f ! -path "$1/Contents/MacOS/sneck" | while IFS= read -r file; do
    if is_code "$file"; then printf '%s\n' "$file"; fi
  done | awk -F/ '{ print NF "\t" $0 }' | sort -rn | cut -f 2-
}

sign_file() {
  local file=$1 name=$2 rights=$3
  if [ -f "$rights" ]; then
    codesign --force --sign "$certificate" "$timestamp" --options runtime \
      --identifier "$name" --entitlements "$rights" "$file"
  else
    codesign --force --sign "$certificate" "$timestamp" --options runtime \
      --identifier "$name" "$file"
  fi
}

# Signs from the inside out: each nested program first, then the app around it.
sign_app() {
  local new=$1 rights=$2 file name
  xattr -cr "$new"
  while IFS= read -r file; do
    name=$(basename "$file")
    sign_file "$file" "$identifier.$name" "$rights/$name.entitlements" || return 1
  done < <(nested_code "$new")
  sign_file "$new" "$identifier" "$rights/sneck.entitlements" || return 1
  codesign --verify --deep --strict "$new"
}

notarize() {
  say "Sending Sneck to Apple's notary service. This can take a few minutes."
  ditto -c -k --keepParent "$1" "$work/notarize.zip"
  xcrun notarytool submit "$work/notarize.zip" --keychain-profile "$notary_profile" --wait \
    >"$work/notary.txt" 2>&1 || true
  grep -q 'status: Accepted' "$work/notary.txt" ||
    stop "Apple did not notarize this copy. Nothing was changed." "$(cat "$work/notary.txt")"
  xcrun stapler staple "$1" >/dev/null ||
    stop "Apple's ticket could not be attached to this copy. Nothing was changed. Run this again."
}

# True if macOS takes $1 for the same app as the installed one. It compares the
# rule that macOS stores next to each permission and keychain item.
is_same_app() {
  local rule
  rule=$(codesign --display --requirements - "$app" 2>/dev/null | sed -n 's/^#* *designated => //p')
  [ -n "$rule" ] && codesign --verify -R="$rule" "$1" 2>/dev/null
}

prepare_signature() {
  local new=$work/new/Sneck.app
  say "Signing it on this Mac. If macOS asks to use your signing key, choose Always Allow."
  sign_app "$new" "$work/new/signing" ||
    stop "Sneck could not be signed. Nothing was changed. The lines above say why."
  if is_developer_id; then
    notarize "$new"
  fi
  if [ -e "$app" ] && [ -z "$wanted_identity" ] && [ -n "$(signer_of "$app")" ] && ! is_same_app "$new"; then
    stop "Your certificate is not the one that signed the installed copy. Nothing was changed." \
      "macOS would treat the new copy as another app and ask for every permission again," \
      "and for your login password before it can read its key in the keychain." \
      "To go on anyway, add: --identity \"$certificate_name\""
  fi
}

explain_refusal() {
  repair
  if [ -e "$app" ] && [ "$was_running" = yes ]; then
    start_sneck || true
  fi
  stop "macOS did not let this script replace Sneck. Nothing was changed." \
    "Open System Settings, then Privacy & Security, then App Management, and allow" \
    "the app you run this in, for example Terminal. Then run this again."
}

# If a rename is refused, the installed version must be the same as before.
# For an update repair does that. Going back has to undo its own steps.
move_in() {
  if [ -e "$previous" ]; then
    rename "$previous" "$aside" || return 1
  fi
  if [ -e "$app" ]; then
    rename "$app" "$previous" || return 1
  fi
  rename "$1" "$app"
}

move_back() {
  rename "$app" "$aside" || return 1
  if ! rename "$previous" "$app"; then
    rename "$aside" "$app"
    return 1
  fi
  if ! rename "$aside" "$previous"; then
    rename "$app" "$previous" && rename "$aside" "$app"
    return 1
  fi
}

# Stopping the script here must not leave the Mac without the app.
swap() {
  trap '' INT TERM HUP
  "$@" || explain_refusal
  trap - INT TERM HUP
}

remember_if_running() {
  was_running=no
  if [ -n "$(running)" ]; then
    was_running=yes
  fi
}

update() {
  local installed version
  installed=$(version_of "$app")
  version=$wanted_version
  if [ -z "$version" ]; then
    version=$(newest_release)
    if [ -n "$installed" ] && is_newer "$installed" "$version"; then
      say "Sneck $installed is installed, and the newest release is $version. Nothing to do."
      return
    fi
  fi
  if [ "$installed" = "$version" ] && [ -z "$wanted_identity" ]; then
    say "Sneck $version is already installed. Nothing to do."
    return
  fi

  choose_certificate
  check_notary
  download "$version"
  prepare_signature
  try_copy "$work/new/Sneck.app" "$version"

  remember_if_running
  close_sneck
  swap move_in "$work/new/Sneck.app"
  if start_sneck; then
    rm -rf "$aside"
    say "Sneck $version is installed and running."
    if [ -n "$installed" ]; then
      say "Version $installed was kept. To go back to it, run this again with --back."
    fi
    return
  fi

  close_sneck
  rename "$app" "$work/failed"
  repair
  if [ -z "$installed" ]; then
    stop "Sneck $version did not stay open, so it was removed again."
  fi
  start_sneck || true
  stop "Sneck $version did not stay open, so version $installed was put back."
}

go_back() {
  local installed older
  [ -e "$previous" ] || stop "There is no previous version to go back to. Nothing was changed."
  installed=$(version_of "$app")
  older=$(version_of "$previous")
  codesign --verify --deep --strict "$previous" 2>/dev/null ||
    stop "The previous version is damaged. Nothing was changed."
  try_copy "$previous" "$older"
  close_sneck_and_swap
  if start_sneck; then
    say "Sneck $older is running again. Version $installed was kept, and --back returns to it."
    say "If $installed changed how your data is stored, $older says so and leaves it alone."
    return
  fi
  close_sneck_and_swap
  start_sneck || true
  stop "Sneck $older did not stay open, so version $installed was put back."
}

close_sneck_and_swap() {
  remember_if_running
  close_sneck
  swap move_back
}

main() {
  local back=no
  wanted_version=
  wanted_identity=
  while [ "$#" -gt 0 ]; do
    case $1 in
      --back) back=yes ;;
      --version | --identity)
        [ -n "${2:-}" ] || stop "$1 needs a value."
        if [ "$1" = --version ]; then
          wanted_version=${2#v}
          is_version "$wanted_version" || stop "A version looks like 0.2.0."
        else
          wanted_identity=$2
        fi
        shift
        ;;
      --help)
        usage
        return
        ;;
      *) stop "Unknown option: $1" "Use --help to see the options." ;;
    esac
    shift
  done

  github_tool=$(command -v gh || true)
  PATH=$tools
  export PATH
  check_mac

  app=$applications/Sneck.app
  # Hidden, and next to the app so that every move is a rename on the same disk.
  # The previous version has no .app ending, so macOS never opens it by mistake.
  kept=$applications/.sneck
  previous=$kept/previous
  aside=$kept/aside
  work=$kept/work
  mkdir -p "$kept"
  take_lock
  repair
  rm -rf "$work"
  mkdir "$work"

  if [ "$back" = yes ]; then
    go_back
  else
    update
  fi
}

# Sourcing this file defines the functions without running them, for the tests.
if [ "${BASH_SOURCE[0]:-$0}" = "$0" ]; then
  main "$@"
  exit
fi

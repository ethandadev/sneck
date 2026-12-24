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
# It can be stopped at any point. The next run finishes or undoes what is left.
#
# This works with the bash 3.2 that macOS has. Everything is a function that the
# last line starts, so a script that arrived only in part does nothing, and the
# script may replace its own file.
set -euo pipefail

repository=ethandadev/sneck
release_list="https://api.github.com/repos/$repository/releases?per_page=100"
release_files="https://github.com/$repository/releases/download"
build_records="https://api.github.com/repos/$repository/attestations"
release_workflow="https://github.com/$repository/.github/workflows/release.yml"
protocols='=https'
tools=/usr/bin:/bin:/usr/sbin:/sbin
github_folders=/opt/homebrew/bin:/usr/local/bin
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

# Prints an empty line, then each argument on a line of its own.
stop() {
  printf '%s\n' "" "$@" >&2
  exit 1
}

usage() {
  sed -n '2,8s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"
}

# Ctrl+C also reaches the program that this script waits for. If that program ends
# normally all the same, bash goes on as if nobody had pressed anything.
end_on_interrupt() {
  trap 'exit 130' INT
}

# Runs a command, but ends it after a number of seconds. Bash hides Ctrl+C from a
# command in the background, so this also ends it when Ctrl+C ends this.
within() (
  limit=$(($1 * 5))
  waited=0
  shift
  "$@" &
  process=$!
  trap 'kill "$process" 2>/dev/null || true' EXIT
  end_on_interrupt
  while kill -0 "$process" 2>/dev/null; do
    if [ "$waited" -ge "$limit" ]; then
      exit 124
    fi
    sleep 0.2
    waited=$((waited + 1))
  done
  wait "$process"
)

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

# Prints a process number and when that process started, such as
# 812-Wed-Dec-23-09-30-00-2026, or nothing if there is no such process. Without
# the fixed language and time zone, two runs could see different times.
started() {
  LC_ALL=C TZ=UTC0 ps -o lstart= -p "$1" 2>/dev/null |
    awk -v process="$1" 'NF { gsub(/[^A-Za-z0-9]+/, "-"); print process "-" $0 }' || true
}

# Each run works in a folder of its own, which is named after the run. A folder
# whose run is gone was left by one that was killed. Two runs never both go on:
# the one that made its folder later sees the other. If they start at the same
# moment, both may stop.
take_turn() {
  local mine folder run
  mine=$(started "$$")
  [ -n "$mine" ] || stop "The ps tool does not work here, and this script needs it. Nothing was changed."
  work=$kept/work-$mine
  trap 'rm -rf "$work"' EXIT
  mkdir "$work"
  for folder in "$kept"/work-*; do
    run=${folder#"$kept"/work-}
    if [ "$run" = "$mine" ]; then
      continue
    fi
    if [ "$(started "${run%%-*}")" = "$run" ]; then
      stop "Another installation is still running, or has just started. Wait for it, then run this again."
    fi
    rm -rf "$folder" || true
  done
}

# Prints the version of a copy, or nothing if there is none.
version_of() {
  local version
  version=$(plutil -extract CFBundleShortVersionString raw -o - "$1/Contents/Info.plist" 2>/dev/null) || true
  if is_version "$version"; then
    printf '%s\n' "$version"
  fi
}

# mv would move a folder into an existing one instead of failing.
rename() {
  if [ -e "$2" ] || [ -L "$2" ]; then
    return 1
  fi
  mv "$1" "$2"
}

# Puts a copy in place with three renames: previous to aside, app to previous,
# the new copy to app. Going back is the same, with aside as the new copy.
#
# The mark is written while there is no app, and removed when the new copy was
# seen to stay open. So a mark next to an app always means that nobody has seen
# this app stay open yet.
move_in() {
  local kind=$1 new=$2
  if [ -e "$previous" ]; then
    rename "$previous" "$aside" || return 1
  fi
  if [ -e "$app" ]; then
    rename "$app" "$previous" || return 1
  fi
  printf '%s\n' "$kind" >"$unconfirmed" || return 1
  rename "$new" "$app"
}

# Undoes the renames of a replacement that did not reach the last one, and those
# of one that did after its app was taken away.
repair() {
  if [ ! -e "$app" ]; then
    rm -f "$unconfirmed" || return 1
    if [ -e "$previous" ]; then
      rename "$previous" "$app" || return 1
    fi
  fi
  if [ -e "$aside" ] && [ ! -e "$previous" ]; then
    rename "$aside" "$previous" || return 1
  fi
  # Only a copy that was replaced for good is left, or one that is still needed
  # in case the new copy does not stay open.
  if [ ! -e "$unconfirmed" ]; then
    rm -rf "$aside" || true
  fi
}

# Moves the installed copy to $1 and puts the one before it in its place.
take_out() {
  rename "$app" "$1" && repair
}

confirm() {
  rm -f "$unconfirmed"
  rm -rf "$aside" || true
}

# Runs a step that Ctrl+C must not cut in half.
uninterrupted() {
  local result=0
  trap '' INT TERM HUP
  "$@" || result=$?
  trap - TERM HUP
  end_on_interrupt
  return "$result"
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

# The copy $1 passes the request on, by default the installed one. Any copy can.
# If anything had to be closed, was_running says so to stop_refused.
close_sneck() {
  local waited=0 copy=${1:-$app}
  if [ -z "$(running)" ]; then
    return
  fi
  was_running=yes
  say "Closing Sneck."
  within 30 "$copy/Contents/MacOS/sneck" --quit >/dev/null 2>&1 || true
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
  local waited=0 version
  version=$(version_of "$app")
  say "Starting Sneck${version:+ $version}. This takes a few seconds."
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

# True if a copy runs here: it says that it is version $2, and its Node compiles
# a loop and a WebAssembly module, which need the memory rights it is signed with.
can_run() {
  local copy=$1 version=$2 printed
  printed=$(within 60 "$copy/Contents/MacOS/sneck" --version 2>/dev/null) || true
  [ -n "$version" ] && [ "$printed" = "$version" ] || return 1
  printed=$(within 60 "$copy/Contents/Helpers/node" --eval '
    let sum = 0;
    for (let i = 0; i < 1e6; i += 1) sum += i % 7;
    new WebAssembly.Module(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));
    console.log(sum);
  ' 2>/dev/null) || true
  [ "$printed" = 2999997 ]
}

# True if an installed copy is complete, unchanged since it was signed, and runs.
is_whole() {
  codesign --verify --deep --strict "$1" 2>/dev/null && can_run "$1" "$(version_of "$1")"
}

# --disable must come first. It ignores a .curlrc, which may turn off the check of
# the certificate. The status of the answer goes to a file, 000 if there was none.
# A server may ask for a pause before a retry, and an hour of silence is too long.
fetch() {
  curl --disable --proto "$protocols" --tlsv1.2 --fail --silent --show-error --location \
    --connect-timeout 20 --speed-limit 1000 --speed-time 60 --retry 2 --retry-max-time 60 \
    --write-out '%{http_code}' --output "$2" "$1" >"$work/status" &&
    [ "$(cat "$work/status")" = 200 ]
}

# What to do when the last download failed. A status below 400 means that no answer
# came, or only a part of it. $1 is "limited" for GitHub's public interface, which
# counts the questions. A network that blocks an address often answers 403 as well.
try_again() {
  local status
  status=$(cat "$work/status")
  if [ "${status:-0}" -lt 400 ]; then
    echo "Check that you are online, then run this again."
  elif [ "$1" = limited ] && [[ $status = 403 || $status = 429 ]]; then
    echo "GitHub answers 60 such questions an hour for each internet address, and yours may have" \
      "used them up. Wait an hour, then run this again. If that does not help, your network may" \
      "block GitHub."
  elif [ "$status" = 403 ]; then
    echo "The answer was error 403. Your network may block that address. Run this again later, or" \
      "use another network."
  else
    echo "The answer was error $status. Run this again later."
  fi
}

newest_release() {
  local version newest=''
  fetch "$release_list" "$work/releases.json" ||
    stop "The list of releases could not be downloaded. Nothing was changed." "$(try_again limited)"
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
  find_build_record "$version" "$expected"
  fetch "$release_files/v$version/$name" "$work/$name" ||
    stop "The download stopped before it was complete. Nothing was changed. Run this again."
  actual=$(shasum -a 256 <"$work/$name")
  [ "${actual%% *}" = "$expected" ] ||
    stop "The download does not match its checksum, so it was thrown away. Nothing was changed."
  say "The download is complete. GitHub's records say that the release workflow of $repository built it."
  confirm_with_gh "$work/$name"
  mkdir "$work/new"
  tar -xzf "$work/$name" -C "$work/new" || stop "The download could not be unpacked. Nothing was changed."
  if [ ! -x "$work/new/Sneck.app/Contents/MacOS/sneck" ] ||
    [ ! -x "$work/new/Sneck.app/Contents/Helpers/node" ] ||
    [ "$(version_of "$work/new/Sneck.app")" != "$version" ]; then
    stop "The download is not Sneck $version. Nothing was changed."
  fi
}

# Unpacks a record from GitHub, which is stored in the Snappy format. That is a
# length, then pieces. Each piece is new text, or repeats a part of the text so far:
# https://github.com/google/snappy/blob/main/format_description.txt
unpack_record() {
  od -An -v -tu1 "$1" | LC_ALL=C awk '
    { for (i = 1; i <= NF; i++) byte[count++] = $i }
    function number(bytes,    value, i) {
      for (i = 0; i < bytes; i++) value += byte[at++] * 256 ^ i
      return value
    }
    END {
      at = size = 0
      scale = 1
      do { total += byte[at] % 128 * scale; scale *= 128 } while (byte[at++] >= 128)
      while (at < count) {
        kind = byte[at] % 4
        rest = int(byte[at++] / 4)
        if (kind == 0) {
          if (rest >= 60) rest = number(rest - 59)
          if (rest >= count - at) exit 1
          for (; rest >= 0; rest--) text[size++] = byte[at++]
        } else {
          if (kind == 1) back = int(rest / 8) * 256 + byte[at++]
          else back = number(kind == 2 ? 2 : 4)
          if (back < 1 || back > size) exit 1
          for (left = (kind == 1 ? rest % 8 + 4 : rest + 1); left > 0; left--) {
            text[size] = text[size - back]
            size++
          }
        }
      }
      if (size != total || at != count) exit 1
      for (i = 0; i < size; i++) printf "%c", text[i] + 0
    }'
}

# Decodes a value of the record in $work/record.json.
record_value() {
  sed -n -E "s|.*\"$1\": *\"([A-Za-z0-9+/=]+)\".*|\1|p" "$work/record.json" | base64 --decode
}

# True if that record says that workflow $2 built a file with the SHA-256 $1. Its
# certificate holds a byte 86, the length of the workflow's address, the address.
record_names() {
  record_value payload >"$work/statement" || return 1
  record_value rawBytes >"$work/certificate" || return 1
  grep -qF "\"sha256\":\"$1\"" "$work/statement" &&
    LC_ALL=C grep -qaF "$(printf '\x86%b%s' "\\x$(printf %x "${#2}")" "$2")" "$work/certificate"
}

# The checksum comes from the same place as the download. Whoever can replace one
# can replace the other, so it proves only that the download is complete.
#
# GitHub also keeps records, called attestations, of which workflow built which
# file. This looks for one that says that the release workflow, started on main or
# by the tag of version $1, built a file with the SHA-256 $2. It trusts what GitHub
# answers. Only gh checks the signature of the record.
find_build_record() {
  local version=$1 digest=$2 address signer
  if ! fetch "$build_records/sha256:$digest?predicate_type=provenance" "$work/records.json"; then
    # GitHub answers 404 for a repository without any record.
    [ "$(cat "$work/status")" = 404 ] ||
      stop "GitHub could not be asked who built Sneck $version. Nothing was changed." "$(try_again limited)"
    : >"$work/records.json"
  fi
  while IFS= read -r address; do
    fetch "$address" "$work/record.sn" ||
      stop "GitHub's record of who built Sneck $version did not arrive. Nothing was changed." "$(try_again unlimited)"
    unpack_record "$work/record.sn" >"$work/record.json" ||
      stop "GitHub's record of who built Sneck $version cannot be read. Nothing was changed." \
        "Download this script again, in case GitHub changed the format. Then run it again."
    for signer in "$release_workflow@refs/heads/main" "$release_workflow@refs/tags/v$version"; do
      if record_names "$digest" "$signer"; then
        release_signer=$signer
        return
      fi
    done
  done < <(sed 's/\\u0026/\&/g' "$work/records.json" | grep -oE '"bundle_url": *"http[^"\]+"' | cut -d '"' -f 4)
  stop "GitHub has no record that the release workflow of $repository built this download." \
    "Do not use it. Nothing was changed."
}

# GitHub's own tool also checks the signature of the record, without signing in.
confirm_with_gh() {
  if [ -z "$github_tool" ]; then
    return
  fi
  within 300 "$github_tool" attestation trusted-root --hostname github.com --verify-only >"$work/gh.txt" 2>&1 ||
    stop "The signature of that record could not be checked, because gh did not get the keys for that." \
      "Nothing was changed. Check that you are online and that gh is up to date, then run this again." \
      "$(cat "$work/gh.txt")"
  within 300 "$github_tool" attestation verify "$1" --hostname github.com --repo "$repository" \
    --cert-identity "$release_signer" --bundle "$work/record.json" >"$work/gh.txt" 2>&1 ||
    stop "gh does not confirm that record. Do not use this download. Nothing was changed." \
      "$(cat "$work/gh.txt")"
  say "GitHub's gh tool confirmed the signature of that record."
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

# Prints a list of rights in the form that codesign reads.
rights() {
  printf '%s\n' '<?xml version="1.0" encoding="UTF-8"?>' \
    '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">' \
    '<plist version="1.0">' '<dict>'
  printf '\t<key>%s</key>\n\t<true/>\n' "$@"
  printf '%s\n' '</dict>' '</plist>'
}

sign_file() {
  local file=$1 name=$2 rights=${3:-}
  if [ -n "$rights" ]; then
    codesign --force --sign "$certificate" "$timestamp" --options runtime \
      --identifier "$name" --entitlements "$rights" "$file"
  else
    codesign --force --sign "$certificate" "$timestamp" --options runtime \
      --identifier "$name" "$file"
  fi
}

# Signs from the inside out: each nested program first, then the app around it.
# The rights are written here and never taken from the download. Sneck may control
# other apps after you allow it. Its Node may compile JavaScript while it runs and
# load modules that others signed.
sign_app() {
  local new=$1 file name
  rights com.apple.security.automation.apple-events >"$work/sneck.entitlements"
  rights com.apple.security.cs.allow-jit com.apple.security.cs.disable-library-validation \
    >"$work/node.entitlements"
  xattr -cr "$new"
  while IFS= read -r file; do
    name=$identifier.$(basename "$file")
    if [ "$file" = "$new/Contents/Helpers/node" ]; then
      sign_file "$file" "$name" "$work/node.entitlements" || return 1
    else
      sign_file "$file" "$name" || return 1
    fi
  done < <(nested_code "$new")
  sign_file "$new" "$identifier" "$work/sneck.entitlements" || return 1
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
  sign_app "$new" ||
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

# Ends the script after macOS refused to move a copy, which $1 describes. The next
# run goes on from where this one stopped. Until then, a copy that was closed for
# this is opened again, if it is still there. A mark next to it means that it is a
# new one that has just failed to stay open.
stop_refused() {
  local state='' version
  version=$(version_of "$app")
  if [ -e "$app" ]; then
    state=" Sneck${version:+ $version} is still there."
    if [ "$was_running" = yes ] && [ ! -e "$unconfirmed" ]; then
      start_sneck || true
    fi
  elif [ -e "$previous" ]; then
    state=" Sneck cannot be opened until you run this again, which puts the one from before back."
  fi
  stop "$1$state" \
    "Open System Settings, then Privacy & Security, then App Management, and allow" \
    "the app you run this in, for example Terminal. Then run this again."
}

move_in_or_repair() {
  move_in "$@" || {
    repair || true
    return 1
  }
}

# Closes Sneck and puts another copy in place. Nothing changes if macOS refuses,
# unless it also refuses to put everything back. Then the next run does that.
replace() {
  close_sneck
  uninterrupted move_in_or_repair "$@" ||
    stop_refused "macOS did not let this script put the new copy in place."
}

# After a new copy did not stay open. A copy that was just installed is thrown
# away. After going back, the two copies change places again.
put_back() {
  local failed installed place=$work/failed
  failed=$(version_of "$app")
  if [ "$(cat "$unconfirmed" 2>/dev/null)" = back ]; then
    place=$aside
  fi
  close_sneck
  uninterrupted take_out "$place" ||
    stop_refused "Sneck $failed did not stay open, and macOS did not let this script undo the change."
  installed=$(version_of "$app")
  [ -n "$installed" ] || stop "Sneck $failed did not stay open, so it was removed again."
  if start_sneck; then
    stop "Sneck $failed did not stay open, so version $installed was put back." \
      "If $failed changed how your data is stored, $installed says so and leaves it alone."
  fi
  stop "Sneck $failed did not stay open, so version $installed was put back. That one did not stay open either."
}

# If the run before was stopped while it waited, nobody knows whether the new
# copy works. Find out first, because an update would keep it as the previous one.
finish_last_run() {
  say "The last run was stopped before it had seen Sneck stay open."
  start_sneck || put_back
  confirm
}

update() {
  local installed version newest='' result
  installed=$(version_of "$app")
  version=$wanted_version
  if [ -z "$version" ]; then
    newest=$(newest_release)
    version=$newest
  fi
  result="Sneck $version is already installed."
  if [ -n "$newest" ] && [ -n "$installed" ] && is_newer "$installed" "$newest"; then
    result="Sneck $installed is installed, and the newest release is $newest."
    version=$installed
  fi
  if [ "$installed" = "$version" ] && [ -z "$wanted_identity" ]; then
    if is_whole "$app"; then
      if [ -z "$(running)" ] && ! start_sneck; then
        stop "Sneck $version is installed, but it does not stay open." \
          "To go back to the version before, if there is one, run this again with --back."
      fi
      say "$result Nothing to do."
      return
    fi
    say "The installed copy of Sneck $version is damaged, so it is installed again."
  fi

  choose_certificate
  check_notary
  download "$version"
  prepare_signature
  can_run "$work/new/Sneck.app" "$version" ||
    stop "Sneck $version, or the Node in it, does not start on this Mac. Nothing was changed."

  # A damaged copy must not push out the previous one, which may be the last that
  # works.
  if [ -e "$app" ] && ! is_whole "$app"; then
    close_sneck "$work/new/Sneck.app"
    uninterrupted take_out "$work/damaged" ||
      stop_refused "macOS did not let this script replace the damaged copy."
    installed=$(version_of "$app")
  fi
  replace update "$work/new/Sneck.app"
  start_sneck || put_back
  confirm
  say "Sneck $version is installed and running."
  if [ -n "$installed" ]; then
    say "Version $installed was kept. To go back to it, run this again with --back."
  fi
}

go_back() {
  local installed older
  [ -e "$previous" ] || stop "There is no previous version to go back to. Nothing was changed."
  installed=$(version_of "$app")
  older=$(version_of "$previous")
  is_whole "$previous" ||
    stop "The previous version is damaged or does not start on this Mac. Nothing was changed."
  replace back "$aside"
  start_sneck || put_back
  confirm
  say "Sneck $older is running again. Version $installed was kept, and --back returns to it."
  say "If $installed changed how your data is stored, $older says so and leaves it alone."
}

# Runs when this script ends in any way but a kill.
clean_up() {
  rm -rf "$work"
  if [ -e "$unconfirmed" ]; then
    say
    say "This stopped before it had seen Sneck stay open. Run it again to finish."
  fi
}

main() {
  local back=no
  end_on_interrupt
  wanted_version=
  wanted_identity=
  was_running=no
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

  # Homebrew's folder is on the PATH of a terminal, but not of an app.
  github_tool=$(PATH=$PATH:$github_folders; command -v gh) || true
  PATH=$tools
  export PATH
  check_mac

  app=$applications/Sneck.app
  # Hidden, and next to the app so that every move is a rename on the same disk.
  # The previous version has no .app ending, so macOS never opens it by mistake.
  kept=$applications/.sneck
  previous=$kept/previous
  aside=$kept/aside
  unconfirmed=$kept/unconfirmed
  mkdir -p "$kept"
  take_turn
  trap clean_up EXIT
  uninterrupted repair ||
    stop "A replacement that was interrupted could not be repaired. Close Sneck, then run this again."
  if [ -e "$unconfirmed" ]; then
    finish_last_run
  fi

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

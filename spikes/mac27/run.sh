#!/bin/bash
# Finds out why no web page is visible on GitHub's Mac with macOS 27. Every
# experiment changes one thing, and gets its own pictures, its own answers and its
# own part of the log of WebKit. README.md says which experiment tells what apart.
#
# Usage: run.sh pages|product|glass FOLDER
# It is for a machine that nobody sits at: it changes settings of the system.
set -uo pipefail

part=${1:?usage: run.sh pages|product|glass FOLDER}
mkdir -p "${2:?usage: run.sh pages|product|glass FOLDER}"
out=$(cd "$2" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
page=$here/page.html

# Two switches of WebKit. Without them the number of cores decides whether the
# graphics process draws the pages. (The debug name of that setting,
# WebKitDebugUseGPUProcessForDOMRenderingEnabled, is not read by WebKit 7624 and
# 7625, and changed nothing in the first run.)
drawing='-WebKit2GPUProcessForDOMRendering'
layers='-WebKit2UseRemoteLayerTreeDrawingArea'

now() { date '+%Y-%m-%d %H:%M:%S'; }

# Runs one program for some seconds and takes a picture of the whole screen. The
# picture is taken here too, so that a program that hangs still leaves one.
try() { # name, seconds, program and arguments. The picture comes after $shot seconds.
  local name=$1 seconds=$2 pid waited=${shot:-6}
  shift 2
  echo "$(now) $name"
  printf '%s\t%s\n' "$(now)" "$name" >>"$out/$part-times.tsv"
  "$@" >"$out/$name.txt" 2>&1 &
  pid=$!
  sleep "$waited"
  screencapture -x "$out/$name-screen.png"
  while [ "$waited" -lt "$seconds" ] && kill -0 "$pid" 2>/dev/null; do
    sleep 1
    waited=$((waited + 1))
  done
  kill -9 "$pid" 2>/dev/null
  wait "$pid" 2>/dev/null
  echo "  ended after $waited s"
  sleep 1
}

probe() { # name, further arguments
  local name=$1
  shift
  try "$name" 20 "$program" -name "$name" -out "$out" -page "$page" "$@"
}

start_log() {
  # The file belongs to this user, only the reading needs more rights.
  # shellcheck disable=SC2024
  sudo log stream --level info --style compact --predicate \
    'subsystem BEGINSWITH "com.apple.WebKit" OR process BEGINSWITH "com.apple.WebKit" OR eventMessage CONTAINS "IOSurface" OR eventMessage CONTAINS "com.apple.WebKit" OR (sender == "Sandbox" AND eventMessage CONTAINS "WebKit")' \
    >"$out/$part-log-all.txt" 2>&1 &
  log=$!
  sleep 3
}

end_log() {
  sleep 2
  sudo kill "$log"
  printf '%s\t%s\n' "$(now)" "end" >>"$out/$part-times.tsv"
  python3 -I "$here/split.py" "$out/$part-log-all.txt" "$out/$part-times.tsv" "$out"
  gzip "$out/$part-log-all.txt"
}

describe() {
  sw_vers
  sysctl hw.model hw.physicalcpu hw.physicalcpu_max hw.ncpu hw.memsize kern.hv_vmm_present machdep.cpu.brand_string
  csrutil status
  defaults read /System/Library/Frameworks/WebKit.framework/Resources/Info CFBundleVersion
  system_profiler -detailLevel mini SPDisplaysDataType
  xcodebuild -version
  xcrun --sdk macosx --show-sdk-version
  echo "The rule for the page process, as it lies on this Mac:"
  local rules
  for rules in /System/Library/Frameworks/WebKit.framework/Versions/A/Resources/com.apple.WebProcess.sb \
    /System/Library/Frameworks/WebKit.framework/Versions/A/Resources/com.apple.WebKit.WebContent.sb; do
    [ -f "$rules" ] || continue
    ls -l "$rules"
    grep -n -A8 'webcontent_gpu_sandbox_extensions_blocking' "$rules" | head -80
    grep -n 'IOSurfaceRoot' "$rules"
    cp "$rules" "$out/"
  done
  ls -l /System/Library/Frameworks/WebKit.framework/Versions/A/Resources/*.sb
}

# Holds the graphics process of WebKit still while it starts, as a slow start does
# that people report from real Macs, and lets it go on later.
stall() { # name of the experiment
  local pid='' tries=0
  while [ -z "$pid" ] && [ "$tries" -lt 500 ]; do
    pid=$(pgrep -n -f 'com.apple.WebKit.GPU$')
    tries=$((tries + 1))
    sleep 0.01
  done
  kill -STOP "$pid" && echo "$(now) stopped the graphics process $pid after $tries looks"
  sleep 8
  kill -CONT "$pid" && echo "$(now) let $pid go on"
  sleep 10
  echo "$(now) the graphics processes now: $(pgrep -f 'com.apple.WebKit.GPU$' | tr '\n' ' ')"
  kill -KILL "$pid" && echo "$(now) ended $pid"
  sleep 4
  echo "$(now) the graphics processes now: $(pgrep -f 'com.apple.WebKit.GPU$' | tr '\n' ' ')"
}

pages() {
  describe >"$out/system.txt" 2>&1
  cat "$out/system.txt"

  swiftc -swift-version 5 -parse-as-library -O "$here/plain.swift" -o "$work/plain" || exit 1
  program=$work/probe
  if ! swiftc -swift-version 5 -parse-as-library -O "$here/probe.swift" -o "$program"; then
    echo "::warning::The larger program did not build, so the smallest one does its work"
    program=$work/plain
  fi
  vtool -show-build "$program"

  start_log

  # 1. Can this machine show any web page?
  shot=12 try plain-swift 12 "$work/plain" -page "$page"
  probe usual
  # "open" can wait forever for the first start of an app, so it has to be guarded.
  shot=25 try safari 25 open -a Safari "$page"
  killall -9 Safari

  # 2. The two switches, one at a time.
  probe switch-drawing-on "$drawing" YES
  probe switch-drawing-off "$drawing" NO
  probe switch-layers-on "$layers" YES
  probe switch-layers-off "$layers" NO
  probe switch-both-on "$drawing" YES "$layers" YES
  probe switch-by-the-program -register YES
  probe switch-by-the-feature -feature YES

  # 3. The same program with only the number of cores changed.
  sudo DevToolsSecurity -enable
  sudo security authorizationdb write system.privilege.taskport allow
  local cores
  for cores in as-is four four-drawing-off; do
    export CORES=${cores%-drawing-off}
    local more=()
    [ "$cores" = four-drawing-off ] && more=("$drawing" NO)
    try "cores-$cores" 60 lldb --batch \
      -o "command script import '$here/four_cores.py'" \
      -o "breakpoint set --name sysctlbyname --skip-prologue false" \
      -o "breakpoint command add --python-function four_cores.answer 1" \
      -o run -- "$program" -name "cores-$cores" -out "$out" -page "$page" -times 9 \
      ${more[@]+"${more[@]}"}
    pkill -9 debugserver
    pkill -9 -f "$program"
  done
  unset CORES

  # 4. The window: without decorations and high, clear, and with the setting that
  # the test app hands to WebKit. Each time as usual, and once with all of them
  # and the two switches.
  probe window-bare -bare YES
  probe window-clear -clear YES
  probe window-look -look YES
  probe window-all -bare YES -clear YES -look YES
  probe window-all-switched -bare YES -clear YES -look YES "$drawing" YES "$layers" YES

  # 5. The SDK that the program names.
  local usual=$program
  vtool -set-build-version macos 11.0 26.0 -replace -output "$work/older" "$usual" &&
    codesign --force --sign - "$work/older" && vtool -show-build "$work/older" &&
    program=$work/older && probe sdk-26
  program=$usual

  # 6. What real Macs do when the graphics process starts too slowly.
  if [ "${STALL:-yes}" = yes ]; then
    pkill -9 -f 'com.apple.WebKit.GPU$'
    (stall >"$out/stall-steps.txt" 2>&1) &
    try stall 40 "$program" -name stall -out "$out" -page "$page" \
      "$drawing" YES "$layers" YES -times 5_15_24
    cat "$out/stall-steps.txt"
  fi

  end_log
}

product() {
  local app=$root/target/debug/bundle/macos/Sneck.app
  vtool -show-build "$app/Contents/MacOS/sneck"
  start_log
  try product-usual 9 "$app/Contents/MacOS/sneck"
  try product-switched 9 "$app/Contents/MacOS/sneck" "$drawing" YES "$layers" YES
  try product-opened 9 open -W -n "$app"
  killall -9 sneck
  try product-opened-switched 9 open -W -n "$app" --args "$drawing" YES "$layers" YES
  killall -9 sneck
  end_log
}

# The test app of spikes/glass with the two switches on for every program, which is
# also how Safari gets them.
glass() {
  local app="$root/spikes/glass/target/release/bundle/macos/Sneck Glass.app/Contents/MacOS/sneck-glass"
  defaults write com.apple.universalaccess reduceTransparency -bool false
  defaults write com.apple.universalaccess reduceMotion -bool false
  killall universalaccessd
  sleep 3
  defaults write -g "${drawing#-}" -bool true
  defaults write -g "${layers#-}" -bool true
  start_log
  shot=25 try safari-switched 25 open -a Safari "$page"
  killall -9 Safari
  local set
  for set in settle look around timing measure; do
    try "glass-$set" 540 "$app" --out "$out/glass" --set "$set"
  done
  end_log
}

"$part"

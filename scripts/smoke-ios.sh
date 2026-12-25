#!/usr/bin/env bash
# Starts the example on a new simulator and checks that it draws the persona and moves it.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p smoke

app=com.mikevocalz.gaussianexpo.example
read -r runtime type < <(xcrun simctl list runtimes iOS --json | python3 -c '
import json, sys
runtimes = [r for r in json.load(sys.stdin)["runtimes"] if r["isAvailable"]]
newest = max(runtimes, key=lambda r: [int(part) for part in r["version"].split(".")])
phones = [t for t in newest["supportedDeviceTypes"] if t["productFamily"] == "iPhone"]
print(newest["identifier"], phones[-1]["identifier"])
')
echo "using $type with $runtime"
device=$(xcrun simctl create smoke "$type" "$runtime")

finish() {
  local status=$?
  xcrun simctl spawn "$device" log show --last 5m --style compact \
    --predicate 'process == "GaussianExpoExample"' >smoke/ios.log 2>&1 || true
  if [[ $status != 0 ]]; then
    grep -iE 'error|fault|exception|javascript|metal|wgpu' smoke/ios.log | tail -60 || true
    find ~/Library/Logs/DiagnosticReports -name 'GaussianExpoExample*' -exec head -c 6000 {} \; || true
  fi
  xcrun simctl delete "$device"
}
trap finish EXIT

xcrun simctl bootstatus "$device" -b
xcrun simctl install "$device" example/ios/build/Build/Products/Release-iphonesimulator/GaussianExpoExample.app
pid=$(xcrun simctl launch "$device" "$app" | awk '{ print $NF }')
for _ in $(seq 45); do
  sleep 4
  # Simulator apps are processes of the Mac.
  kill -0 "$pid" 2>/dev/null || { echo "the app crashed" >&2 && exit 1; }
  xcrun simctl io "$device" screenshot smoke/ios.png
  python3 scripts/check-screenshot.py smoke/ios.png || continue
  # Only the worklet on the UI thread moves the persona.
  sleep 2
  xcrun simctl io "$device" screenshot smoke/ios-later.png
  if python3 scripts/check-screenshot.py smoke/ios.png smoke/ios-later.png; then exit 0; fi
done
echo "the persona did not appear and move" >&2
exit 1

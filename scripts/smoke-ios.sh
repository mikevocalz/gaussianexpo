#!/usr/bin/env bash
# Starts the example on a new simulator and checks that it draws the persona and moves it.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p smoke

app=com.mikevocalz.gaussianexpo.example
runtime=$(xcrun simctl list runtimes iOS --json | python3 -c 'import json,sys; print([r for r in json.load(sys.stdin)["runtimes"] if r["isAvailable"]][-1]["identifier"])')
type=$(xcrun simctl list devicetypes --json | python3 -c 'import json,sys; print([t for t in json.load(sys.stdin)["devicetypes"] if t["name"].startswith("iPhone") and "Pro" in t["name"]][-1]["identifier"])')
device=$(xcrun simctl create smoke "$type" "$runtime")
trap 'xcrun simctl spawn "$device" log show --last 5m --predicate "process == \"GaussianExpoExample\"" >smoke/ios.log 2>&1 || true; xcrun simctl delete "$device"' EXIT

xcrun simctl bootstatus "$device" -b
xcrun simctl install "$device" example/ios/build/Build/Products/Release-iphonesimulator/GaussianExpoExample.app
xcrun simctl launch "$device" "$app"
for _ in $(seq 45); do
  sleep 4
  xcrun simctl io "$device" screenshot smoke/ios.png
  if python3 scripts/check-screenshot.py smoke/ios.png; then
    # Only the worklet on the UI thread moves the persona.
    sleep 2
    xcrun simctl io "$device" screenshot smoke/ios-later.png
    if python3 scripts/check-screenshot.py smoke/ios.png smoke/ios-later.png; then exit 0; fi
  fi
done
echo "the persona did not appear and move" >&2
exit 1

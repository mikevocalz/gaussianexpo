#!/usr/bin/env bash
# Starts the example on a new simulator and checks that it draws the persona and moves it.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p smoke

app=com.mikevocalz.gaussianexpo.example
reports="$HOME/Library/Logs/DiagnosticReports/GaussianExpoExample*.ips"
read -r runtime type < <(xcrun simctl list runtimes iOS --json | python3 -c '
import json, sys
runtimes = [r for r in json.load(sys.stdin)["runtimes"] if r["isAvailable"]]
def phones(runtime):
    return [t["identifier"] for t in runtime["supportedDeviceTypes"] if t["productFamily"] == "iPhone"]
def version(runtime):
    return [int(part) for part in runtime["version"].split(".")]
# Some runtimes exist for one unusual phone only, such as one with two screens.
newest = max(runtimes, key=lambda r: (version(r), len(phones(r))))
print(newest["identifier"], phones(newest)[-1])
')
echo "using $type with $runtime"
device=$(xcrun simctl create smoke "$type" "$runtime")

# Artifacts need a sign-in to download, so everything that explains a failure is printed.
explain() {
  echo "--- the app's log"
  xcrun simctl spawn "$device" log show --last 20m --style compact \
    --predicate 'process == "GaussianExpoExample"' >smoke/ios.log 2>&1
  grep -v '<compose failure' smoke/ios.log | tail -60
  echo "--- what the app wrote"
  cat smoke/ios-console.log
  if kill -0 "$pid" 2>/dev/null; then
    echo "--- what the app was doing"
    sample GaussianExpoExample 2 -file smoke/sample.txt >/dev/null
    grep -E 'Thread_|GaussianExpoExample\)|React\)|hermes' smoke/sample.txt | cut -c1-200 | head -150
  else
    # The system writes the report some seconds after a crash.
    for _ in $(seq 10); do
      if compgen -G "$reports" >/dev/null; then break; fi
      sleep 3
    done
    cp $reports smoke/ && python3 scripts/print-crash.py $reports
  fi
  echo "--- the last screenshot, as a JPEG in base64"
  sips -s format jpeg -Z 700 smoke/ios.png --out smoke/ios-small.jpg >/dev/null
  base64 <smoke/ios-small.jpg | fold -w 200
  echo "--- end"
}

finish() {
  local status=$?
  set +e
  if [[ $status != 0 && -n ${pid:-} ]]; then explain 2>&1; fi
  xcrun simctl delete "$device"
}
trap finish EXIT

xcrun simctl bootstatus "$device" -b
xcrun simctl install "$device" example/ios/build/Build/Products/Release-iphonesimulator/GaussianExpoExample.app
# Prints what the app writes, and ends when the app does.
SIMCTL_CHILD_RUST_BACKTRACE=1 xcrun simctl launch --console "$device" "$app" >smoke/ios-console.log 2>&1 &
pid=$!
for _ in $(seq 45); do
  sleep 4
  kill -0 "$pid" 2>/dev/null || { echo "the app stopped" >&2 && exit 1; }
  xcrun simctl io "$device" screenshot smoke/ios.png
  python3 scripts/check-screenshot.py smoke/ios.png || continue
  # Only the worklet on the UI thread moves the persona.
  sleep 2
  xcrun simctl io "$device" screenshot smoke/ios-later.png
  if python3 scripts/check-screenshot.py smoke/ios.png smoke/ios-later.png; then exit 0; fi
done
echo "the persona did not appear and move" >&2
exit 1

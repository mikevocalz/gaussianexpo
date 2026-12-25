#!/usr/bin/env bash
# Starts the example on a running emulator and checks that it draws the persona and moves it.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p smoke
trap 'adb logcat -d >smoke/android.log' EXIT

app=com.mikevocalz.gaussianexpo.example
adb install -r example/android/app/build/outputs/apk/release/app-release.apk
adb logcat -c
adb shell am start -W -n "$app/.MainActivity"
for _ in $(seq 45); do
  sleep 4
  adb exec-out screencap -p >smoke/android.png
  if python3 scripts/check-screenshot.py smoke/android.png; then
    # Only the worklet on the UI thread moves the persona.
    sleep 2
    adb exec-out screencap -p >smoke/android-later.png
    if python3 scripts/check-screenshot.py smoke/android.png smoke/android-later.png; then exit 0; fi
  fi
  if adb logcat -d | grep "ANR in $app"; then
    echo "the app stopped responding" >&2
    exit 1
  fi
  adb shell pidof "$app" >/dev/null || { echo "the app crashed" >&2 && exit 1; }
done
echo "the persona did not appear and move" >&2
exit 1

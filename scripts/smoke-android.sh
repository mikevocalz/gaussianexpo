#!/usr/bin/env bash
# Starts the example on a running emulator and checks that it draws the persona and moves it.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p smoke
trap 'adb logcat -d >smoke/android.log' EXIT

app=com.mikevocalz.gaussianexpo.example
source scripts/android-launcher-recovery.sh
launcher_recovery_attempted=0

# Drawing in software keeps the emulator so busy that it can drop its adb connection for a moment.
# Then nothing is known about the app, so only an answer without a process counts as a crash.
has_crashed() {
  local answer
  timeout 60 adb wait-for-device || return 1
  answer=$(adb shell "echo connected; pidof $app || true") || return 1
  [[ "$answer" == connected ]]
}

adb install -r example/android/app/build/outputs/apk/release/app-release.apk
adb logcat -c
adb shell am start -W -n "$app/.MainActivity"
for attempt in $(seq 45); do
  sleep 4
  if has_crashed; then
    echo "the app crashed" >&2
    adb logcat -d -b crash | tail -60 >&2
    exit 1
  fi
  if adb logcat -d | grep "ANR in $app"; then
    echo "the app stopped responding" >&2
    exit 1
  fi
  if (( launcher_recovery_attempted )) && ! app_activity_focused "$app"; then
    continue
  fi
  adb exec-out screencap -p >smoke/android.png || continue
  if ! python3 scripts/check-screenshot.py smoke/android.png; then
    # Keep the visual gate unchanged; only recover a specifically identified blocker.
    if (( ! launcher_recovery_attempted && attempt % 4 == 0 )) && launcher_anr_focused; then
      launcher_recovery_attempted=1
      echo "Pixel Launcher ANR covers the render surface; trying one scoped recovery"
      recover_launcher_anr "$app" || echo "Launcher recovery did not complete" >&2
    fi
    continue
  fi
  # Only the worklet on the UI thread moves the persona.
  sleep 2
  if (( launcher_recovery_attempted )) && ! app_activity_focused "$app"; then
    continue
  fi
  adb exec-out screencap -p >smoke/android-later.png || continue
  if python3 scripts/check-screenshot.py smoke/android.png smoke/android-later.png; then exit 0; fi
done
echo "the persona did not appear and move" >&2
adb logcat -d -s ReactNativeJS AndroidRuntime | tail -40 >&2
echo "text on the screen:" >&2
adb exec-out uiautomator dump /dev/tty | grep -o ' text="[^"]\+"' >&2 || true
exit 1

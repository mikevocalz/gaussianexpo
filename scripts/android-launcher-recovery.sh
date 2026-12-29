#!/usr/bin/env bash
# Only classify a focused Pixel Launcher ANR in the disposable API 35 test AVD.
# Android 15 gives this system dialog the title "Application Not Responding: <process>".
launcher_anr_focused() {
  local windows
  windows=$(timeout 20 adb shell dumpsys window windows) || return 1
  grep -Eq '^[[:space:]]*mCurrentFocus=Window[{][^}]*[[:space:]]Application Not Responding: com[.]google[.]android[.]apps[.]nexuslauncher[}][[:space:]]*$' <<<"$windows"
}

recover_launcher_anr() {
  local app=$1
  # Don't stop anything if focus changed; don't relaunch an app that has crashed.
  launcher_anr_focused || return 1
  timeout 20 adb shell am force-stop com.google.android.apps.nexuslauncher || return 1
  local pid
  pid=$(timeout 20 adb shell pidof "$app") || return 1
  [[ "$pid" =~ ^[[:space:]]*[0-9]+([[:space:]]+[0-9]+)*[[:space:]]*$ ]] || return 1
  timeout 20 adb shell am start -W -n "$app/.MainActivity"
}

# Require this activity's actual focused Window, not just a resumed ActivityTaskManager entry.
app_activity_focused() {
  local app=$1 windows line
  windows=$(timeout 20 adb shell dumpsys window windows) || return 1
  while IFS= read -r line; do
    [[ "$line" == *mCurrentFocus=Window\{* ]] || continue
    if [[ "$line" == *" $app/.MainActivity}" || "$line" == *" $app/$app.MainActivity}" ]]; then
      return 0
    fi
  done <<<"$windows"
  return 1
}

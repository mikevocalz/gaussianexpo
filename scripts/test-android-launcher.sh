#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/android-launcher-recovery.sh

app=com.mikevocalz.gaussianexpo.example
launcher='  mCurrentFocus=Window{abc123 u0 Application Not Responding: com.google.android.apps.nexuslauncher}'
focus=$launcher
running=1
stop_ok=1
adb_ok=1
calls=()
# Execute mock calls in this shell, except where production captures stdout.
timeout() {
  shift
  "$@"
}
adb() {
  case "$*" in
    'shell dumpsys window windows')
      (( adb_ok )) || return 1
      printf '%s\n' "$focus" ;;
    'shell am force-stop com.google.android.apps.nexuslauncher')
      calls+=(stop)
      (( stop_ok )) ;;
    "shell pidof $app")
      (( running )) || return 1
      printf '1234\n' ;;
    "shell am start -W -n $app/.MainActivity")
      calls+=(bring-to-front) ;;
    *) echo "Unexpected adb call: $*" >&2; return 99 ;;
  esac
}

recover_launcher_anr "$app"
[[ "${calls[*]}" == 'stop bring-to-front' ]]
for focus in \
  '  mCurrentFocus=Window{abc u0 Application Not Responding: com.mikevocalz.gaussianexpo.example}' \
  '  mCurrentFocus=Window{abc u0 Application Not Responding: com.google.android.apps.nexuslauncher.clone}' \
  '  mFocusedApp=Window{abc u0 Application Not Responding: com.google.android.apps.nexuslauncher}' \
  '  mCurrentFocus=null'; do
  calls=()
  if recover_launcher_anr "$app"; then exit 1; fi
  [[ ${#calls[@]} == 0 ]]
done

focus=$launcher
running=0
if recover_launcher_anr "$app"; then exit 1; fi
[[ "${calls[*]}" == stop ]]
running=1
stop_ok=0
calls=()
if recover_launcher_anr "$app"; then exit 1; fi
[[ "${calls[*]}" == stop ]]
adb_ok=0
calls=()
if recover_launcher_anr "$app"; then exit 1; fi
[[ ${#calls[@]} == 0 ]]
adb_ok=1
for focus in \
  "  mCurrentFocus=Window{abc u0 $app/.MainActivity}" \
  "  mCurrentFocus=Window{abc u0 $app/$app.MainActivity}"; do
  app_activity_focused "$app"
done
for focus in "$launcher" "  mFocusedApp=Window{abc u0 $app/.MainActivity}" \
  "  mCurrentFocus=Window{abc u0 other.$app/.MainActivity}"; do
  if app_activity_focused "$app"; then exit 1; fi
done
echo 'Pixel Launcher recovery and foreground checks passed'

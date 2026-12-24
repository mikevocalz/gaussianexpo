#!/usr/bin/env bash
# Stops `npm publish` if a native library is missing, because apps cannot build it themselves.
set -euo pipefail
cd "$(dirname "$0")/.."

missing=0
for file in \
  GaussianEngine.xcframework/Info.plist \
  android/libs/{arm64-v8a,armeabi-v7a,x86_64,x86}/libgaussian_engine.a; do
  [[ -f "$file" ]] || { echo "missing $file" >&2 && missing=1; }
done
exit "$missing"

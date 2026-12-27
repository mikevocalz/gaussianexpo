#!/usr/bin/env bash
# Builds the Rust engine for Android into android/libs.
#
# Needs cargo-ndk (`cargo install cargo-ndk --locked`) and an NDK in ANDROID_NDK_HOME.
# Set ANDROID_ABIS to build fewer ABIs, for example ANDROID_ABIS=arm64-v8a.
set -euo pipefail
cd "$(dirname "$0")/.."

read -ra abis <<<"${ANDROID_ABIS:-arm64-v8a armeabi-v7a x86_64 x86}"
targets=()
for abi in "${abis[@]}"; do
  case "$abi" in
    arm64-v8a) target=aarch64-linux-android ;;
    armeabi-v7a) target=armv7-linux-androideabi ;;
    x86_64) target=x86_64-linux-android ;;
    x86) target=i686-linux-android ;;
    *) echo "unknown ABI: $abi" >&2 && exit 1 ;;
  esac
  rustup target add "$target"
  cargo ndk --target "$abi" --platform 24 build --locked --release -p gaussian-engine
  mkdir -p "android/libs/$abi"
  cp "target/$target/release/libgaussian_engine.a" "android/libs/$abi/"
done

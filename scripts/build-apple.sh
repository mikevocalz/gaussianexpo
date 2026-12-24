#!/usr/bin/env bash
# Builds the Rust engine for iOS devices and simulators as GaussianEngine.xcframework.
set -euo pipefail
cd "$(dirname "$0")/.."

export IPHONEOS_DEPLOYMENT_TARGET=16.0
targets=(aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios)
rustup target add "${targets[@]}"
for target in "${targets[@]}"; do
  cargo build --locked --release -p gaussian-engine --target "$target"
done

build=target/apple
output=GaussianEngine.xcframework
rm -rf "$build" "$output"
# Headers sit in a folder named after the module so they cannot clash with other packages.
mkdir -p "$build/simulator" "$build/include/GaussianEngine"
cp cpp/GaussianEngine/gaussian_engine.h crates/gaussian-engine/module.modulemap "$build/include/GaussianEngine/"
lipo -create \
  target/aarch64-apple-ios-sim/release/libgaussian_engine.a \
  target/x86_64-apple-ios/release/libgaussian_engine.a \
  -output "$build/simulator/libgaussian_engine.a"
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libgaussian_engine.a -headers "$build/include" \
  -library "$build/simulator/libgaussian_engine.a" -headers "$build/include" \
  -output "$output"

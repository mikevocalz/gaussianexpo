#!/usr/bin/env bash
# Links the splat API the way the Android library does, then drives it from outside.
set -euo pipefail
cd "$(dirname "$0")/.."
out="${RUNNER_TEMP:-$(mktemp -d)}/splat-api"
mkdir -p "$out"
cargo build --locked --release -p gaussian-engine
engine=target/release/libgaussian_engine.a
case "$(uname)" in
  Linux)
    library="$out/libGaussianExpo.so"
    link=(-shared -fPIC -Wl,--gc-sections "-Wl,--exclude-libs,libgaussian_engine.a" -lpthread -ldl -lm)
    ;;
  Darwin)
    library="$out/libGaussianExpo.dylib"
    link=(-dynamiclib -Wl,-dead_strip -Wl,-exported_symbol,_gaussianexpo_splat_api -Wl,-exported_symbol,_test_load_scene
      -framework Foundation -framework Metal -framework QuartzCore -framework CoreGraphics -framework IOKit)
    ;;
  *) echo "unsupported host $(uname)" >&2; exit 1 ;;
esac
c++ -std=c++20 -fvisibility=hidden -Icpp cpp/GaussianExpoSplatApi.cpp tests/native/load_scene.cpp "$engine" \
  "${link[@]}" -o "$library"
cc -std=c11 -Icpp tests/native/splat_api_test.c -ldl -lm -o "$out/splat_api_test"
"$out/splat_api_test" "$library" crates/gaussian-io/tests/fixtures/v4.spz

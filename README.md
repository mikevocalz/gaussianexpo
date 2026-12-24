# GaussianExpo

Rust-first Gaussian Splatting engine with **Nitro v1** native bindings. Expo SDK 59 is the supported React Native app target; Expo Modules are not used.

## Architecture

- Rust owns Gaussian data, validation, cloud memory, and rendering systems.
- Nitro v1 + Nitrogen generate the JSI HybridObject bindings.
- Swift and Kotlin are thin native adapters to the Rust C ABI.
- Expo SDK 59 is supported through React Native autolinking and development builds. Expo Go is not supported for this native module.
- No `expo-modules-core`, Expo Modules API, `expo-module.config.json`, WebView, or WebGL renderer fallback.

## Toolchain

- Expo SDK 59.0.7 / React Native 0.89.1 / React 19.3.0
- Nitro Modules v1 nightly.145 and matching Nitrogen v1 nightly.145
- Rust stable (2024 edition), Node.js 22.13+

The Nitro v1 nightly is intentionally pinned because the v1 line is prerelease. Keep `nitro-core`, `react-native-nitro-modules`, and `nitrogen` on the same release.

## Development

~~~sh
npm install
npm run nitrogen
npm run typecheck
npm run build
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
~~~

## Current scope

The Rust core defines validated Gaussian records, cloud ownership, and a C ABI. The Nitro v1 HybridObject contract is established. The native Swift/Kotlin adapters currently fail closed for cloud operations until platform Rust static libraries and JNI/Swift FFI linking are added.

Not yet implemented: PLY/PLYZ/KSplat/SOG decoders, GPU projection and sorting, alpha compositing, Metal/Vulkan backends, native surface/view integration, and device benchmarks. The project does not claim production rendering until those milestones pass native device tests.

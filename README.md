# GaussianExpo

Rust-first Gaussian Splatting engine with an Expo SDK 59 native-module integration.

> Foundational implementation: Rust data model, C ABI, Expo module registration, TypeScript API, and CI. This is not yet a production Gaussian rasterizer. GPU projection, sorting, compositing, asset decoding, and native surface presentation remain follow-up milestones.

## Architecture

- Rust owns splat data, validation, memory ownership, scene state, and renderer orchestration.
- C ABI is the native boundary for Swift, Kotlin/JNI, and other native hosts.
- Expo is an adapter; React Native does not own rendering or engine state.
- No WebView or WebGL fallback. The intended renderer is native GPU-backed.
- Target: Expo SDK 59 beta, React Native 0.89, React 19.3.

## Workspace

- crates/gaussian-core: Rust engine and C ABI
- include: public C header
- src: TypeScript Expo API
- ios: Expo Modules iOS adapter
- android: Expo Modules Android adapter
- .github/workflows: Rust and npm CI

## Development

Requirements: Node.js 22.13+, Rust stable (2024 edition), Xcode and Android SDK for native builds.

~~~sh
npm install
npm run typecheck
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
~~~

SDK 59 packages are currently published on npm's next tag. Stable SDK 58 remains the latest tag as of this branch. Re-check the next tag before dependency refreshes and move to stable SDK 59 tags once Expo promotes the release.

## Current engine scope

The Rust core provides validated Gaussian records (position, scale, quaternion rotation, opacity, DC color), cloud ownership, a C ABI for construction/insertion/count/destruction, and explicit ABI versioning.

It does not yet decode PLY, PLYZ, KSplat, or SOG assets or render splats. Those are subsequent milestones requiring GPU backend selection and real-device benchmarks.

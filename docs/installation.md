# Installation and platform setup

GaussianExpo contains Rust, C++, Swift, Kotlin and generated Nitro bindings. It requires a native React Native development build; Expo Go is not supported.

## Prerequisites

| Tool | Requirement |
| --- | --- |
| Node.js | 22.13+ |
| Rust | 1.90+; use rust-toolchain.toml |
| React Native | 0.89.x in the example |
| Nitro | Exact pinned 1.0.0-nightly.145.g8bde43445887 packages |
| Expo example | SDK 59 |
| Android | JDK 17, Android SDK, NDK and cargo-ndk |
| Apple | macOS, Xcode 27+, Swift 6.4 toolchain and CocoaPods |

Keep nitro-core, nitrogen and react-native-nitro-modules on the same exact prerelease version.

## Build native artifacts

From the repository root:

~~~sh
npm install
npm run gnm:fetch
npm run build
~~~

Android (cargo-ndk and ANDROID_NDK_HOME must be configured):

~~~sh
cargo install cargo-ndk --locked
npm run build:android
# Optional device-only build:
ANDROID_ABIS=arm64-v8a npm run build:android
~~~

The Android script builds arm64-v8a, armeabi-v7a, x86_64 and x86 by default.

Apple platforms (run on macOS with Xcode installed):

~~~sh
npm run build:apple
~~~

This creates GaussianEngine.xcframework for physical arm64 devices and arm64/x86_64 simulators. The deployment target is iOS 16.

## Run the Expo example

~~~sh
cd example
npm install
npm run typecheck
npm run android
~~~

On macOS, use npm run ios. It runs ios:setup first: a clean Expo iOS prebuild followed by React Native's SPM setup/deintegration command. Nitro v1 uses Swift Package Manager on iOS.

Use a development client. Expo Go cannot load this native module.

## Platform status

- **Android:** CI builds the Rust engine, prebuilds and compiles the example, launches it on an API 35 emulator, and checks a rendered persona screenshot. The pinned Nitro nightly requires example/plugins/with-nitro-folly-flags.js with RN 0.89.1.
- **iOS:** the engine is built as an XCFramework and CI attempts to build and launch the Expo simulator app. The implementation PR reports that the iOS app job has not passed. Treat iOS app integration as unverified until the current Actions run is green.
- **Physical devices:** no published real-device performance or memory measurements yet.

## Consuming from another app

The repository currently provides a source checkout and example. Before consuming from a separate app, build the native artifacts for the target platforms and ensure the package tarball contains GaussianEngine.xcframework and Android static libraries. The package prepack check intentionally fails if native artifacts are missing.

Use the example as the reference integration. Do not assume a Git URL install compiles the Rust engine automatically.

## Android Folly workaround

The example applies example/plugins/with-nitro-folly-flags.js. It adds React Native's Folly CMake flags to the pinned Nitro Android build, addressing missing Folly configuration in that nightly against RN 0.89.1.

If a newer Nitro release fixes this upstream, retest Android without the plugin before removing it. Other apps using the same pinned versions need an equivalent Expo config plugin.

## Scripts

| Command | Purpose |
| --- | --- |
| npm run gnm:fetch | Download/verify GNM Body v4 and generate example assets |
| npm run build | Compile TypeScript output and declarations |
| npm run build:android | Build Android Rust static libraries |
| npm run build:apple | Build Apple XCFramework |
| npm run specs | Regenerate Nitro bindings |
| npm run header | Regenerate C ABI header |
| npm test | Run Rust workspace tests |
| npm run typecheck | Type-check the TypeScript package |

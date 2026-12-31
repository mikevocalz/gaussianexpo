# Installation and platform setup

GaussianExpo requires a native React Native build. Expo Go cannot load the Rust renderer or Nitro bindings. Follow the source setup for the included example before trying to integrate it into another app.

## Prerequisites

| Tool | Configuration |
| --- | --- |
| Node.js and npm | Node 22.13+ is declared by the package; CI uses Node 24. Use the committed npm lockfiles. |
| Rust | Install rustup and use the checkout's [pinned toolchain](../rust-toolchain.toml). The crate's declared minimum is 1.90, but that is not the tested checkout toolchain. |
| Expo and React Native | The example pins Expo 59.0.7 and React Native 0.89.1. |
| Nitro | The example pins `nitro-core` and `react-native-nitro-modules` to `1.0.0-nightly.145.g8bde43445887`. If regenerating bindings, keep `nitrogen` on that same nightly. |
| Demo asset tools | `curl`, `shasum`, network access to the model host and disk space for the download and generated assets. |

## Prepare the checkout

From the repository root:

~~~sh
npm ci
npm run gnm:fetch
npm run build
~~~

The asset script verifies the model download before generating `example/assets/persona.gnmpack` and `example/assets/mannequin.splat`. To use the smaller cloud from Android CI, run `DEMO_SPLATS=20000 npm run gnm:fetch` instead. See the [asset pipeline](asset-pipeline.md) for details.

## Android

Install JDK 17, the Android SDK and NDK, and an emulator image or set up a device. The library defaults to compile/target SDK 37 and NDK 28.2.13676358 (see [Gradle defaults](../android/gradle.properties)). Set `ANDROID_NDK_HOME` to the installed NDK. Start the emulator or connect a device before running the app.

~~~sh
cargo install cargo-ndk --locked
npm run build:android
cd example
npm ci
npm run typecheck
npm run android
~~~

The build script defaults to arm64-v8a, armeabi-v7a, x86_64 and x86, placing each static library in `android/libs/<abi>/`. For an arm64-only local build, use `ANDROID_ABIS=arm64-v8a npm run build:android` and make sure your app only builds arm64-v8a. The example includes the [Nitro Folly workaround](#android-folly-workaround).

## iOS

Use macOS with Xcode 27 (the tested toolchain), CocoaPods for the initial Expo prebuild, and an installed iOS Simulator runtime. From the prepared repository root:

~~~sh
npm run build:apple
cd example
npm ci
npm run typecheck
npm run ios
~~~

The Apple script writes `GaussianEngine.xcframework` with an arm64 device slice and arm64/x86_64 simulator slices. The framework's deployment target is iOS 16; the consuming app and its dependencies may require a newer OS.

`npm run ios` first runs `ios:setup`: a clean Expo iOS prebuild followed by React Native's Swift Package Manager setup and CocoaPods deintegration. Then it builds and launches without reinstalling pods. The setup regenerates `example/ios`, so preserve any local manual native edits before rerunning it.

## Platform status

| Platform | What CI verifies |
| --- | --- |
| Android | Release APK build for arm64-v8a and x86_64; launch on an API 35 x86_64 emulator using software graphics and 20,000 splats. |
| iOS | XCFramework and arm64 simulator app build on Xcode 27; launch with the default 200,000-splat sample. |
| Both | Screenshot checks confirm the persona renders and moves. [See the CI workflow](../.github/workflows/ci.yml) and [current runs](https://github.com/mikevocalz/gaussianexpo/actions). |

The simulator and emulator results do not qualify physical devices or establish performance or memory limits. This repository does not provide Web, desktop or headset rendering support.

## Consuming from another app

GaussianExpo is not on npm. Each version tag publishes a GitHub prerelease with a prebuilt package: the Apple XCFramework and all four Android static libraries, built from the tagged commit by the [release workflow](../.github/workflows/release.yml). Install it by URL and pin the version:

```sh
npm install https://github.com/mikevocalz/gaussianexpo/releases/download/v0.1.0-alpha.1/gaussianexpo-0.1.0-alpha.1.tgz
```

The release also carries the tarball's SHA-256. Match the [example's pinned dependencies](../example/package.json), especially the Nitro pins, and rebuild the native app. A Git URL install does not work: it does not build the Rust engine.

To package a local checkout instead, build the Apple XCFramework and **all four** Android static libraries in that checkout, then run `npm pack` from the root. The prepack check rejects missing native libraries. It does not verify your app's native build.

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
| npm test | Run the Rust workspace tests, then the JavaScript tests of the package and `packages/*` |
| npm run test:rust | Run the Rust workspace tests |
| npm run test:js | Build the package, then run its JavaScript tests and each workspace's tests |
| npm run typecheck | Type-check the TypeScript package |
| npm run bench | Time rig evaluation, and splat binding, placement and depth sorting at 150k, 300k and 400k splats. Needs the pack from `npm run gnm:fetch`, or `GNM_PACK` |

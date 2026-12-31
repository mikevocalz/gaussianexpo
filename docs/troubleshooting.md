# Troubleshooting

Fixes for the build, load and rendering failures people hit most often, each under the message or symptom you see.

## Expo Go says the native module is missing

GaussianExpo includes Rust, C++, Nitro, Swift/Kotlin and GPU code. It cannot run in Expo Go. Follow the [native example setup](installation.md), then use `npm run android` or `npm run ios` from `example/`. The iOS script configures SPM before building.

## Android build fails with folly-config.h missing

The pinned react-native-nitro-modules nightly does not set the Folly CMake flags expected by React Native 0.89.1. Confirm example/app.json includes ./plugins/with-nitro-folly-flags, then regenerate the native project:

~~~sh
cd example
npx expo prebuild --platform android --clean --no-install
npm run android
~~~

Do not remove the plugin until the selected Nitro release has the upstream fix and a clean Android build passes.

## Android cannot find the Rust library

Build from the repository root before compiling the app:

~~~sh
npm run build:android
~~~

Confirm the expected ABI directory exists under android/libs and contains libgaussian_engine.a. The default script builds all four ABIs. For a device-only build, set ANDROID_ABIS=arm64-v8a.

## iOS SPM or Xcode cannot find GaussianEngine

Run the Apple build on macOS, then rerun example setup:

~~~sh
npm run build:apple
cd example
npm run ios
~~~

Nitro v1 uses Swift Package Manager. The CocoaPods spec is retained for React Native autolinking; it is not the engine's iOS linking mechanism. Ensure Xcode supports Swift 6.4.

## npm pack / prepack says native artifacts are missing

The package check intentionally requires GaussianEngine.xcframework/Info.plist and Android static libraries for arm64-v8a, armeabi-v7a, x86_64 and x86. Build the Apple and Android artifacts on the appropriate hosts before packing. A platform-specific local build is not a complete cross-platform release artifact.

## UnknownFormat while loading .splat

The .splat format has no identifying header. Pass the format explicitly:

~~~ts
const scene = await GaussianScene.load(bytes, { format: 'splat', upAxis: 'y-up' });
~~~

## Scene is rotated, upside down or too small

Check source axis and units. PLY and .splat default to y-down; set upAxis: 'y-up' for Y-up source data. SPZ stores its own axis. For GNM, supply alignment and inspect the maximum splat-to-surface distance returned by bindToRig.

## Persona looks detached from the rig

The cloud must represent the rig's rest pose. Confirm cloud and rig identity, origin, orientation and units match; and set identity before binding. Changing identity afterwards makes the binding stale (`binding.isStale`); bind again.

## bindToRig rejects or reports a large maxDistanceM

A large maximum distance usually indicates a coordinate-space mismatch or a cloud not sampled from the expected rest pose. The returned distance is in metres. Verify scale, axis, translation and quaternion; there is no universal threshold.

## Nothing appears in the view

- Wait for GaussianScene.load and pass the result to GaussianView.
- Check splatCount and skippedCount.
- Add onError, log error.message and branch on getGaussianErrorCode(error).
- Try automatic camera framing by omitting camera.
- Confirm Metal/Vulkan support and rebuild after native changes.

## Animation stops while JavaScript is busy

Worklets is optional. For off-JS-thread animation, follow Bundle Mode configuration in the example's babel.config.js, metro.config.js and persona.ts. Restart Metro with --clear after changing Babel/Metro setup. The example checks isBundleModeEnabled() and throws when Bundle Mode is off.

## CI status

Use [GitHub Actions](https://github.com/mikevocalz/gaussianexpo/actions) for current job results. Rust tests alone do not validate Nitro code generation, Android linking, iOS SPM integration or rendering in the example app.

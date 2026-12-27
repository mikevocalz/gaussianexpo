# GaussianExpo example app

This Expo SDK 59 development app demonstrates loading a Gaussian splat cloud, binding it to a GNM Body v4 rig, rendering it natively and animating the rig with React Native Worklets.

## Prerequisites

From the repository root, install locked dependencies, generate the demo assets, and build the local TypeScript package:

~~~sh
npm ci
npm run gnm:fetch
npm run build
~~~

## Run

Build the native engine and run the example using the [Android](../docs/installation.md#android) or [iOS](../docs/installation.md#ios) instructions. Only build the target you need. The iOS launch script regenerates the native example project and switches it to Swift Package Manager for Nitro v1.

Use a native development build, not Expo Go. A successful launch shows a moving mannequin and a hands-visibility control. For expected CI coverage and what still needs real-device testing, see [platform status](../docs/installation.md#platform-status).

## What the example demonstrates

- Bundled asset loading through expo-asset and expo-file-system.
- GaussianScene decoding from a .splat file.
- GnmRig loading from a .gnmpack file and surface binding.
- Native GaussianView rendering with an explicit perspective camera.
- Ready/error callbacks and a small hands visibility control.
- Worklets Bundle Mode animation on the UI runtime, including a stoppable frame loop.

The loader and animation implementation is in [src/persona.ts](src/persona.ts), the screen is in [src/App.tsx](src/App.tsx), and the Zustand store is in [src/store.ts](src/store.ts).

## Regenerate sample assets

From the repository root, run npm run gnm:fetch. The script downloads and checksum-verifies Google's GNM Body v4 NPZ, then generates example/assets/persona.gnmpack and example/assets/mannequin.splat. These generated files are build outputs and are not checked in.

## Notes

- Worklets is optional for library consumers; it is included here only to demonstrate off-JS-thread animation.
- Android applies the Nitro Folly flags config plugin from plugins/with-nitro-folly-flags.js.
- iOS uses Nitro v1's Swift Package Manager integration. See [installation](../docs/installation.md#platform-status) and [troubleshooting](../docs/troubleshooting.md).
- The example is a technical integration sample, not a production-ready avatar product or tracking solution.

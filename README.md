# GaussianExpo

**Native Gaussian-splat rendering and animatable GNM personas for React Native.**

GaussianExpo decodes Gaussian-splat assets in Rust, optionally attaches them to Google's GNM Body v4 parametric human model, and renders the result in a native view using **Metal on Apple platforms** and **Vulkan on Android**. The React Native API is exposed through **Nitro v1**.

![A mannequin made of 200,000 splats, at rest and posed by GNM](docs/persona.jpg)

> **Status:** active implementation / pre-release. CI builds the example, launches it on an Android emulator and an iOS simulator, and checks that the persona appears and moves. It has not been validated on physical devices. Nitro v1 is a prerelease dependency. See [platform support](docs/installation.md#platform-status) before integrating.

## Features

- Native GPU rendering through wgpu, Metal and Vulkan; no WebView, WebGL or Expo JS rendering surface.
- Rust decoders for binary 3DGS PLY, Niantic SPZ v2–v4 and the headerless 32-byte .splat format.
- A Rust GNM Body v4 evaluator, surface binding, and independently fadeable bust / left-hand / right-hand regions.
- Nitro v1 HybridObjects: GaussianScene and GnmRig, plus the native GaussianView.
- Explicit camera control, automatic scene framing, load statistics and native readiness/error callbacks.
- An Expo SDK 59 example that loads bundled assets and animates the rig on the Worklets UI runtime.

## Quick start: run the example

This repository is currently the source repository and example—not a promise that a stable npm package is already published. Build the native libraries first, then install the local package in the example app.

### Requirements

- Node.js 22.13+ and npm.
- Rust 1.90+ with the toolchain pinned by rust-toolchain.toml.
- Android: Android SDK/NDK, JDK 17 and cargo-ndk.
- Apple: macOS, Xcode 27+, Swift 6.4 toolchain and CocoaPods (used during the Expo-to-SPM setup).
- A device or simulator with Metal (Apple) or Vulkan (Android).

### Build and launch

From the repository root:

~~~sh
npm install
npm run gnm:fetch       # downloads/verifies Google's GNM Body v4 model;
                        # generates example/assets/*.splat and *.gnmpack
npm run build           # TypeScript
npm run build:android   # Android static Rust libraries
npm run build:apple     # Apple XCFramework (run on macOS)
~~~

Then build the Expo development client:

~~~sh
cd example
npm install             # local file:.. dependency; repeat after package changes
npm run typecheck
npm run android         # Android emulator/device
# or, on macOS:
npm run ios             # performs the SPM migration/prebuild, then builds and runs iOS
~~~

The app is a **development build**, not Expo Go. Native code, Nitro and the GPU renderer cannot run inside Expo Go.

For a guided setup, platform-specific requirements and troubleshooting, see [Installation](docs/installation.md).

## Use it in your app

The runtime flow is: read bytes, decode a scene, load a GNM rig, bind the cloud in the rig's rest pose, and render it.

~~~tsx
import { GaussianScene, GnmRig, GaussianView } from 'gaussianexpo';

// Keep the native scene in Zustand; load bytes in your app's asset layer.
import { create } from 'zustand';

type PersonaState = { scene?: GaussianScene; load: (splatBytes: ArrayBuffer, rigBytes: ArrayBuffer) => Promise<void> };
const usePersona = create<PersonaState>()((set) => ({
  load: async (splatBytes, rigBytes) => {
    const [scene, rig] = await Promise.all([
      GaussianScene.load(splatBytes, { format: 'splat', upAxis: 'y-up' }),
      GnmRig.load(rigBytes),
    ]);
    const maxDistance = await scene.bindToRig(rig);
    console.info('Maximum splat-to-surface distance (m):', maxDistance);
    set({ scene });
  },
}));

function PersonaScreen() {
  const scene = usePersona((state) => state.scene);
  return <GaussianView style={{ flex: 1 }} scene={scene} onError={console.error} />;
}

// Call usePersona.getState().load(splatBytes, rigBytes) from your asset-loading flow.
~~~

This is an illustrative component flow; define the byte-loading and state layer in your app. The complete working asset loader and animation loop live in [the example persona module](example/src/persona.ts) and [example app](example/src/App.tsx).

**Important:** .splat has no file header, so specify format explicitly. PLY and SPZ can be detected from their contents. Read [the API reference](docs/api-reference.md) for exact types, units, buffer lengths and lifecycle notes.

## Documentation

| Guide | What it covers |
| --- | --- |
| [Installation and platform setup](docs/installation.md) | Toolchains, native builds, Expo development builds, Android and iOS setup |
| [Usage guide](docs/usage.md) | Load assets, bind a rig, render, pose and animate a persona |
| [Asset pipeline](docs/asset-pipeline.md) | Supported formats, GNM download, packing and alignment |
| [API reference](docs/api-reference.md) | Public TypeScript API, parameter lengths, camera and callbacks |
| [Troubleshooting](docs/troubleshooting.md) | Build, linking, asset, rendering and runtime issues |
| [Example app](example/README.md) | Example-specific commands and project layout |

## Architecture

| Crate | Responsibility |
| --- | --- |
| [gaussian-core](crates/gaussian-core) | Splat representation, coordinate transforms, camera and depth sorting |
| [gaussian-io](crates/gaussian-io) | Validated PLY, SPZ and .splat decoding |
| [gaussian-gnm](crates/gaussian-gnm) | GNM Body v4 evaluation, cropping, packing and surface binding |
| [gaussian-render](crates/gaussian-render) | wgpu renderer and Metal/Vulkan surfaces |
| [gaussian-engine](crates/gaussian-engine) | Scene/rig/view lifecycle and generated C ABI |

A rig supplies the anatomy and motion; the splat cloud supplies the reconstructed appearance. Each splat is attached to its nearest GNM triangle in the triangle's local frame, so it follows the evaluated surface while retaining its local shape and view-dependent colour.

## Development and checks

~~~sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
npm run specs
npm run header
npm run typecheck
npm run build
~~~

The CI workflow additionally builds the example for Android and iOS, launches it in an emulator and a simulator, and checks from screenshots that the persona appears and moves. Check [Actions](https://github.com/mikevocalz/gaussianexpo/actions) for current results; a Rust test pass alone does not prove both native app integrations work.

## Current limitations

- Renders existing splat assets; it does not reconstruct a person from photographs.
- Face/hand tracking and speech-to-expression are app responsibilities. Supply GNM parameters.
- One flat camera view is implemented; stereo/headset rendering is not.
- KSplat, SOG and SuperSplat's compressed PLY are not supported.
- Physical-device performance and memory benchmarks are not yet published.
- Nitro v1 is a pinned prerelease. The Android example currently applies a Folly CMake-flags config plugin; see [installation](docs/installation.md#android-folly-workaround).

## License

GaussianExpo source is [MIT](LICENSE). GNM and its model weights are Google's work under [Apache-2.0](https://github.com/google/GNM/blob/main/LICENSE); they are downloaded separately and are not included in this repository.

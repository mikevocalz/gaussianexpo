# GaussianExpo

**Native Gaussian-splat rendering and animatable GNM personas for React Native.**

Documentation: **[mikevocalz.github.io/gaussianexpo](https://mikevocalz.github.io/gaussianexpo/)**

GaussianExpo decodes Gaussian-splat assets in Rust, optionally attaches them to Google's GNM Body v4 parametric human model, and renders the result in a native view using **Metal on Apple platforms** and **Vulkan on Android**. The React Native API is exposed through **Nitro v1**.

![A mannequin made of 200,000 splats, at rest and posed by GNM](docs/persona.jpg)

> **Status:** active implementation / pre-release. CI builds the example, launches it on an Android emulator and an iOS simulator, and checks that the persona appears and moves. It has not been validated on physical devices. Nitro v1 is a prerelease dependency. See [platform support](docs/installation.md#platform-status) before integrating.

## Features

- Native GPU rendering through wgpu, Metal and Vulkan; no WebView, WebGL or Expo JS rendering surface.
- Rust decoders for binary 3DGS PLY, Niantic SPZ v2–v4 and the headerless 32-byte .splat format.
- A Rust GNM Head v4 and Body v4 evaluator, surface binding, and independently fadeable bust / left-hand / right-hand regions.
- Verified Avatar Bundle v1 loading (`Avatar.load`) with native SHA-256, budget and profile checks.
- One native `AvatarDriver` per rig that combines tracking, speech, the app's pose and seeded idle motion.
- Nitro v1 HybridObjects: Avatar, AvatarDriver, GaussianScene, GnmRig and RigBinding, plus the native GaussianView. Every export is in the [API reference](docs/api-reference.md).
- Explicit camera control, automatic scene framing, load statistics and native readiness/error callbacks.
- An Expo SDK 59 example that loads bundled assets and animates the rig on the Worklets UI runtime.

## Quick start: run the example

Start with a source checkout. From the repository root:

~~~sh
npm ci
npm run gnm:fetch   # generate the bundled sample splats and rig
npm run build       # compile the local TypeScript package
~~~

Build the Rust engine and run the example for **one** target:

| Target | Next step |
| --- | --- |
| Android | [Build the Android library and launch the example](docs/installation.md#android) |
| iOS | [Build the Apple XCFramework and launch the example](docs/installation.md#ios) |

The example needs a **native development build**. Expo Go cannot load its Nitro bindings or renderer. For use from another app, see [local packaging](docs/installation.md#consuming-from-another-app).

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
    const binding = await scene.bindToRig(rig);
    console.info('Maximum splat-to-surface distance (m):', binding.maxDistanceM);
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
| [Android XR study](docs/ANDROID_XR_STUDY.md) | Evidence, authorization, adapter assertions and explicit non-copied material |
| [Platform matrix](docs/PLATFORM_MATRIX.md) | Current Android/iOS support versus planned Android XR capability |
| [API reference](docs/api-reference.md) | Public TypeScript API, parameter lengths, camera and callbacks |
| [Splat export](docs/splat-export.md) | Draw a driven persona in another renderer, such as an XR engine's splat pass |
| [Troubleshooting](docs/troubleshooting.md) | Build, linking, asset, rendering and runtime issues |
| [Example app](example/README.md) | Example-specific commands and project layout |

## Architecture

| Crate | Responsibility |
| --- | --- |
| [gaussian-core](crates/gaussian-core) | Splat representation, coordinate transforms, camera and depth sorting |
| [gaussian-io](crates/gaussian-io) | Validated PLY, SPZ and .splat decoding |
| [gaussian-gnm](crates/gaussian-gnm) | GNM Body v4 evaluation, cropping, packing and surface binding |
| [gaussian-xr](crates/gaussian-xr) | Android XR channel adaptation, validity policy, backend selection and projection boundary |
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

- The package renders and animates existing splat assets on the device; it does not reconstruct a person from photographs. Reconstruction runs off the device, in the separate [private receiver](tools/persona/README.md), [sidecar](docs/SIDECAR.md) and [cloud worker](docs/CLOUD_RECONSTRUCTION.md). The example's "Create from photos" sends the JPEGs you pick to the receiver you configure and loads what it returns.
- The app supplies tracking samples and baked speech tracks. The driver does not read sensors or infer visemes from audio. `gaussian-xr` now provides host-tested Android XR adaptation and validity policy, but no live tracker or headset runtime integration.
- One flat camera view is implemented; stereo/headset rendering and an OpenXR/Vulkan session backend are not.
- KSplat, SOG and SuperSplat's compressed PLY are not supported.
- Physical-device performance and memory benchmarks are not yet published.
- Nitro v1 is a pinned prerelease. The Android example currently applies a Folly CMake-flags config plugin; see [installation](docs/installation.md#android-folly-workaround).

## License

GaussianExpo source is [MIT](LICENSE). GNM and its model weights are Google's work under [Apache-2.0](https://github.com/google/GNM/blob/main/LICENSE); they are downloaded separately and are not included in this repository.

## Create and review a Body v4 persona

Build the example with its sample assets, configure the [private receiver](tools/persona/README.md) and set EXPO_PUBLIC_PERSONA_ORIGIN to its trusted HTTPS origin before starting Metro. Leave it unset to run the bundled mannequin. Connect with your receiver key, choose Create from photos, select JPEGs from Files and answer Gender, which picks male or female hands toned to your own skin. Check the review image before saving. Only saved captures can be opened in 3D. Disconnect clears the credential and selection in memory.

The example cycles between fitted expressions and six OpenXR-derived targets, including a blink, a smile, speech poses and tongue extension. The head, eyes and finger movements are scripted through `rig.commitFrame`. Template hands are hidden by default.

An avatar loaded with `Avatar.load` is driven by live tracking, a speech track and an app pose through one native `AvatarDriver`; see [Driving an avatar](docs/spatial-persona.md).

```ts
const driver = avatar.createDriver({ speechTrack: { frames, framesPerSecond: 30 } });
driver.update({ timeSeconds, face: trackedFaceOrUndefined, pose: { rotations: jointAxisAngles } });
driver.reset(); // on seek or disconnect
```

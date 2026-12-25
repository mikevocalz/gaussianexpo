# GaussianExpo

Gaussian splat personas for React Native: a head, bust and hands that follow
[GNM Body v4](https://github.com/google/GNM), drawn natively with Metal and Vulkan.

![A mannequin made of 200,000 splats, at rest and posed by GNM](docs/persona.jpg)

The engine is Rust and has no React Native dependency. [Nitro v1](https://github.com/margelo/nitro/tree/v1)
connects it to JavaScript. Expo SDK 59 apps use it through a development build. It contains no Expo
module, WebView or WebGL.

## Use

```tsx
import { GaussianScene, GaussianView, GnmRig } from 'gaussianexpo';

const scene = await GaussianScene.load(spzFile);
const rig = await GnmRig.load(gnmpackFile);
await scene.bindToRig(rig);

// Every frame. One buffer can be reused.
rig.setExpression(expression.buffer); // 383 floats
rig.setRotations(rotations.buffer); // 64 joints, 3 floats each

<GaussianView style={{ flex: 1 }} scene={scene} />;
```

Files are `ArrayBuffer`s, so they can come from anywhere. [`example/src/persona.ts`](example/src/persona.ts)
loads them from the app bundle and animates them.

- `scene.bindToRig` expects a splat cloud in GNM's rest pose. Pass an `alignment` to scale, turn and move
  it there first. The promise gives the largest distance from a splat to the surface, which shows whether
  the alignment is right.
- `scene.setRegionOpacity('left-hand', 0)` hides a hand while it is not tracked.
- `GaussianView` also draws scenes that have no rig.

### Move it off the JavaScript thread

A rig can be used from any [Worklets](https://docs.swmansion.com/react-native-worklets/) runtime, so a busy
JavaScript thread does not stop the persona. `gaussianexpo` does not depend on Worklets; install it in your app.

```ts
import { scheduleOnUI } from 'react-native-worklets';

scheduleOnUI(() => {
  'worklet';
  const rotations = new Float32Array(rig.jointNames.length * 3);
  requestAnimationFrame(function draw(time) {
    // Fill `rotations` for this frame.
    rig.setRotations(rotations.buffer);
    requestAnimationFrame(draw);
  });
});
```

The example does this with [Bundle Mode](https://docs.swmansion.com/react-native-worklets/docs/bundleMode/setup/),
set up in its [`babel.config.js`](example/babel.config.js) and [`metro.config.js`](example/metro.config.js). It
uses Worklets 0.15, which needs no Metro patches. Expo SDK 59 suggests 0.14.1, so the example leaves
Worklets out of Expo's version check.

## How it works

| Crate | Does |
| --- | --- |
| [`gaussian-core`](crates/gaussian-core) | Splat model, camera, depth sorting |
| [`gaussian-io`](crates/gaussian-io) | Decodes PLY, SPZ 2 to 4 and `.splat`, as untrusted input |
| [`gaussian-gnm`](crates/gaussian-gnm) | Evaluates GNM Body v4 and binds splats to its surface |
| [`gaussian-render`](crates/gaussian-render) | Draws with Metal and Vulkan through [wgpu](https://wgpu.rs) |
| [`gaussian-engine`](crates/gaussian-engine) | Scenes, rigs, views and the C ABI |

Each splat is attached to its nearest GNM triangle, in that triangle's own frame. When GNM moves, the
splat keeps its place, rotation and size relative to the triangle, and its view-dependent colour turns
with it. GNM therefore owns the anatomy and the splat cloud owns the appearance, whichever model
reconstructed it.

`GaussianScene` and `GnmRig` are C++ HybridObjects shared by both platforms. The view is Swift and Kotlin,
and draws on its own thread. Other native code can use the C ABI in
[`gaussian_engine.h`](cpp/GaussianEngine/gaussian_engine.h) directly.

## The GNM rig file

Apps load a `.gnmpack`: GNM Body cropped to the bust and hands, with edges that fade out.

```sh
npm run gnm:fetch                  # downloads GNM Body and builds the example's files
cargo run --release -p gaussian-gnm --features npz --bin gnm-pack -- \
  .cache/gnm_body.npz persona.gnmpack --bake-identity average
```

Baking an identity gives 13.5 MB. Without `--bake-identity`, the file is 54 MB and `rig.setIdentity` can
change the person's shape at run time. The rig keeps GNM's joint and expression order, so parameters for
the full body still apply.

## Develop

You need Rust, Node 22.13 or newer, and [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) with an NDK for
Android or Xcode 27 or newer for iOS, because Nitro v1 needs Swift 6.4.

```sh
npm install
npm run gnm:fetch
npm run build                      # TypeScript
npm run build:android              # Rust engine into android/libs
npm run build:apple                # Rust engine into GaussianEngine.xcframework

cd example
npm install                        # copies the package, so repeat it after a change
npm run android                    # or: npm run ios
```

Nitro v1 and this package build for iOS with Swift Package Manager only. `npm run ios:setup` in the example
shows how to switch an Expo app to it. It needs [CocoaPods](https://cocoapods.org) once, to take the
CocoaPods build steps out of the project that Expo generates.

- `npm test` runs the engine's tests. The renderer's need a Vulkan or Metal device; Mesa's lavapipe works.
- `npm run specs` regenerates the Nitro bindings, and `npm run header` the C header. CI fails if either is stale.
- `cargo run --release -p gaussian-engine --example snapshot -- <splats> <out-prefix> [rig]` renders PNGs
  without a window.

On Android, Nitro v1 nightly.145 does not compile against React Native 0.89 on its own. Copy
[`with-nitro-folly-flags.js`](example/plugins/with-nitro-folly-flags.js) into your app until Nitro fixes it.

Nitro v1 is a pre-release, so its version is exact. `nitro-core`, `nitrogen` and
`react-native-nitro-modules` must match.

## Limits

- It does not reconstruct people from photos. It draws and animates a cloud that another tool made.
- It does not track faces or hands, or turn speech into expressions. An app supplies GNM parameters.
- It draws one flat view. Stereo rendering for headsets is not implemented.
- KSplat, SOG and SuperSplat's compressed PLY are not supported.
- Frame rate has not been measured on real phones.

## License

[MIT](LICENSE). GNM and its weights are Google's, under
[Apache-2.0](https://github.com/google/GNM/blob/main/LICENSE), and are not part of this repository.

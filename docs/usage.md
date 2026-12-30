# Usage guide

The runtime path is: read bytes, decode a splat cloud, optionally load a GNM rig, bind the cloud, render it, and update rig parameters.

## 1. Read asset bytes

The public loaders accept ArrayBuffer. The Expo example uses expo-asset and expo-file-system:

~~~ts
import { Asset } from 'expo-asset';
import { File } from 'expo-file-system';

async function readBundledAsset(moduleId: number): Promise<ArrayBuffer> {
  const asset = await Asset.fromModule(moduleId).downloadAsync();
  if (!asset.localUri) throw new Error('Asset did not resolve to a local file');
  return new File(asset.localUri).arrayBuffer();
}
~~~

See [example/src/persona.ts](../example/src/persona.ts) for the full loader.

## 2. Decode a cloud

~~~ts
import { GaussianScene } from 'gaussianexpo';

const bytes = await readBundledAsset(require('./assets/person.splat'));
const scene = await GaussianScene.load(bytes, {
  format: 'splat', // headerless format must be specified
  upAxis: 'y-up',
});

console.log({
  splats: scene.splatCount,
  skipped: scene.skippedCount,
  shDegree: scene.shDegree,
  min: scene.min,
  max: scene.max,
});
~~~

Supported formats: binary PLY, SPZ v2–v4, and headerless 32-byte .splat. PLY and SPZ can be detected. Axis conversion applies to PLY and .splat; SPZ carries its own axis convention. The default for PLY and .splat is y-down.

## 3. Load and bind the GNM rig (optional)

~~~ts
import { GnmRig } from 'gaussianexpo';

const rigBytes = await readBundledAsset(require('./assets/person.gnmpack'));
const rig = await GnmRig.load(rigBytes);
const binding = await scene.bindToRig(rig);
console.log('max splat-to-surface distance (metres):', binding.maxDistanceM);
~~~

The cloud must represent the GNM model's rest pose. If scale, orientation or origin differs, use this form instead:

~~~ts
const aligned = await scene.bindToRig(rig, {
  scale: 1,
  rotation: { x: 0, y: 0, z: 0, w: 1 },
  translation: { x: 0, y: 0, z: 0 },
});
~~~

Alignment applies scale, quaternion rotation, then translation. `maxDistanceM` is a diagnostic; a large value usually means the coordinate spaces do not match. There is no universal pass/fail threshold.

Bind after setting a non-baked identity. If identity changes later, bind again so the attachment matches the new rest shape. Wait for the binding promise before changing identity or binding again.

## 4. Render

~~~tsx
import { GaussianView } from 'gaussianexpo';

<GaussianView
  style={{ flex: 1 }}
  scene={scene}
  onReady={() => console.log('first frame presented')}
  onError={(message) => console.error('Gaussian renderer:', message)}
/>
~~~

The view is transparent behind the splats. Without a camera it frames the scene from the front. See [Camera in the API reference](api-reference.md#camera). A cloud without a rig can be rendered directly.

## 5. Pose and animate

Parameter buffers contain 32-bit floats. `commitFrame` copies its input, so reuse typed arrays rather than allocating new ones each frame. It sets everything you pass under one lock, so the renderer never draws a new expression on an old pose. Fields you leave out keep their last value.

~~~ts
const rotations = new Float32Array(rig.jointNames.length * 3);
const expression = new Float32Array(rig.expressionCount);

// One bone-aligned axis-angle triplet per joint, in radians.
rotations.set([0.1, 0, 0], 0);
rig.commitFrame({
  expression: expression.buffer,
  rotations: rotations.buffer,
  translation: { x: 0, y: 0, z: 0 },
});
~~~

Use rig.jointNames to map names to offsets; joint index i begins at i * 3. Translation is in metres. Read counts from the loaded model rather than hardcoding them.

To keep animation running while JavaScript is busy, use React Native Worklets and schedule the loop on its UI runtime. Worklets is optional, not a GaussianExpo dependency. The example demonstrates Bundle Mode, scheduleOnUI, createSynchronizable and a stoppable requestAnimationFrame loop in [persona.ts](../example/src/persona.ts).

## 6. Fade body regions

~~~ts
binding.setRegionOpacity('left-hand', 0);   // hide
binding.setRegionOpacity('left-hand', 0.5); // half opacity
binding.setRegionOpacity('left-hand', 1);   // show
~~~

`binding.availableRegions` lists the regions the rig has; a head-only rig has only bust. Opacity is clamped to 0–1. This controls visibility only; it does not perform tracking. After `rig.setIdentity` or another `bindToRig`, the old binding is stale and throws `E_BINDING_STALE`: use the new one.

## Lifecycle notes

- Keep a strong reference to GaussianScene while it is displayed.
- Keep GnmRig alive while a scene is bound to it.
- Handle rejected load and bind promises.
- Do not update identity while a bind is in progress.
- Reuse parameter buffers; setters copy supplied bytes.
- The renderer skips unchanged frames; update camera, scene or rig state to trigger new output.

### Drive named facial controls without changing identity

A rig already evaluates geometry from its cached neutral identity mesh. After setting its
identity and binding your scene, compile an expression controller once for that rig. Supply
**neutral-relative coefficient deltas calibrated to the exact GNM model used by the rig**.
A matching coefficient count alone does not establish basis compatibility. Channel names below
are app-defined, not an official mapping from another tracker or the FlexAvatar++ weights.

```ts
import { createExpressionController } from 'gaussianexpo';

const face = createExpressionController(rig, {
  targets: {
    jawOpen: calibratedJawDelta,
    cheekRaise: calibratedCheekDelta,
    blinkLeft: calibratedBlinkLeftDelta,
  },
});

face.apply({ jawOpen: 0.35, blinkLeft: 0.8 });
face.reset(); // call when tracking stops; leaves supplied identity and pose alone
```

Each update is absolute: omitted channels are zero, so values never accumulate between
frames. Invalid weights and malformed profiles are rejected before reaching the rig. An
optional neutral expression can be supplied; otherwise the profile uses zero coefficients.
Use one driver for a rig at a time. This helper does not infer a mapping or fit/retexture
a capture, and it is not a learned deformation model.

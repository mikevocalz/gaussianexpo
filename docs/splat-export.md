# Splat export for other renderers

`GaussianView` draws one persona into one native view. An XR app that already renders its scene, such as one built on Viro, needs the persona inside that scene, in stereo. The splat export gives that app's own splat pass the posed splats each frame. GaussianExpo still loads, binds and drives the persona (tracking, speech, idle motion), and the app's renderer draws it.

```
JavaScript                       Native, in the app's renderer
Avatar.load ─► scene.id ───────► api->create(scene.id)
avatar.createDriver              every frame:
driver.update(input)               api->write(placement) ─► GPU storage buffer ─► sort ─► draw
```

## Find the API

GaussianExpo's engine symbols are private to its shared library. One exported function returns a versioned table of the export functions. Find it at run time, so that GaussianExpo stays an optional dependency of your module:

```cpp
#include <dlfcn.h>
#include "GaussianExpoSplatApi.h" // node_modules/gaussianexpo/cpp

const GaussianExpoSplatApi* findSplatApi() {
#if defined(__ANDROID__)
  void* library = dlopen("libGaussianExpo.so", RTLD_NOW | RTLD_NOLOAD);
#else
  void* library = RTLD_DEFAULT;
#endif
  auto get = library ? reinterpret_cast<GaussianExpoSplatApiGetter>(dlsym(library, GAUSSIANEXPO_SPLAT_API_SYMBOL)) : nullptr;
  return get ? get(GAUSSIANEXPO_SPLAT_API_VERSION) : nullptr;
}
```

`RTLD_NOLOAD` finds the library that React Native already loaded. A null table means GaussianExpo is missing, or it speaks a different version of the table. Add `node_modules/gaussianexpo/cpp` to your include path; the header also includes `GaussianEngine/gaussian_engine.h` from there.

## Export a scene

Pass `scene.id` from JavaScript to your native module. For an avatar, that is the id of `avatar.scene`.

```cpp
GaussianSplatExport* handle = nullptr;
uint32_t count = 0;
if (api->create(sceneId, &handle, &count) != GaussianStatus_Ok) {
  log(api->last_error()); // for example "[E_RELEASED] scene was already released"
}
std::vector<GaussianWorldSplat> splats(count);

// Each frame, on one thread:
const GaussianWorldPlacement placement{{0.0f, 1.5f, -1.5f}, 1.0f, {0.0f, 0.0f, 0.0f, 1.0f}};
bool written = false;
api->write(handle, &placement, splats.data(), splats.size(), &written);
if (written) {
  upload(splats); // for example glBufferSubData into the splat storage buffer
}

// When the persona leaves the scene:
api->destroy(handle);
```

- **Lifetime.** The export keeps the scene alive, as a view does, so JavaScript may dispose the avatar first. Destroy every export you create.
- **Driving.** Writing solves the scene's `AvatarDriver`, as rendering a view does. Keep calling `driver.update` from JavaScript. Tracked channels win, and idle motion fills the rest.
- **Skipping.** `write` copies nothing and sets `written` to false when the scene, its binding, its region fades, its rig's pose and the placement are all unchanged since the last write. Call `invalidate` after moving to a new buffer.
- **Threads.** Use one export from one thread at a time. Exports of different scenes, or several exports of one scene, may run on different threads.
- **Errors.** Every function returns a `GaussianStatus` and leaves a coded message in `last_error` for the calling thread. A failed write writes nothing.

## Expression only

A renderer that deforms splats on the GPU itself, for example from a baked per-splat expression basis, needs only the driver's solved weights, not every splat. `expression` copies the bound rig's expression coefficients after the driver solved: tracked channels first, then speech, then idle blinks and eye movement.

```cpp
float weights[68];
uint32_t count = 0;
if (api->expression(handle, weights, 68, &count) == GaussianStatus_Ok) {
  uploadExpression(weights, count); // a few hundred bytes a frame
}
```

On `head-v4` the weights are the 68 OpenXR face channels in order. An unbound scene, or a buffer shorter than the rig's expression, fails with `E_INVALID_ARGUMENT` and writes nothing. Joint rotations (head turn, arms and hands) are not part of this. Use `write` when the persona's head or body must move.

## Placement

`GaussianWorldPlacement` puts the scene's origin at `position`, turned by the unit quaternion `rotation` (x, y, z, w) and scaled uniformly by `scale`. Engine space and world space are both +Y up and +Z back, in metres, as in OpenGL and Viro. A bound persona faces +Z in engine space, so the identity rotation turns it toward a viewer standing on +Z. A null placement leaves the splats in engine space.

## Splat layout

`GaussianWorldSplat` is 64 bytes, four `vec4`s, ready for a `std430` storage buffer:

| Bytes | GLSL | Meaning |
| --- | --- | --- |
| 0–15 | `vec4 position` | Center in world space, metres. `w` is 0. |
| 16–31 | `vec4 scale` | Standard deviation along each local axis, metres, **linear**. `w` is opacity. |
| 32–47 | `vec4 rotation` | Unit quaternion (x, y, z, w). |
| 48–63 | `vec4 color` | Degree-zero colour premultiplied by opacity: (r·a, g·a, b·a, a). |

A splat on a collapsed triangle, or in a region faded to zero, has opacity 0. Your shader should discard splats below its alpha cutoff. View-dependent colour (spherical harmonics above degree 0) is not exported.

## Cost

Every write poses and copies every splat. On an Apple M6 host, posing 150,000 splats takes about 3.2 ms, measured by `npm run bench` (`place`). Writing adds a copy of 64 bytes per splat, so 150,000 splats are 9.6 MB per write. Two personas at 150,000 splats each, posed at 72 Hz, upload about 1.4 GB/s. Keep call personas small (head and upper body), write from a worker thread when your renderer allows it, and measure on the headset. No headset or phone measurements exist yet.

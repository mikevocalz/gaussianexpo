# ADR 0001: Public API shape

Status: accepted, not yet implemented. Recorded 2026-12-30 at the end of Phase 0 of [the API redesign](../../prompts/API_DESIGN_V1.md).

## Context

The TypeScript surface grew one feature at a time. `main` has two loaders (`loadAvatarBundle`, `loadHeadAvatar`), six ways to write to a rig, errors that reach JS as plain strings, and policy (splat caps, SHA-256) in JS. The Rust engine underneath is sound. This record fixes the decisions so the redesign does not reopen them.

## Decisions

| # | Question | Decision | Basis |
| --- | --- | --- | --- |
| D1 | `capture/` uses Nitro 0.37.2, not v1 | Separate app and binary, the only exception to the Nitro v1 rule. Never imported by the library or `example/`. | VisionCamera 5.2.5 is the latest release, and its bindings need a header this v1 build lacks ([GUIDED_CAPTURE.md](../GUIDED_CAPTURE.md)). Re-test at each VisionCamera release. |
| D2 | Two capture flows | Keep both. Guided Head v4 is the destination. Remove the photo-picker flow once guided capture is verified on a physical phone. | Neither is verified on hardware. |
| D3 | Can `<GaussianView>` take the scene object natively? | No. The `scene` prop stays in React and passes the numeric ID. `id` is `@internal`. | Nitrogen: "Cross-language HybridObject references are currently supported only in C++ APIs." |
| D4 | One call per frame | `rig.commitFrame({ expression?, rotations?, translation? })`. Omitted fields keep their last value. Per-frame setters are deleted. `setIdentity` stays. | Nitrogen generates the struct with optional `ArrayBuffer` fields. Buffers are borrowed, so the engine copies once under one lock. |
| D5 | Error codes | Native messages start with a stable code, `[E_CLOUD_TOO_LARGE] ...`. `getGaussianErrorCode(error)` reads it. The view uses `onError(error: Error)`. | Nitro v1 carries only a message into JS and prefixes the method name on synchronous calls, so the code is parsed anywhere in the message. |
| D6 | Cancelling a load | Not supported. If the screen has gone, dispose the result when it arrives. | Decode has no cancellation point, and `AbortSignal` is not a Nitro type. |
| D7 | Loaders | One `loadAvatar(source, options)`. The cloud worker's approved-avatar fetch becomes a `BundleSource`. The TypeGPU reducer takes the generated manifest type. | The v1 manifest is checked in four places today. |
| D8 | Bundle format | Stay on v1. The profile comes from the loaded rig: 68 expressions and 4 joints is `head-v4`, 383 and 64 is `body-v4`, anything else is rejected. | The manifest already pins the rig by SHA-256. A basis digest waits for v2. |
| D9 | SHA-256 | Hashed in Rust with `sha2`. The `sha256` callback leaves `BundleSource`. | The engine already receives the bytes. `sha2` is the one approved new dependency. |
| D10 | Drivers | One native driver, with the precedence below. It replaces `createPersonaDriver`, `createSpatialPersonaDriver`, `createExpressionController`, `createBodyV4GazeWriter`, `expressionTrack` and `createHeadSpeechPlayer`. | The precedence is what `spatialPersona.ts` does today. |
| D11 | GPU failure | Recreate the view once. If that fails, report `E_GPU_LOST` and stay stopped until `scene` changes or the view remounts. | Bounded, and the app is told. |
| D12 | Exports added by the cloud worker and colocated speech PRs | Land now, replace in this redesign. | The package is unreleased at 0.1.0. |
| D13 | Ava256 data | Offline research only. No weights, derived assets or bundles from it in a release. | Licence is CC BY-NC 4.0 ([research plan](../ava256-research-integration.md)). |

### Driver precedence

| Channel | Order |
| --- | --- |
| Face | Tracked value, then speech at `timeSeconds`, then neutral. Per channel, so an explicit zero wins. |
| Eyes | Gaze, then supplied pose |
| Fingers | Tracked hand, then supplied pose, then neutral |
| Head, neck, wrists | Supplied pose, then neutral |

While a driver exists it is the only writer, and `commitFrame` throws `E_RIG_OWNED`. `timeSeconds` must increase; call `reset()` after a seek.

## Call sites

These use the target API. None of it exists yet.

### Load and show

```tsx
const source: BundleSource = {
  manifest,
  read: (path, expectedBytes) => readBundleFile(root, path, expectedBytes),
};
const avatar = await loadAvatar(source, { target: 'androidXR', maxSplatCount: 300_000 });

<GaussianView
  scene={avatar.scene}
  accessibilityLabel="Avatar of the signed-in user"
  onError={(error) => report(getGaussianErrorCode(error))}
/>;
```

Integrity, profile and budget checks happen natively. The app supplies bytes only.

### Live tracking with speech

```ts
const driver = avatar.createDriver({
  speechTrack: { frames: visemeFrames, framesPerSecond: 30 },
  handBindings,
});

function onTrackingSample(sample: TrackingSample) {
  driver.update({
    timeSeconds: sample.timeSeconds,
    face: sample.face,
    gaze: sample.gaze,
    hands: sample.hands,
  });
}

function onSeek() {
  driver.reset();
}
```

The speech track is uploaded once and sampled natively. JS passes tracking samples, not solved joints. On `head-v4`, `avatar.binding.setRegionOpacity('left-hand', 0)` throws `E_REGION_UNAVAILABLE`.

### Failure and cleanup

```ts
let cancelled = false;
loadAvatar(source, options).then(
  (avatar) => {
    if (cancelled) return avatar.dispose();
    useAvatarStore.setState({ avatar });
  },
  (error) => {
    const code = getGaussianErrorCode(error);
    useAvatarStore.setState({ failure: code ?? 'E_UNKNOWN' });
  },
);

return () => {
  cancelled = true;
  useAvatarStore.getState().avatar?.dispose();
};
```

A failed load disposes its own native objects before rejecting. `avatar.dispose()` releases the driver, binding, rig and scene in that order. There is no cancellation (D6).

## Consequences

- Every rename is listed in `CHANGELOG.md` with no compatibility shims.
- `capture/` keeps its own Nitro line until VisionCamera supports v1.
- Adding a runtime dependency beyond `sha2`, or changing the v1 bundle format, needs a new decision.

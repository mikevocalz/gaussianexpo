# Findings re-check after Phase 0

Re-checked 2026-12-30 against `main` after #24, #25, #26, #22 and #23 merged. [API_DESIGN_V1.md](API_DESIGN_V1.md) section 5 cites lines from `7298b4f`; this file has the current locations. Evidence: **host** (read from source; nothing here was run on a device).

None of the cited files under `crates/`, `apple/`, `android/` or `cpp/` changed in Phase 0. Phase 0 added three exports that the findings predicted:

- `fetchApprovedAvatar`, `src/ApprovedAvatar.ts:9` (#23)
- `prepareHeadForBudget`, `packages/avatar-gpu/index.ts:88`, plus `loadBudgetedHead`, `packages/avatar-gpu/native.ts:7` (#26)
- `createHeadSpeechPlayer`, `src/performance.ts:46` (#25)

| ID | Verdict | Location now | Notes |
| --- | --- | --- | --- |
| F1 | holds | `src/performance.ts:30-31`; `crates/gaussian-engine/src/rig.rs:48-61,84-96` | Separate `pending()` locks per setter. No combined commit, no cross-thread test. |
| F2 | holds | `packages/avatar-audio/index.ts:123`; `src/performance.ts:50-53` | `expressionTrack` still requires 383. `createHeadSpeechPlayer` requires exactly 68, hard-coded, not derived from the rig. |
| F3 | holds | `apple/LayerRenderer.swift:79-83`; `android/src/main/java/com/margelo/nitro/gaussianexpo/RenderThread.kt:98-101` | Apple creates the view only in init. Android rebuilds on the next surface `attach()`, but the app is never told. |
| F4 | holds, wider | `src/AvatarStudio.ts:45-54`; `src/avatarBundle.ts:101-106`; `example/src/guided/session.ts:86-91` | New: `approve()` resets state and drops the preview scene and rig without `dispose()`. |
| F5 | holds | `crates/gaussian-engine/src/scene.rs:100-107`; `src/specs/GaussianScene.nitro.ts:74-77` | Last bind to finish wins. |
| F6 | worse | `src/avatarBundle.ts`; `src/AvatarStudio.ts:35-43`; `src/ApprovedAvatar.ts:18-28`; `packages/avatar-gpu/index.ts:91-93`; `cloud/reconstruction/src/lib.rs:34-56` | Five v1 manifest checks with different limits. `fetchApprovedAvatar` casts `JSON.parse` output to the manifest type and never checks `alignment`. |
| F7 | worse | `src/performance.ts:17,46`; `packages/avatar-audio/index.ts:115`; `example/src/guided/Studio.tsx:14-18` | Seven writers. The example also calls `rig.setExpression` from a 100 ms `setInterval` on `Date.now()`, while `createHeadSpeechPlayer` assumes 30 fps on the audio clock. |
| F8 | holds | `docs/ARCHITECTURE.md:66`; `src/spatialPersona.ts`; `crates/gaussian-engine/Cargo.toml:13-18` | No `'worklet'` in `src`. `gaussian-xr` is still not a dependency. |
| F9 | holds | `src/specs/GaussianScene.nitro.ts:80` | |
| F10 | holds | `crates/gaussian-engine/src/ffi.rs:37-41,166`; `cpp/EngineError.hpp:11`; `src/GaussianView.tsx:13` | |
| F11 | holds | `src/index.ts:25-36` | |
| F12 | holds | `src/GaussianView.tsx:5` | |
| F13 | holds | `crates/gaussian-engine/src/ffi.rs:562`; `apple/LayerRenderer.swift:98`; `android/src/main/cpp/EngineView.cpp:73` | |
| F14 | worse | `src/avatarBundle.ts:73`; `packages/avatar-gpu/index.ts:92`; `example/src/guided/session.ts:72-73` | Caps now also at 400k/1024 in avatar-gpu and 150000 in the example. All new paths take host SHA-256. |
| F15 | worse | `docs/api-reference.md:3-11` | 3 of 12 runtime exports documented. |
| F16 | holds | `tests/` | `fetchApprovedAvatar` and `prepareHeadForBudget` have tests. `loadHeadAvatar` still has none. |
| F17 | wider | `package.json:46`; `ci.yml`, `cloud-reconstruction.yml`, `guided-capture.yml` | JS tests now spread over three workflows. |
| F18 | worse | `packages/avatar-gpu/package.json`; `packages/avatar-gpu/README.md:19` | A second private raw-TS package that the docs tell apps to import. |
| F19 | worse | `persona-*.yml`; `cloud-reconstruction.yml:10`; `guided-capture.yml:10` | `checkout@v4`, `@v6` and `@v7` all in use. |
| F20 | sharper | `README.md:116,129` | `main` now contains guided capture and cloud head reconstruction. |
| F21 | holds | `crates/*/Cargo.toml` | No benchmarks. |

## Still present from "What to keep"

Panic guard `ffi.rs:147`; IDs never reused `registry.rs:8`; non-waiting setters `rig.rs:84-86`; unchanged-frame early return `view.rs:124`; generated-header check `ci.yml:52`; golden tests `crates/gaussian-gnm/tests/golden.rs`; moving-persona screenshot check `scripts/smoke-ios.sh:65-70`.

## Added to existing findings

- F4: the guided approval flow leaks the preview scene and rig.
- F6: `fetchApprovedAvatar` trusts the manifest shape, and its test passes `sha256: null`.
- F6: `loadBudgetedHead` skips reduction at or under budget, and `prepareHeadForBudget` checks hashes only when it reduces. Both end in `loadHeadAvatar`, so the head is verified, but under different count limits.
- F7: the example's review playback does not use the speech player it ships beside.

## CI note

On 2026-12-29 and 2026-12-30, every red `iOS app` result on `main` and on the Phase 0 PRs was a cancellation before the first step ran. They came from either `cancel-in-progress` during back-to-back merges or a long wait for an `xcode-27` runner. Each one passed on re-run in 16 to 20 minutes.

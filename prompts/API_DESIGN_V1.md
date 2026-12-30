# GaussianExpo: public API redesign and code-quality pass

Repo: https://github.com/mikevocalz/gaussianexpo
Audited at `main` = `7298b4f` (2026-12-29). Suggested home: `prompts/API_DESIGN_V1.md`.

You are redesigning the public API of a Nitro v1 package that renders and drives Gaussian-splat personas (bust and hands) through a Rust engine. The engine is in good shape. The TypeScript surface grew one feature at a time and now has overlapping loaders, overlapping drivers and undocumented exports. Give it one coherent shape and fix the defects in section 5.

**Work in this order. Phase 0 (section 4) comes before everything else: no API work, fixes or new features start until its exit gate passes.** The design decisions are already made there, so do not reopen them unless the code proves one wrong.

## 1. Rules

1. Re-read every file cited here before changing it. If a line has moved or a finding no longer holds, say so and drop it.
2. No invented APIs. Cite the installed source file and symbol for each Nitro, Expo or wgpu call.
3. Native code is Rust, bridged with Nitro v1 HybridObjects. No Expo Modules. Expo SDK 59.
4. Specs first: edit `src/specs/*.nitro.ts`, run `npm run specs`, commit the generated output, then write native implementations.
5. Zustand for all app state. No `useState` or `useReducer`. (The repo has none today. Keep it that way.)
6. Dependencies at the latest npm release. The library and `example/` stay on the Nitro 1.0.0 nightly line, with every Nitro package on the same build. `capture/` is the one exception (D1).
7. No stubs, placeholder data, assertion-free tests or comments that narrate the code.
8. Label evidence as **device**, **simulator/emulator**, **host test** or **unverified**. No physical-device run exists yet.
9. Trace a failing check to its cause and fix it. Do not only re-run it.

## 2. Skills: load these before writing any code

Every PR uses the always-on skills plus the ones for its phase. Read each `SKILL.md` first. In the PR, record the source, commit and the decision it changed. A PR with no skills table is not ready for review.

### Always on, in every PR including Phase 0

| Skill | Why | Source |
| --- | --- | --- |
| Margelo `api-design` and `build-nitro-modules` | Public API and Nitro rules | https://github.com/margelo/react-native-skills/tree/main/skills |
| Margelo native skills: `cpp`, `swift`, `kotlin` | Any native file touched | same |
| Callstack `react-native-best-practices` | Measured performance, native memory, threading | https://github.com/callstackincubator/agent-skills |
| `no-ai-slop` | Last pass on docs, comments, commit messages and PR text | https://github.com/petergyang/no-ai-slop |
| everything-claude-code `verification-loop` | Gate log before asking for review | https://github.com/WorldFlowAI/everything-claude-code |
| `code-review` | Findings with severity on the final diff | Bundled with Claude Code |

### Skills by phase

| Phase | Add these |
| --- | --- |
| 0. Settle the open PRs | `github-actions`; `react-native-vision-camera` for #22; `security-review` for #22 and #23 (face media, tokens); Software Mansion audio for #25; `typegpu` and `webgpu-specs` for #26; `rust-skills` for #23 |
| 1. Specs | `api-design`, then `build-nitro-modules` |
| 2. P0 fixes | `tdd-workflow`, `rust-skills`, `rust-best-practices`, `swift`, `kotlin` |
| 3. Errors, binding, loader | `rust-best-practices`, `cpp`, `security-review` |
| 4. Native driver | `cpp`, `rust-skills`, Software Mansion multithreading and jsi |
| 5. View | `swift`, `kotlin`, `accessibility-review` |
| 6. App and UX | The full UX sequence, Mobbin per screen, `expo-native-ui`, `frontend-design`, Vercel `react-native-skills` |
| 7. Docs, packaging, CI | `create-react-native-library`, `github-actions`, `writing-user-docs` |

### Install

```sh
npx skills add margelo/react-native-skills
npx skills add callstackincubator/agent-skills --skill '*'
npx skills add software-mansion-labs/skills --skill typegpu
npx skills add expo/skills --skill '*'
npx skills add leonardomso/rust-skills
npx skills add apollographql/skills@rust-best-practices
npx skills add vercel-labs/agent-skills
npx skills add petergyang/no-ai-slop --skill no-ai-slop
npx skills add WorldFlowAI/everything-claude-code
```

- **Name clash:** Callstack and Software Mansion both publish a skill called `react-native-best-practices`. Install Callstack's. Read Software Mansion's from a clone, so that one does not overwrite the other.
- **Install scope:** ask before committing installed skill files to the repo.
- **UX skills:** `user-research` to `design-critique` in the UX table are Claude chat plugins, not installable from these repos. Follow the procedure by hand and record "procedure followed, skill not installed". `frontend-design` is in Claude Code's official plugin marketplace.
- **Conflicts:** the rules in section 1 win over any skill. For example, ignore advice to use `useState` or Expo Modules.

The tables below give the output each skill must produce. Commits are the heads on 2026-12-30.

### Native and API

| Skill | Required output | Source |
| --- | --- | --- |
| Margelo `api-design` | Three call sites, then a rule-by-rule table for every export | https://github.com/margelo/react-native-skills/tree/main/skills (`d774c5108c38`) |
| Margelo `build-nitro-modules` | Spec diff, ownership table and threading table | same |
| Margelo `cpp`, `swift`, `kotlin` | Conformance notes per native file touched | same |
| Margelo `react-native-vision-camera` | Capture review for `capture/` only | same |
| `rust-skills` | Findings by rule ID for each crate touched | https://github.com/leonardomso/rust-skills (`0e94a9e517cb`) |
| Apollo `rust-best-practices` | Error and FFI review | https://github.com/apollographql/skills (`7bb647573781`) |
| wgpu `webgpu-specs` | Citations for limits and device loss | https://github.com/gfx-rs/wgpu/tree/trunk/.claude/skills (`dad2cf12e79c`) |
| Software Mansion `react-native-best-practices` (audio, multithreading, jsi) | Thread map for one driven frame | https://github.com/software-mansion-labs/skills (`c957b4e0874e`) |
| Software Mansion `typegpu` | Review of PR #26 | same |
| Callstack `react-native-best-practices` | Before and after numbers for frame time and load | https://github.com/callstackincubator/agent-skills (`59e9d17446a2`) |
| Callstack `create-react-native-library`, `github-actions` | Workspace and CI plan | same |
| Callstack `writing-user-docs` | API reference and usage guide review | same |
| Vercel `react-native-skills` | Component and rendering review of the example app | https://github.com/vercel-labs/agent-skills (`18e8440f8e9e`) |
| Expo `expo-dev-client`, `expo-upgrade`, `expo-native-ui` | SDK 59 build notes and native UI review | https://github.com/expo/skills (`759923e0f388`) |
| everything-claude-code `tdd-workflow`, `verification-loop`, `security-review` | Failing test per P0, gate log, review of untrusted bundle input | https://github.com/WorldFlowAI/everything-claude-code (`432485ba6b92`) |
| `no-ai-slop` | Final pass with zero open findings on docs, comments and PR text | https://github.com/petergyang/no-ai-slop (`000650b15698`) |

three.js skills: not applicable. The renderer is wgpu and the repo has no three.js. Add them if that changes.

### UX and design, in this order

| Skill | Required output |
| --- | --- |
| `user-research` | Two audiences: the developer integrating the package and the person being captured. Top tasks and failure points for each. |
| `design-handoff` | State table for connect, capture, upload, fit, review, library and viewer |
| `design-system` | Tokens replacing the hex values repeated in `App.tsx`, `Companion.tsx` and `Capture.tsx` |
| `ux-copy` | Every prompt and error. Raw `String(error)` must not reach the screen. |
| `accessibility-review` | Screen-reader pass, including the avatar view, busy states and touch targets |
| `design-critique` | Critique of each screen from screenshots |
| `code-review` | Findings with severity on the final diff |
| `frontend-design` | Final screens. `Capture.tsx` still uses the stock `Button`. |

### Mobbin, per screen

Take structure and states, not styling. Search again for any screen not covered.

| Screen | Reference | Take from it |
| --- | --- | --- |
| Capture | [Messenger, verification selfie](https://mobbin.com/flows/d520de00-056d-4fcc-a2d4-a313c57e4a60) | One oval guide and one instruction |
| Consent before upload | [Lovi, scanning face](https://mobbin.com/flows/14635960-2a9b-44de-ae51-e1b4b5d42591) | A separate choice for photo processing, with an equal decline |
| Upload and fit | [Tinder, verifying profile](https://mobbin.com/flows/717657be-043c-45a5-be1d-9702d1ea4596) | A named upload stage with progress |
| Fit failed | [Noom, completing a face scan](https://mobbin.com/flows/b355a1f8-ed03-48fb-b9d9-95e2bb9d30bc) | Plain failure screen with one retry |
| Review | [Gemini, your avatar](https://mobbin.com/screens/087a6fe2-11d5-4ffe-a7f3-931c9bcbb28a) | Retake, use and delete together, with who can use it |
| Library and 3D viewer | Not found yet | Search before designing |

## 3. Roster

These people and studios set the bar and supply the primary sources. They are lenses for review, not contributors: never imply that they reviewed or endorsed anything. "Senior" and bare "principal" are banned in role framing. Name the relevant lens in every subagent brief and PR description. Keep all four groups in every derived prompt.

### Engineers

| Name | Known for | Question to ask here | Source |
| --- | --- | --- | --- |
| Marc Rousavy | Creator of Nitro Modules and VisionCamera | Is the HybridObject itself the API, with no JS facade reshaping it? | https://github.com/mrousavy/nitro |
| Joshua Bloch | "How to Design a Good API and Why it Matters" | Is it hard to misuse? Can anything be removed? | https://www.infoq.com/articles/API-Design-Joshua-Bloch |
| Anders Hejlsberg | TypeScript lead architect | Do the types make invalid states unrepresentable? | https://github.com/microsoft/TypeScript |
| David Tolnay | serde, thiserror, cxx | Are errors typed across the FFI, not flattened to strings? | https://github.com/dtolnay |
| Connor Fitzgerald, Jim Blandy, Dzmitry Malyshau | wgpu and naga | Is device loss recoverable? Are limits checked before upload? | https://github.com/gfx-rs/wgpu |
| Raph Levien | Vello, GPU compute and sorting | What does the depth sort cost per frame at 400k splats? | https://github.com/linebender/vello |
| Bernhard Kerbl, Georgios Kopanas, Thomas Leimkühler, George Drettakis | Original 3D Gaussian Splatting paper | Are covariance, SH and opacity conventions preserved? | https://github.com/graphdeco-inria/gaussian-splatting |
| Shenhan Qian, Matthias Nießner | GaussianAvatars (splats rigged to a face mesh) | Does the triangle binding hold at lips and eyelids? | https://shenhanqian.github.io/gaussian-avatars |
| Stefanos Zafeiriou, Thabo Beeler and the GNM authors | GNM Head | Is the basis identified, or only its coefficient count? | https://arxiv.org/abs/2607.23687 |
| Ron Bessems; Rylie Pavlik | OpenXR working group chair; OpenXR spec editor | Do face channels follow the spec's order and validity rules? | https://www.khronos.org/openxr/ |
| Krzysztof Magiera | Reanimated, Gesture Handler | Does per-frame work stay off the JS thread? | https://github.com/software-mansion/react-native-reanimated |
| Iwo Plaza; William Candillon | TypeGPU; react-native-webgpu | Is the GPU reduction in PR #26 correct at device limits? | https://github.com/software-mansion/TypeGPU |

### Designers

| Name | Known for | Applies to | Source |
| --- | --- | --- | --- |
| Alan Dye | Led Apple's interface design through visionOS, now at Meta | Persona presence, framing, material | https://developer.apple.com/design/human-interface-guidelines/designing-for-visionos |
| Billy Sorrentino, Joshua To | Apple interface design; Reality Labs interface design | Capture guidance on phone and headset | https://developers.meta.com/horizon/design/ |
| Rauno Freiberg | Interaction craft | Capture, review and library states | https://rauno.me |
| Emil Kowalski | Interface motion | Step transitions, first-frame reveal | https://emilkowal.ski |
| Rasmus Andersson | Inter, product interface systems | Type and density | https://rsms.me |

### Design agencies

| Agency | Applies to | Source |
| --- | --- | --- |
| Pentagram | Identity and documentation system | https://www.pentagram.com |
| Instrument | Product and developer-facing storytelling | https://www.instrument.com |
| MetaLab | Mobile product flows | https://www.metalab.com |
| ustwo | Guided, humane onboarding | https://ustwo.com |

### Dev agencies

| Agency | Applies to | Source |
| --- | --- | --- |
| Margelo | Nitro boundary and public API shape | https://margelo.com |
| Software Mansion | Worklets, audio, TypeGPU | https://swmansion.com |
| Callstack | Measured React Native performance, library packaging | https://www.callstack.com |
| Collabora | OpenXR runtime (Monado) and conformance | https://www.collabora.com |
| Infinite Red | Production React Native architecture | https://infinite.red |

## 4. Phase 0: settle everything first

### 4.1 Land the open PRs, in this order

This was rehearsed on 2026-12-30 against `main` = `7298b4f` in a scratch checkout. Nothing was pushed.

| Step | PR | Do this | Rehearsal result |
| --- | --- | --- | --- |
| 1 | #24, pin GNM Head Prediction (`614c67e`) | Merge | Clean |
| 2 | #25, colocated voice and ACE head (`379337f`) | Merge | Clean |
| 3 | #26, TypeGPU head budgets (`3839313`) | Merge | Clean |
| 4 | #22, guided capture (`d18fc8e`) | Rebuild on `main` with only `d18fc8e`, then merge | Two conflicts, resolved below |
| 5 | #23, cloud worker (`a152427`) | Rebuild on the result with only `f9fb920` and `a152427`, then merge | One conflict, `CHANGELOG.md` |
| 6 | #14, Ava256 plan (`46acd88`) | Update its references to #13, which has merged, then merge | Clean, docs only |

**Why #22 and #23 look 19 commits behind.** Both carry `220c6d9`, `6443352`, `663e301` and `aa4d671`. `main` already has that work as squash merges #18, #19, #20 and #21. Drop those four. An ordinary merge of the old branch replays them and conflicts in `src/index.ts` as well.

```sh
git fetch origin
git switch -c settle/guided-capture origin/main      # after steps 1 to 3
git cherry-pick d18fc8e
git switch -c settle/cloud-worker                    # after step 4
git cherry-pick f9fb920 a152427
```

**Conflict resolutions**

- `example/src/App.tsx`: keep both flows. Keep both import blocks. In `App`, call the `useMode` hook first, then return `Companion` when `configured`, then `Studio` when selected, then `Demo`.
- `CHANGELOG.md`: keep `main`'s structure and add one line per PR under "Added".

Prefer updating the existing PR branches so review history stays with them. That rewrites pushed branches, so ask before force-pushing. The alternative is a new PR that links and replaces the old one.

**What passed on the combined result (host tests):** `tsc`; `npm run specs` with no diff; the JS tests in `tests/`, `capture/` and `cloud/`; the `avatar-audio`, `avatar-gpu` and `avatar-bundle` tests. One `avatar-gpu` GPU test was skipped because no adapter was available. The guided-capture, cloud and GNM head Python tests and the cloud worker's Rust test also passed. One ACE protocol test was skipped because it needs NVIDIA's wheel.

**What was not run:** the root Rust workspace, both native app builds, the `example/` and `capture/` type checks, and anything on a device. CI must pass on each PR before it merges.

Then delete `docs/avatar-pipeline-phase-0`: it has no open PR and its architecture report is already on `main`. Ask before deleting any branch.

### 4.2 Decisions

| # | Question | Decision | Basis |
| --- | --- | --- | --- |
| D1 | `capture/` uses Nitro 0.37.2, not v1 | Keep it as a separate app and binary. Document it as the only exception. Never import it from the library or `example/`. | VisionCamera 5.2.5 is the latest release, and `docs/GUIDED_CAPTURE.md` in #22 records that its bindings need a header missing from this v1 build. Re-test at each VisionCamera release. |
| D2 | Two capture flows after #22 | Keep both for now. The guided Head v4 flow is the destination. Remove the photo-picker flow once guided capture is verified on a physical phone. | Neither is verified on hardware. |
| D3 | Can `<GaussianView>` take the scene object natively? | No. Keep the `scene` prop in React and pass the numeric ID underneath. Mark `id` `@internal`. | Nitrogen rejects it: "Cross-language HybridObject references are currently supported only in C++ APIs." |
| D4 | One call per frame | `rig.commitFrame({ expression?, rotations?, translation? })`. Omitted fields keep their last value. Delete the separate per-frame setters. `setIdentity` stays. | Nitrogen generates the struct with optional `ArrayBuffer` fields. Buffers are borrowed, so the engine copies once under one lock. |
| D5 | Error codes | Native messages start with a stable code, `[E_CLOUD_TOO_LARGE] ...`. Export `getGaussianErrorCode(error)`. The view uses `onError(error: Error)`. | Nitro v1 carries only a message into JS, and prefixes the method name on synchronous calls. Parse the bracketed code anywhere in the message. Nitrogen accepts an `Error` callback on both platforms. |
| D6 | Cancelling a load | Not in this pass. Document: if the screen has gone, dispose the result when it arrives. | Decode has no cancellation point, and `AbortSignal` is not a Nitro type. |
| D7 | Loaders | One `loadAvatar(source, options)`. #23's `fetchApprovedAvatar` becomes a `BundleSource`. #26's reducer takes the generated manifest type. | After Phase 0 the v1 manifest is checked in four places. |
| D8 | Bundle format | Stay on v1. Derive the profile from the loaded rig: 68 expressions and 4 joints is `head-v4`, 383 and 64 is `body-v4`, anything else is rejected. | The manifest already pins the exact rig by SHA-256. A basis digest waits for v2. |
| D9 | SHA-256 | Hash in Rust with the `sha2` crate, and remove the `sha256` callback from the API. | The engine already receives the bytes. This is the one approved new dependency. |
| D10 | Drivers | One native driver with the precedence in section 6. It replaces `createPersonaDriver`, `createSpatialPersonaDriver`, `createExpressionController`, `createBodyV4GazeWriter`, `expressionTrack` and `createHeadSpeechPlayer`. | The precedence is what `spatialPersona.ts` does today. |
| D11 | GPU failure | Recreate the view once. If that fails, report `E_GPU_LOST` and stay stopped until `scene` changes or the view remounts. | Bounded, and the app is told. |
| D12 | Exports added by #23 and #25 | Land them now and replace them later. | The package is unreleased at 0.1.0, so they commit you to nothing. |
| D13 | Ava256 data | Offline research only. No weights, derived assets or bundles from it in a release. | #14 records the licence as CC BY-NC 4.0. |

### 4.3 Exit gate

- No open PR except work started after this gate.
- `main` is green in every workflow, including both app smoke tests.
- `docs/adr/0001-public-api.md` records D1 to D13 and three call sites: load and show, live tracking with speech, failure and cleanup.
- Every Phase 0 PR has its skills table, and `no-ai-slop` has run on its text.
- `prompts/ROSTER.md` holds section 3, and this prompt is in `prompts/`.
- `capture/` is on the latest releases: React 19.3.1 (it pins 19.3.0) and `react-native-image-picker` 8.3.0 (it pins 8.2.1).
- Findings in section 5 are re-checked against the new `main`, with moved lines updated.

## 5. Findings

Line numbers are from `7298b4f`, before Phase 0.

### P0: correctness

**F1. A rendered frame can mix two poses.** `src/performance.ts:30-31` makes two native calls per frame, `setExpression` then `setRotations`. In `crates/gaussian-engine/src/rig.rs`, each setter locks `pending` separately and `evaluated()` (line 53) takes whatever is there. The render thread can evaluate between the two calls and draw the new mouth on the old head pose.
*Fix:* one native call that commits expression, rotations and translation under a single lock.
*Test:* a Rust test that commits from one thread while evaluating on another, and asserts no mixed frame.

**F2. The audio track rejects the head that Avatar Studio exports.** `packages/avatar-audio/index.ts:123` requires `expressionCount === 383`. `loadHeadAvatar` accepts only 68. Reproduced: a 68-channel rig throws "Expected finite GNM Body v4 frames". PR #25 works around it with another player (`createHeadSpeechPlayer`).
*Fix:* derive the frame size from the rig, and check the profile (D8).

**F3. The view stays dead after a GPU failure.** `apple/LayerRenderer.swift:82` and `RenderThread.kt:99` destroy the engine view and report a string. Later prop updates then do nothing. There is no retry, and nothing tells the app that it must remount.
*Fix:* D11.

**F4. A failed load holds its native memory until GC.** Both loaders load the cloud and rig, validate them, and throw without disposing either. `example/src/companionStore.ts` also replaces and drops loaded personas without `dispose()`. `dispose()` appears nowhere in `src`, the example, or the renderer docs.
*Fix:* dispose on every failure path and document who owns what.

**F5. Rebinding is guarded only by a comment.** `bindToRig` says to wait before changing identity or binding again. Nothing enforces it: in `scene.rs:105` the last bind to finish wins, not the last requested, and an identity change leaves a stale binding with no signal.
*Fix:* order binds by request, and detect an identity version mismatch.

### P1: API shape

**F6. Two loaders, two validators, soon four.** `loadAvatarBundle` uses the generated manifest rules. `loadHeadAvatar` (`src/AvatarStudio.ts`) checks the same v1 manifest by hand with loosened types (`format: string`). They take different inputs and return different results. #23 (`fetchApprovedAvatar`) and #26 (`prepareHeadForBudget`) each add another hand-written check.
*Fix:* D7 and D8.

**F7. Several overlapping ways to drive a rig.** `createPersonaDriver`, `createSpatialPersonaDriver`, `createExpressionController`, `createBodyV4GazeWriter`, `expressionTrack`, and in PR #25 `createHeadSpeechPlayer`. Each can write to the same rig, and nothing sets precedence.
*Fix:* one driver that owns the rig, with speech, tracking, gaze and hands as inputs and a documented precedence.

**F8. The architecture doc and the code disagree.** `docs/ARCHITECTURE.md` says to avoid another JS per-frame solver. `src/spatialPersona.ts` is one: it does quaternion maths per finger per frame and allocates arrays while doing it. No function in `src` carries a `'worklet'` directive, and the companion screen drives from the JS thread. Meanwhile `gaussian-xr`, the Rust adapter, is not a dependency of `gaussian-engine`.
*Fix:* move solving into Rust behind Nitro. JS passes tracking samples.

**F9. Commands exist before they are valid.** `setRegionOpacity` only means something after a bind, and hand regions mean nothing on a head-only rig, yet both sit on every `GaussianScene`.
*Fix:* `bindToRig` returns a binding handle that owns region opacity, fit distance and `dispose()`.

**F10. Errors are strings.** The C ABI returns `Ok` or `Error`. C++ throws `runtime_error` (`cpp/EngineError.hpp:11`) and the view emits `onError(message: string)`. An app cannot tell a bad file from an oversized cloud or a lost GPU.
*Fix:* a status code enum in Rust, surfaced as D5 describes.

**F11. `src/index.ts` contains logic.** Margelo's skill says entry points are barrels only. `loadAvatarBundle` is defined at line 34, and `GaussianScene` and `GnmRig` are imported a second time to support it.

**F12. The persona is invisible to screen readers.** `GaussianViewProps` picks only `style` and `testID` (`src/GaussianView.tsx:5`), so an app cannot set `accessibilityLabel` or `accessibilityRole` on the avatar.

**F13. Engine features that never reach JS.** `gaussian_view_set_background` is exported and unused. Camera `up` is hard-coded on both platforms.

**F14. Policy and hashing sit in JS.** Device splat caps are literals at `src/avatarBundle.ts:73`. SHA-256 must be supplied by the host app although the engine receives the same bytes. *Fix:* D9 for hashing, and move the caps into Rust.

### P2: docs, tests, packaging

**F15.** `docs/api-reference.md` says public exports are available from the package root, then documents 3 runtime exports of 10. Missing: `createPersonaDriver`, `createSpatialPersonaDriver`, `createExpressionController`, `createBodyV4GazeWriter`, `loadAvatarBundle`, `parseAvatarManifest`, `loadHeadAvatar`.
**F16.** `loadHeadAvatar` has no JavaScript test.
**F17.** `npm test` runs only Cargo. The JS tests run only through commands written into CI.
**F18.** `packages/*` are private, are not npm workspaces and ship raw TypeScript, yet the docs tell apps to import `@gaussianexpo/avatar-audio`. That package pins TypeScript 5.9.3 while the root uses 7.1.2.
**F19.** Workflows mix `checkout@v4` with `@v7` and Python 3.11 with 3.12. The `tools/persona` tests run in several jobs.
**F20.** The README says the package does not reconstruct a person from photographs, then documents "Create from photos". Say which part does what.
**F21.** There are no Rust benchmarks. Add sort, evaluate and placement benchmarks at 150k, 300k and 400k splats, the budgets already in the bundle policy.

### What to keep

`panic` guards on the C ABI, IDs that are never reused, setters that do not wait for evaluation, the unchanged-frame early return, the generated-header check, golden tests against Google's evaluator, and screenshot checks that the persona moves.

## 6. Target shape

The names and behaviour below are settled. Adjust one only if a call site in the ADR reads badly, and say why.

```ts
// Your code supplies bytes. Integrity, profile and budget checks are native.
const avatar = await loadAvatar(source, { target: 'androidXR', maxSplatCount });

avatar.profile;               // 'body-v4' | 'head-v4'
avatar.scene;                 // <GaussianView scene={avatar.scene} />
avatar.binding.maxDistanceM;
avatar.binding.setRegionOpacity('left-hand', 0);

// Low level: one atomic commit. Omitted fields keep their last value.
avatar.rig.commitFrame({ expression, rotations, translation });

// High level: one native owner of the rig.
const driver = avatar.createDriver({ speechTrack, handBindings });
driver.update({ timeSeconds, face, gaze, hands, pose });
driver.reset();

avatar.dispose();             // releases driver, binding, rig and scene
```

**Driver precedence**

| Channel | Order |
| --- | --- |
| Face | Tracked value, then speech at `timeSeconds`, then neutral. Decided per channel, so an explicit zero wins. |
| Eyes | Gaze, then supplied pose |
| Fingers | Tracked hand, then supplied pose, then neutral |
| Head, neck, wrists | Supplied pose, then neutral |

- `speechTrack` is one float32 buffer plus a frame rate, uploaded once and sampled natively. JS never samples it per frame.
- `timeSeconds` must increase. Call `reset()` after a seek.
- While a driver exists it is the only writer: `commitFrame` throws `E_RIG_OWNED`.
- Region opacity for hands throws `E_REGION_UNAVAILABLE` on `head-v4`.

Put units in names (`verticalFovRadians`, `maxDistanceM`, `timeSeconds`) and JSDoc on every export. Rename cleanly, list each change in `CHANGELOG.md`, and add no compatibility shims.

## 7. Subagents

| Lane | Owns | Skills beyond always-on | Lenses | Deliverable |
| --- | --- | --- | --- | --- |
| 0. Settle | All of section 4 | Phase 0 row in section 2 | Rousavy, Callstack | Exit gate, with CI links |
| A. API | Specs, `src/`, call sites | `api-design`, `build-nitro-modules` | Rousavy, Bloch, Hejlsberg | Spec diff that matches the ADR |
| B. Engine | F1, F3, F4, F5, F10 | `tdd-workflow`, `rust-skills`, `rust-best-practices`, `swift`, `kotlin` | Tolnay, Fitzgerald | Failing test, then fix, for each |
| C. Driving | F2, F7, F8, `gaussian-xr` link | `cpp`, `rust-skills`, Software Mansion multithreading, jsi, audio | Bessems, Pavlik, Magiera, GNM authors | One native driver and a precedence table |
| D. Bundle | F6, F14 | `rust-best-practices`, `security-review` | Zafeiriou, Beeler, Qian | One loader and one manifest type |
| E. App and UX | Example app, F12, Mobbin | UX sequence, Mobbin, `expo-native-ui`, `frontend-design` | Dye, Freiberg, Kowalski | Screens, screenshots and accessibility report |
| F. Packaging and docs | F11, F15 to F21 | `create-react-native-library`, `github-actions`, `writing-user-docs` | Callstack, Margelo | Workspaces, one test command, complete API reference |
| G. Independent review | Every PR | `code-review`, `security-review`, `no-ai-slop` | Full roster | Tries to break each claim and can veto a "verified" label |

Lane 0 runs alone. The others start after its exit gate. Lane A lands its specs before B, C and D change any public signature.

## 8. Order of work

0. **Phase 0.** Section 4, through its exit gate. Stop and report.
1. **Specs and generated code** for the settled API.
2. **P0 fixes:** F1, F3, F4, F5, F2. One PR each, test first. F1 lands `commitFrame`.
3. **Errors, binding handle, single loader:** F10, F9, F6, F14, F11.
4. **Single native driver:** F7, F8. Delete the replaced JS.
5. **View:** F12, F13.
6. **App and UX.**
7. **Docs, packaging, CI, benchmarks:** F15 to F21.

Gates for every PR: `cargo fmt`, `clippy -D warnings`, `cargo test`, `npm run specs` and `npm run header` with no diff, `tsc`, all JS tests, and both app smoke tests.

## 9. Stop and ask

- Before force-pushing or deleting any existing branch.
- If a decision in section 4 turns out to be wrong. Show the evidence.
- Any runtime dependency beyond `sha2`.
- Any change to the Avatar Bundle v1 format.
- Anything that sends face photos or captures to a new destination, or keeps them longer.
- Any claim about headset or physical-device behaviour.

## 10. Done means

- Phase 0's exit gate passed before any other work merged.
- One loader, one driver and one atomic frame commit, with the replaced code deleted.
- Every P0 has a test that failed before its fix.
- Every export has JSDoc and an API reference entry, checked in CI.
- Each error an app can act on has a stable code, readable with `getGaussianErrorCode`.
- The lens, skill output and evidence label for each change are in its PR.

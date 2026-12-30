# Roster

These people and studios set the bar and supply the primary sources. They are lenses for review, not contributors: never imply that they reviewed or endorsed anything. "Senior" and bare "principal" are banned in role framing. Name the relevant lens in every subagent brief and PR description. Keep all four groups in every derived prompt.

## Engineers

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

## Designers

| Name | Known for | Applies to | Source |
| --- | --- | --- | --- |
| Alan Dye | Led Apple's interface design through visionOS, now at Meta | Persona presence, framing, material | https://developer.apple.com/design/human-interface-guidelines/designing-for-visionos |
| Billy Sorrentino, Joshua To | Apple interface design; Reality Labs interface design | Capture guidance on phone and headset | https://developers.meta.com/horizon/design/ |
| Rauno Freiberg | Interaction craft | Capture, review and library states | https://rauno.me |
| Emil Kowalski | Interface motion | Step transitions, first-frame reveal | https://emilkowal.ski |
| Rasmus Andersson | Inter, product interface systems | Type and density | https://rsms.me |

## Design agencies

| Agency | Applies to | Source |
| --- | --- | --- |
| Pentagram | Identity and documentation system | https://www.pentagram.com |
| Instrument | Product and developer-facing storytelling | https://www.instrument.com |
| MetaLab | Mobile product flows | https://www.metalab.com |
| ustwo | Guided, humane onboarding | https://ustwo.com |

## Dev agencies

| Agency | Applies to | Source |
| --- | --- | --- |
| Margelo | Nitro boundary and public API shape | https://margelo.com |
| Software Mansion | Worklets, audio, TypeGPU | https://swmansion.com |
| Callstack | Measured React Native performance, library packaging | https://www.callstack.com |
| Collabora | OpenXR runtime (Monado) and conformance | https://www.collabora.com |
| Infinite Red | Production React Native architecture | https://infinite.red |

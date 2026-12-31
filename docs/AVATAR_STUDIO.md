# Avatar Studio • Head v4

Use the isolated environment, pinned GNM source, local model files and coverage.so
from [Head capture](HEAD_CAPTURE.md). Keep private outputs outside the checkout.

```sh
python sidecar/reconstruct_head.py --models "$MODELS" --out "$OUT" "$PORTRAIT"
# Alternatively compile an existing head_glb export from the capture pipeline.
python sidecar/studio.py "$HEAD_GLB" "$NEW_OUT" --budget 150000
```

The first command selects Google's single-image fit for one portrait or shared
identity for additional views. One photo leaves major coverage gaps. The skin
atlas estimates unseen colors from nearby surfaces. No synthetic views are
generated. A generic glTF, an unregistered cloud or a Body template cannot be
substituted for the Stage A Head export. Use trusted, local intermediate files.

Studio samples triangles by area, interpolates texture or vertex color, orients
the thin Gaussian axis along the surface normal and bakes the identity. Skin,
inner features and optional hair carry separate sample budgets. The 68 OpenXR
position targets become sparse GNMP v1 components. Joint order is neck, head,
left eye and right eye. This profile uses no Body vertices or hands. The model
has zero editable identity coefficients. Never pad a 68-vector to 383.

Only the bundle directory crosses the app boundary. It contains manifest.json,
splats.ply and rig.gnmpack. The first-order SH slots are zero because capture
color is baked. The sibling head.splat is a lower precision, static inspection
export in the existing 32-byte layout. No change to v1, decoders or shaders.
Use a fresh output folder for each target and check splatBudget before loading.

Studio refines skin colour before it writes the bundle when `--models "$MODELS"` is given. `reconstruct_head.py` always refines, using the registered photographs. See [Skin refinement](SKIN_REFINEMENT.md) for the settings and masks.

## Mobile

Serve a trusted v1 directory to `Avatar.load` with the host's file APIs. The engine checks
the manifest, both SHA-256 digests and the splat cap, and binds the cloud to the rig. A Studio
export loads as `head-v4`.

```ts
import { Avatar } from 'gaussianexpo';

const avatar = await Avatar.load(
  { manifest, read: (path, expectedBytes) => readFile(bundleDirectory, path, expectedBytes) },
  { target: 'standalone', maxSplatCount: 150000 },
);
// Pass avatar.scene to GaussianView. avatar.binding.maxDistanceM in metres shows alignment errors.
avatar.rig.commitFrame({ expression: openXR68Buffer });
```

Each input is 68 little-endian float32 weights in the order in studio.OPENXR.
The app can reuse a 272-byte buffer. Existing Nitro calls copy controls and
perform binding and deformation natively. Existing nearest-surface attachment
can cross boundaries at tightly touching lips and can associate long hair
with the neck. Inspect neutral, blink, jaw, tongue and both profiles on device.
No separate hair dynamics are implemented.

## Optional calibrated inputs

Install compatible upstream tools separately in a local environment. The workflow
uses [capture](https://github.com/suterusu-desu/gaussian-capture),
[GNM mesh checks](https://github.com/suterusu-desu/gaussian-gnm-fit),
[strand reconstruction](https://github.com/suterusu-desu/gaussian-hair-groom)
and [actor verification](https://github.com/suterusu-desu/gaussian-head-actor).
It neither installs tools nor starts actor training. The commands require
separate calibrated captures and an already registered head in millimetres.
The caller is responsible for the coordinate transform. A topological QA pass
does not prove spatial registration.

```sh
python sidecar/calibrated.py capture "$CAPTURE" "$ORBIT" "$VERTICAL"
python sidecar/calibrated.py groom "$CAPTURE" "$REGISTERED_OBJ" "$JOB" --device cuda
python sidecar/studio.py "$HEAD_GLB" "$NEW_OUT" --groom "$JOB/hair/groom.npz" --hair-rgb 0.12 0.10 0.09
python sidecar/calibrated.py verify-actor "$PROJECT" --checkpoint response
```

The groom reader takes flattened points and radii in mm and cumulative offsets.
It samples along segments without joining adjacent hairs, checks root proximity
and requires explicit RGB. The head and strands must use the same origin and
axes. The 15 mm root bound catches gross mistakes. It cannot certify a fit.
The actor verifier checks an external project only. No actor weights enter v1.

## Expression conditioning

FlexAvatar++ (Peng et al., arXiv 2612.23969, section 3.4, eq. 12) samples
posed minus neutral positions in UV and separates a 12-value pose vector.
drive_uv.py implements this geometry calculation for GNM skin. Supply an NPZ
with controls[68] and pose[12] in neck, jaw, left eye, right eye axis-angle order
in radians. Output is an offline H×W×15 float signal and coverage mask.
This uses GNM UV coordinates, not FLAME correspondence. It cannot directly
drive a checkpoint trained for FLAME. No latent residuals are synthesized.

TODO(EXTERNAL) Supply a licensed RMS synthesizer and canonical camera metadata,
multi-view encoder, neutralizer, shared Gaussian decoder, a validated GNM-to-FLAME
correspondence or GNM-trained driver, exact pose conventions, mobile inference
graph and paired reference outputs. Relighting requires calibrated light and
material captures. Personalized teeth require registered oral views. SAFE-Hair
requires its own checkpoint, template and scalp registration. Evaluate target
hardware frame timing and compare real held-out views before claiming parity.

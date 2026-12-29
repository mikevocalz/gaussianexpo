# Single-portrait sidecar

**Experimental architecture.** There is no trained model in this repository. The only bundled example is a synthetic triangle rig and a test cloud. The earlier manually fitted avatars are outside this pipeline and cannot establish its likeness or speed.

[FlexAvatar++](https://pengc02.github.io/flexavatarpp/) uses a pretrained video prior conditioned on FLAME depth, a canonical UV reconstruction model and learned dynamic animation. This implementation is an independent, smaller architecture with its own parameter shapes. It predicts depth features, uses fixed orthographic camera rays, and aggregates sampled features at learned UV queries. It has neither the pretrained video prior nor a validated FLAME-to-GNM correspondence. A checkpoint for FlexAvatar, FlexAvatar++ or a GNM parameter file cannot be substituted directly.

## Local smoke check

Use an isolated Python 3.12 environment and Node 24 from a repository checkout. No runtime import or native dependency changes are required.

```sh
python -m pip install --index-url https://download.pytorch.org/whl/cpu torch==2.8.0
python -m pip install -r sidecar/requirements.txt
python -m unittest discover -s sidecar/tests -v
python -m sidecar.pipeline /tmp/avatar-smoke --checkpoint mock
BUNDLE_FIXTURE=/tmp/avatar-smoke node packages/avatar-bundle/test.mjs
```

The synthetic mode rejects portraits and labels provenance MOCK. Tests run random CPU tensors only. No training loop runs. Local creation needs an independently approved checkpoint and SHA-256 digest.

```sh
python -m sidecar.pipeline ./first --image front.jpg --mode local \
  --checkpoint "$MODEL" --sha256 "$DIGEST" --target visionOS27
python -m sidecar.pipeline ./second --image profile.jpg --yaw 90 --refresh ./first \
  --checkpoint "$MODEL" --sha256 "$DIGEST" --target visionOS27
```

Use an upright, centered, neutral frontal portrait. EXIF orientation is applied before letterboxing to 512 square RGB. The model expects float32 values in [0,1]. Additional stills must be the same subject with calibrated yaw in degrees. Supply positive yaw for a camera on the subject's +X side, Y up. No automatic subject recognition, video reconstruction or tracking. Keep held-out photos separate. Do not send private captures to public CI.

## Artifact contract

TODO(EXTERNAL) Supply a trusted trained gaussianexpo/uv1 PyTorch dictionary. Pin its SHA-256 outside the artifact. Local files and pre-populated Hub cache paths of the form hf://owner/model@40-hex-commit/model.pt are supported. There is no downloader. Use torch weights-only compatible tensors and primitives.

| Key | Required contents |
| --- | --- |
| architecture, width, size | gaussianexpo/uv1, hidden width C divisible by 4, square UV edge S. One valid texel yields one candidate splat. Use sufficient resolution for the target count. |
| state_dict | Exact Reconstructor(C,S) parameters for the view generator, UV estimator, body alignment and static decoder, loaded strictly. |
| atlas, rest | Float32 [3,S,S]. Centered normalized orthographic sampling coordinates and corresponding neutral GNM positions in metres. |
| labels, body | Integer [1,S,S] with negative background and distinct IDs for eyelids, globes, lips, teeth, tongue, skin, hair and garment surfaces. Float32 [1,S,S] mask enables garment alignment. |
| pack, vertex_uv | Uint8 vector with a preverified GNMP v1 baked GNM Body v4 rig and float32 [vertexCount,2] normalized sampling coordinates in [-1,1]. Include internal surfaces with disjoint UV regions. Preserve triangle order and articulation. |

The static decoder predicts offsets of up to 25 mm per axis about the supplied rest surface, SH1 color, opacity logits, log scales and w-first rotations. The same displacement field fits the template in the existing pack. Joint centers and expression bases remain supplied by that pack. Rig alignment and oral collisions require separate qualification. Opacity and scale rank candidates within anatomical regions before the remaining budget is filled. This enforces count and region coverage only.

The [v1 writer](../packages/avatar-bundle/writer.mjs) emits the sole exchange format. Keep the opaque refresh payload private. It contains NumPy arrays sums [1,C,S,S], weights [1,1,S,S], observation hashes and target. Creation includes the measured frontal observation and generated views. Updates project only new measured observations, multiply visibility by the predicted positive view cosine and reject duplicate-only or invisible-only revisions. The same decoder re-evaluates the fused latent without gradient steps. A changed target, changed checkpoint or corrupt parent is rejected. Only trusted original sidecar revisions should be refreshed. No retraining or image upload occurs in local mode.

## Remote contract

Remote creation is an explicit HTTPS client. Set AVATAR_TOKEN and add --mode remote --endpoint https://HOST/create. The SHA-256 selects the model on the server. The local checkpoint path stays on the client. POST sends a normalized PNG without original metadata and X-Avatar-Target and X-Avatar-Model headers. The service must return HTTP 200 with a ZIP containing exactly manifest.json, rig.gnmpack, splats.ply and refresh/sums.bin at the root. The client rejects redirects, over-budget counts and mismatched digests. The native loader must still validate the result. No remote endpoint is deployed here. Refresh runs locally on the trusted host holding the original state. Rendered-frame streaming remains a separate presentation feature.

## Supervision and qualification

[Training hooks](../sidecar/data/adapters.py) describe FaceCap-style calibrated capture and FaceGen-style pseudo-4D generation. TODO(EXTERNAL) Supply rights-cleared camera-calibrated RGB, masks, depth, neutral correspondence, facial region visibility and synchronized expression labels, with subject-disjoint splits. For [Ava256](https://github.com/mikevocalz/gaussianexpo/pull/14), require verified topology retargeting before use. Missing oral labels must remain masked.

Proposed losses are masked L1 and perceptual error on held-out renders, silhouette overlap, landmark reprojection, depth and normal consistency, neutral identity consistency across expressions, eyelid closure, lip seal and penetration penalties for oral surfaces. Weight observed areas separately from hallucinated areas. No losses have been optimized.

TODO(EXTERNAL) Provide a licensed pretrained prior and exact conversion or matching trained uv1 state, camera calibration, and held-out reference renders. Validate brow-to-crown contours, temple width, jawline, hairline, eyes and oral motion from front, both profiles and unseen angles. Reserve real video frames for expression comparison. Report held-out failures, including missing rear-head evidence. No likeness, latency, RAGA gain or headset claims follow from CPU fixtures. TODO(EXTERNAL) GPU and physical-device measurements require pinned hardware, OS, render resolution, splat counts, model digest and repeatable traces.

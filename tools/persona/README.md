# Private Body v4 development receiver

Use an isolated Python 3.12+ environment and a private directory outside the repository. Install NumPy, SciPy, Pillow, MediaPipe and the Python package from [Google GNM](https://github.com/google/GNM). Fetch [GNM v4.0](https://huggingface.co/google/gnm-v4/tree/main/v4_0) and the [MediaPipe face landmarker](https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task) separately. Keep all assets private.

```sh
export PERSONA_BODY_MODEL="$HOME/models/gnm_body.npz"
export PERSONA_HEAD_MODEL="$HOME/models/gnm_head.npz"
export PERSONA_OPENXR_MODEL="$HOME/models/gnm_openxr_head.npz"
export PERSONA_FACE_MODEL="$HOME/models/face_landmarker.task"
export PERSONA_HAND_MALE="$HOME/models/hand-male.npz"
export PERSONA_HAND_FEMALE="$HOME/models/hand-female.npz"
export PERSONA_TOKEN="$(openssl rand -hex 32)"
cd tools/persona
python -m unittest test_persona_host test_ears test_hands
python persona_host.py --out "$HOME/private-personas"
```

Provide the key to your own device privately. Bind a trusted HTTPS gateway to the loopback service on port 8777. Preserve authorization headers and content lengths, allow up to 64 MiB and disable caching and request body logs. Never put the key in the Expo environment. This single-owner prototype accepts one fitting job at a time. The key grants full read and delete access. Original receiver images are temporary. Failed jobs and unapproved previews expire after about 30 minutes. Saved fits persist until deleted. Protect the storage and any backups.

Select a neutral front and two opposite 25–35 degree views with both eyes visible. Optional inputs include both smiles, raised brows and closed eyes. Use even light and one face per JPEG under 16 megapixels. Full profiles may fail detection. Review manually for pose coverage and blurring. Automatic capture, video import and hand scanning are outstanding.

The exporter fits face identity directly to Body v4 with a sparse landmark correspondence, projects three photo textures and packages a bust with independently hideable template hands. Head and OpenXR Head supply the expression conversion only. Occluded texture is estimated. Eyes use separately sampled sclera, iris and pupil geometry on the v4 eye triangles. Eyelids remain part of the existing facial expression mesh. The oral pass samples template lip, mouth-sock, dentition and tongue geometry independently. Hair and beard have no separate geometry.

For offline calibration, build accepts optional profiles as tuples of model X sign, RGB image, top and bottom ear pixels, rear edge X, ear width and horizontal lobe drift. Set ear_retention between zero and one to reduce protrusion. This requires manual measurements from full profiles and is separate from the phone workflow.

## Hands

After the photos, the phone asks for the person's gender, Male or Female. The
manifest carries it as `gender` and the receiver rejects a capture without
exactly `male` or `female`. It selects the male or female hand template and is
kept in the persona's status. A draft without it cannot be saved.

The two hand templates are private and stay outside the repository. Each is an
`.npz` with rest splat positions `p` in millimetres (wrist joint at the origin,
fingers along +Y), unit normals `n`, albedo `c`, ambient occlusion `ao`, 22
joints `j` (elbow, wrist, then four per finger), 20 bone weights `w` per splat
and joint `names`. Both share one topology. `hands.py` checks each file against
its pinned SHA-256 before use.

Every fit writes `hand-rig.bin` and `hand-rig.json` beside the bundle files in
the same private job directory; the Avatar Bundle itself is unchanged. The hand
colour comes from this person's own capture: the median colour of the
photographed forehead and cheek samples (the GNM forehead and cheek regions,
excluding filled-in and hand samples). Albedo is solved per channel so the hand,
lit by the rig's own shading (applied in linear light: albedo decoded from
sRGB, shaded, re-encoded), averages in linear light to that skin colour. The template keeps
only its relative texture: luminance variation at 85% contrast and chroma
variation at 50%. Nothing is pulled toward a default tone. The male and female
rigs use the ambient, key and occlusion chosen from their reviewed renders;
`hand-rig.json` records the gender, template digest, shading and measured skin
colour.

## Fit from a local recording

For better hairline and ear boundaries, set `PERSONA_SEGMENTATION_MODEL` to MediaPipe’s [Selfie Multiclass model](https://storage.googleapis.com/mediapipe-models/image_segmenter/selfie_multiclass_256x256/float32/latest/selfie_multiclass_256x256.tflite). It excludes background pixels during projection; it does not recover 3D hair. Without it, projection uses the existing geometry-only visibility test.

The phone flow still imports JPEGs. To use a recording offline, install FFmpeg and select frame times that show a steady, neutral front and opposing 25–35° turns, then optionally select expression frames. Keep the entire hairline and chin inside the image; do not use a blurred full profile as a texture reference.

```sh
python fit_capture_video.py /path/to/private-capture.mp4 /path/to/private-fit --seconds 12 3 8 24 32
```

The first three timestamps are in **capture-role order**, not necessarily chronological. Up to four subsequent timestamps can inform expression fitting. Pass up to two additional neutral, farther side views using `--texture-seconds`; they are only used for projection, not for identity or the expression presets. The CLI extracts temporary JPEG frames locally without audio and removes them after the fit. Keep the output rig, splats, images and any footage out of Git. The original remains untouched.

Review front and both turns before saving. The fit uses neutral views for identity, rejects poor landmarks, aligns exposure using overlap with the frontal texture, and fades the lower bust without applying any tint to the saved splat colors. The offline preview and the companion app opt in to a separate soft backplate behind the transparent bust. The companion treatment is screen-space for its fixed portrait camera; arbitrary cameras, older assets with baked tint, and headset presentation are not covered by this effect. It does not reconstruct strand geometry or unseen surfaces. If practical, capture without reflective glasses so pupils and eyelids are visible; glasses are not yet a separately tracked 3D accessory. The offline preview is not proof of mobile or headset tracking.

```sh
python -m unittest test_appearance test_persona_host test_ears
```

To verify the presentation without a capture or model weights, run `python -m unittest discover -s tools/persona -p 'test_presentation.py' -v` from the repository root. Regenerate the shared app backplate with `python tools/persona/presentation.py example/assets/persona-bust-halo.png`.

### Eye motion and glasses

An `AvatarDriver` takes independent left/right yaw and pitch through `DriverInput.gaze`
and writes them into the two eye joints, leaving head, jaw and body rotations to the
pose. The companion plays a small two-eye gaze curve through `rig.commitFrame`; its existing Blink
expression drives the lids, not the eyeball material. This is GNM Body v4
calibration, not live eye tracking. Iris color is procedural, not inferred.

Prefer a bare-face texture reference. For glasses or glare in one source image,
provide a matching PNG with white over the rim/reflection to exclude and black
elsewhere. For example, pass `--texture-exclusion 1=/private/rim-mask.png` to
`fit_capture_video.py` to exclude those pixels from the second texture frame.
Each image requiring exclusion needs its own mask aligned to the full, oriented
image. The exporter also excludes pixels that the resize kernel mixes with the
masked area. A clear turn can supply texture where the front is excluded. A mask
protects texture sampling; it cannot reconstruct unseen skin, correct occluded landmarks, or
generate a separately tracked 3D accessory. A second clear view is still useful.

The eye tests render synthetic gaze, lid and rim occlusion into CPU preview pixels,
not into a device camera feed. Measure eye/lid intersections and run the with- and
without-glasses comparison on native hardware before calling this qualified.

```sh
GNM_BODY_NPZ=/path/to/gnm_body.npz python -m unittest discover -s tools/persona
```

## Mouth geometry and template checks

The exporter uses smaller, denser oral splats and interpolated lip materials
on the baked Body v4 mesh. Upper teeth remain head-fixed; lower teeth follow
the jaw expression; tongue-up and tongue-out are separate input channels.
The closed speech preset uses the neutral coefficients. The receiver also
ships open, rounded, raised tongue-tip (L), and tongue-out targets. These are
discrete geometry presets, not automatic speech animation.

With the same three model files as the exporter, run:

```sh
python -m unittest discover -s . -p 'test_mouth.py' -v
python render_mouth_qa.py "$HOME/private-mouth-template-check"
```

The second command draws five poses at three angles into unfiltered grayscale
material-ID PNGs (upper/lower lip 7/8, upper/lower teeth 9/10, tongue 11,
mouth cavity 12), alongside color-coded reference images and a front-view
report. Skin, gums and unscored background use ID 0. The CPU reference uses
the real model's mesh and depth, not the native splat renderer. Passing the
template tests does not guarantee the same lip seal for a personalized fit,
native transparency/depth ordering, or device speech tracking.

## Refine the reusable rig and inspect source views

The optional offline fit uses three neutral views for a regularized 3D correction.
Choose a frontal frame and two opposing turns with both eyes visible. Choose a
separate chin-down frame for the crown and leave glasses off for the neutral
scan. Supply texture exclusion masks as above for glare or frame occlusion.
Use the MediaPipe selfie multiclass model in PERSONA_SEGMENTATION_MODEL.
Example times are in seconds and depend on your recording.

```sh
python fit_capture_video.py input.mp4 private-fit --seconds 0.5 2 4 --refine-shape --crown-second 6 --beard-mm 0
```

Beard extension is optional and ranges from 0 to 45 mm. Estimate the visible
outer silhouette from a side view. The correction extends the surface below
the lower lip without changing the neutral landmark observations. It cannot
measure the hidden jaw. Inspect held-out turns before accepting the result.
Scalp fill estimates missing rear colors from observed hair. It does not add
individual strand geometry.

For a separate, silent diagnostic with fresh foreground colors on each frame,
install opencv-python-headless and build the local C++ projection helper.

```sh
c++ -std=c++17 -O3 -fPIC -shared project.cpp -o project.so
python view_cloud.py input.mp4 private-review.mp4 --seconds 0.5 2 4 --library ./project.so
```

Use only a locally built library. Add --glasses for a removable sample frame
around the eye pivots. This does not reconstruct physical eyewear. The preview
uses the current observed silhouette and a small camera offset over fitted
depth. It cannot demonstrate independent head rotation, speech inference or
native device rendering. Missing detections hold the previous frame.

### Registered multiview review

Use registered_fit.track_geometry with corresponding neutral landmarks in metres,
per-view pixel observations in the 68-point map order, and separate held-out
observations. Inspect geometry_gate_pass before accepting a fit. The adjustment
helper is for review and does not authorize a failed fit for release. Use
registered_fit.calibrate and fuse on already registered V × N × 3 RGB samples
in 0–255 units, integer Material labels and V × N confidence. Supply reviewed
per-view RGB gains explicitly when automatic calibration fails. Invalid pixels
are returned as NaN with a false validity mask. Keep internal surfaces separate.
The face_detail_gate module requires independent annotated validation data.

### Fixed appearance replay

For a locally prepared bound bundle, use the following from tools/persona with
NumPy, Pillow and a C++ compiler. Only load a library you built locally.

```sh
c++ -O3 -shared -fPIC fixed_compositor.cpp -o fixed.so
python replay_fixed.py /path/to/bundle review.png --library ./fixed.so --frame 0 --yaw 35
```

This offline CPU diagnostic reads persona.splat, a GNMP v1 persona.gnmpack,
expressions.json, timeline.json and binding.npz. Each splat uses three unsigned
mesh indices (corners), three barycentric weights (weights) and a boolean eye
flag (eye). Timeline entries contain yaw in radians, eight preset amounts in the
order in replay_fixed.load and horizontal gaze in radians. The preview uses a
constant screen-space kernel, estimated eye pivots and a composited bust fade.
The plain capture CLI does not generate these extra bindings. Keep the entire
bundle private. A neutral splat alone has no animation.

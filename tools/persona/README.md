# Private Body v4 development receiver

Use an isolated Python 3.12+ environment and a private directory outside the repository. Install NumPy, SciPy, Pillow, MediaPipe and the Python package from [Google GNM](https://github.com/google/GNM). Fetch [GNM v4.0](https://huggingface.co/google/gnm-v4/tree/main/v4_0) and the [MediaPipe face landmarker](https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task) separately. Keep all assets private.

```sh
export PERSONA_BODY_MODEL="$HOME/models/gnm_body.npz"
export PERSONA_HEAD_MODEL="$HOME/models/gnm_head.npz"
export PERSONA_OPENXR_MODEL="$HOME/models/gnm_openxr_head.npz"
export PERSONA_FACE_MODEL="$HOME/models/face_landmarker.task"
export PERSONA_TOKEN="$(openssl rand -hex 32)"
cd tools/persona
python -m unittest test_persona_host test_ears
python persona_host.py --out "$HOME/private-personas"
```

Provide the key to your own device privately. Bind a trusted HTTPS gateway to the loopback service on port 8777. Preserve authorization headers and content lengths, allow up to 64 MiB and disable caching and request body logs. Never put the key in the Expo environment. This single-owner prototype accepts one fitting job at a time. The key grants full read and delete access. Original receiver images are temporary. Failed jobs and unapproved previews expire after about 30 minutes. Saved fits persist until deleted. Protect the storage and any backups.

Select a neutral front and two opposite 25–35 degree views with both eyes visible. Optional inputs include both smiles, raised brows and closed eyes. Use even light and one face per JPEG under 16 megapixels. Full profiles may fail detection. Review manually for pose coverage and blurring. Automatic capture, video import and hand scanning are outstanding.

The exporter fits face identity directly to Body v4 with a sparse landmark correspondence, projects three photo textures and packages a bust with independently hideable template hands. Head and OpenXR Head supply the expression conversion only. Occluded texture is estimated. Oral surfaces and eyes use simple colors. Hair and beard have no separate geometry.

For offline calibration, build accepts optional profiles as tuples of model X sign, RGB image, top and bottom ear pixels, rear edge X, ear width and horizontal lobe drift. Set ear_retention between zero and one to reduce protrusion. This requires manual measurements from full profiles and is separate from the phone workflow.

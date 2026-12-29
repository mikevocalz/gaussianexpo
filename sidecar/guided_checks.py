"""CPU capture checks. Model files are supplied locally, never fetched."""
import hashlib
import json
from pathlib import Path
import subprocess

import numpy as np
from PIL import Image, ImageOps

PLAN = json.loads((Path(__file__).resolve().parents[1] /
                   "capture/src/guided/plan.json").read_text())
PHOTOS = [p[0] for p in PLAN["photos"]]
SLOTS = PHOTOS + ["video"]
CHANNELS = {
    "eyeBlinkLeft": 12, "eyeBlinkRight": 13, "eyeLookDownLeft": 14,
    "eyeLookDownRight": 15, "eyeLookOutLeft": 16, "eyeLookInRight": 17,
    "eyeLookInLeft": 18, "eyeLookOutRight": 19, "eyeLookUpLeft": 20,
    "eyeLookUpRight": 21, "jawOpen": 24, "jawLeft": 25, "jawRight": 26,
    "mouthSmileLeft": 32, "mouthSmileRight": 33, "mouthPucker": 40,
    "mouthLowerDownLeft": 51, "mouthLowerDownRight": 52,
    "eyeWideLeft": 59, "eyeWideRight": 60,
    "mouthUpperUpLeft": 61, "mouthUpperUpRight": 62,
}


def quality(im):
    small = ImageOps.fit(im.convert("L"), (384, 384))
    gray = np.asarray(small, dtype=float)
    if np.mean(gray < 8) > .58 or np.mean(gray > 249) > .45 or gray.mean() < 31:
        return "Use even lighting without strong backlighting."
    if sum(np.diff(gray, 2, axis=k).var() for k in (0, 1)) < 26:
        return "Hold still and focus the camera on the head."
    return None


def controls(scores):
    row = np.zeros(68, dtype="<f4")
    for name, index in CHANNELS.items():
        row[index] = scores.get(name, 0)
    row[41] = row[40]
    row[22:24] = scores.get("browInnerUp", 0)
    return row.clip(0, 1)


def portrait(path):
    with Image.open(path) as src:
        if min(src.size) < 1080 or src.width * src.height > 48000000:
            raise ValueError("Choose a photo with at least 1080 pixels on the short edge, up to 48 MP.")
        return ImageOps.exif_transpose(src).convert("RGB")


def clip_info(path):
    stream = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-protocol_whitelist", "file", "-select_streams", "v:0",
        "-show_entries", "stream=width,height,duration,avg_frame_rate", "-of", "json", str(path)
    ], timeout=30))["streams"][0]
    n, d = map(int, stream["avg_frame_rate"].split("/"))
    if not (60 <= float(stream["duration"]) <= 91 and d > 0 and n/d >= 29.5
            and min(stream["width"], stream["height"]) >= 1080):
        raise ValueError("Record 60 to 90 seconds at 1080p and 30 fps or better.")


def gestures(track):
    # The order follows plan.json. A missed action asks only for a video retake.
    tests = [(20, 25, [12, 13], .38, "blink"), (25, 30, [16, 17, 18, 19], .17, "look sideways"),
             (30, 35, [22, 23], .17, "raise eyebrows"), (35, 40, [32, 33], .28, "smile"),
             (40, 45, [24], .26, "open your jaw"), (50, 55, [40], .12, "round your lips")]
    return [label for start, stop, cols, level, label in tests
            if track[start*10:stop*10, cols].max() < level]


def check_clip(path, detect):
    clip_info(path)
    size = 480
    rows, visible, poor = [], 0, 0
    turns=[]
    # Sequential decode caps peak memory. Audio is not used for the expression track.
    cmd = ["ffmpeg", "-v", "error", "-nostdin", "-protocol_whitelist", "file",
           "-i", str(path), "-an", "-t", "60", "-vf",
           "fps=10,scale=480:480:force_original_aspect_ratio=decrease,pad=480:480:(ow-iw)/2:(oh-ih)/2",
           "-pix_fmt", "rgb24", "-f", "rawvideo", "-"]
    with subprocess.Popen(cmd, stdout=subprocess.PIPE) as proc:
        try:
            for i in range(600):
                raw = proc.stdout.read(size*size*3)
                if len(raw) != size*size*3:
                    raise ValueError("Video ended early. Record the full guide.")
                im = Image.frombytes("RGB", (size, size), raw)
                if i % 10 == 0:
                    poor += int(bool(quality(im.crop((108, 54, 372, 426)))))
                face = detect(im)
                if face:
                    visible += 1
                turns.append(face[0] if face else 0.)
                rows.append(controls(face[1] if face else {}))
            if proc.wait(timeout=10):
                raise ValueError("Video decoding failed.")
        finally:
            if proc.poll() is None:
                proc.kill()
    if visible < 450 or poor > 16:
        raise ValueError("Keep your face visible, sharp and evenly lit throughout the video.")
    track = np.stack(rows)
    missed = gestures(track)
    if np.ptp(turns[50:150]) < .36:
        missed.append("turn both ways")
    if track[450:500,24].max() < .2:
        missed.append("open your mouth for the tongue view")
    if np.ptp(track[550:600,24]) < .065:
        missed.append("speak naturally")
    if missed:
        raise ValueError("Follow the timed video prompts again. Please " + ", ".join(missed) + ".")
    return track


def face_regions(image, points):
    """Sample camera quality inside the visible facial regions, in image coordinates."""
    dims = np.array(image.size)
    eyes = [33, 133, 159, 145, 362, 263, 386, 374]
    mouth = [61, 291, 13, 14, 0, 17]
    def box(indices):
        xy = np.array([(points[i].x, points[i].y) for i in indices])*dims
        return image.crop((*np.floor(xy.min(axis=0)-3), *np.ceil(xy.max(axis=0)+3)))
    metrics = {}
    for label, region in (("eyes", box(eyes)), ("mouth", box(mouth))):
        gray = np.asarray(region.convert("L"), dtype=float)
        metrics[label] = float(gray.std())
    width = int(image.width * .025)
    cheeks = []
    for i in [50,280]:
        u,v = int(points[i].x*image.width),int(points[i].y*image.height)
        cheeks.append(np.asarray(image.crop((u-width,v-width,u+width,v+width)),dtype=float))
    metrics["tone"] = np.median(np.stack(cheeks),axis=(0,1,2))
    return metrics


def consistency(measurements):
    failures = {}
    for slot, scores in measurements.items():
        if scores["eyes"] < 9 or scores["mouth"] < 7:
            failures[slot] = "Clear obstructions and refocus the eyes and mouth."
        elif "front" in measurements and np.max(abs(scores["tone"]-measurements["front"]["tone"])) > 57:
            failures[slot] = "Match the light and white balance in the front view."
    return failures


def audit(folder, detect):
    measurements = {}
    failures, seen, turns, neutral = {}, {}, {}, {}
    for slot in PHOTOS:
        try:
            im = portrait(folder / slot)
            issue = quality(im)
            if issue:
                raise ValueError(issue)
            tiny = np.asarray(im.convert("L").resize((16, 16)))
            key = hashlib.sha256(tiny.tobytes()).digest()
            if key in seen:
                raise ValueError("Duplicate of " + seen[key] + ". Use a different view.")
            seen[key] = slot
            if slot in ("back", "crown"):
                continue
            im.thumbnail((1440, 1440))
            face = detect(im)
            if not face:
                raise ValueError("Show one unobstructed face. Keep the whole head in frame.")
            turn, scores, regions = face
            if slot in ("front", "left45", "right45", "smile"):
                measurements[slot] = regions
            if slot in ("front", "smile") and abs(turn) > .22:
                raise ValueError("Look directly at the camera.")
            if slot == "smile" and controls(scores)[32:34].mean() < .25:
                raise ValueError("Show your natural smile.")
            if slot in ("front", "left45", "right45"):
                neutral[slot] = im.size
                if max(scores.get("jawOpen", 0), controls(scores)[32:34].mean()) > .36:
                    raise ValueError("Relax your jaw for the neutral views.")
            if slot.startswith(("left", "right")):
                turns[slot] = turn
                if abs(turn) < (.14 if slot.endswith("45") else .32):
                    raise ValueError("Turn farther to show the requested side.")
        except (OSError, ValueError) as exc:
            failures[slot] = str(exc) if isinstance(exc, ValueError) else "Use a readable JPEG or PNG."
    failures.update(consistency(measurements))
    for l, r in [("left45", "right45"), ("left", "right")]:
        if l in turns and r in turns and turns[l]*turns[r] >= 0:
            failures[r] = "Show the opposite side."
    for slot, dims in neutral.items():
        if "front" in neutral and dims != neutral["front"]:
            failures[slot] = "Use the same camera and aspect ratio as the front photo."
    try:
        track = check_clip(folder / "video", detect)
        track.astype("<f4").tofile(folder / "motion.f32")
    except (OSError, subprocess.SubprocessError, IndexError, KeyError, ValueError) as exc:
        failures["video"] = str(exc) if isinstance(exc, ValueError) else "Choose a readable MP4 or MOV."
    return failures


def inspect_capture(folder, task):
    import mediapipe as mp
    from mediapipe.tasks.python import vision
    opts = vision.FaceLandmarkerOptions(
        base_options=mp.tasks.BaseOptions(model_asset_path=str(task)),
        num_faces=2, output_face_blendshapes=True)
    with vision.FaceLandmarker.create_from_options(opts) as model:
        def detect(im):
            result = model.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=np.array(im)))
            if len(result.face_landmarks) != 1:
                return None
            pts = result.face_landmarks[0]
            if any(not (0 < p.x < 1 and 0 < p.y < 1) for p in pts):
                return None
            a, b = pts[234].x, pts[454].x
            turn = (pts[1].x - (a+b)/2) / max(.01, abs(a-b))
            return turn, {v.category_name: v.score for v in result.face_blendshapes[0]}, face_regions(im, pts)
        return audit(folder, detect)

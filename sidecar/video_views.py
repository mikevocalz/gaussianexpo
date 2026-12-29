"""Select explicit video frames as additional views of the same identity."""
from pathlib import Path
import math


def select_frames(seconds, fps):
    if not math.isfinite(fps) or fps <= 0:
        raise ValueError("Expected a positive frame rate")
    if not seconds or any(not math.isfinite(t) or t < 0 for t in seconds):
        raise ValueError("Expected nonnegative video timestamps")
    indices = [round(t * fps) for t in seconds]
    if len(set(indices)) != len(indices):
        raise ValueError("Duplicate capture frame")
    return indices


def extract(video, seconds, reference, directory):
    """Use lossless RGB images for identical fitter and atlas inputs."""
    import cv2
    from PIL import Image, ImageOps

    with Image.open(reference) as photo:
        width, height = ImageOps.exif_transpose(photo).size
    reader = cv2.VideoCapture(str(video))
    paths = []
    try:
        if not reader.isOpened():
            raise ValueError("Unreadable capture")
        for index in select_frames(seconds, reader.get(cv2.CAP_PROP_FPS)):
            if not reader.set(cv2.CAP_PROP_POS_FRAMES, index):
                raise ValueError(f"Cannot seek to frame {index}")
            ok, bgr = reader.read()
            if not ok:
                raise ValueError(f"Missing frame {index}")
            rgb = Image.fromarray(cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB))
            view = ImageOps.pad(rgb, (width, height), Image.Resampling.LANCZOS)
            path = Path(directory) / f"view-{index}.png"
            view.save(path)
            paths.append(path)
    finally:
        reader.release()
    return paths

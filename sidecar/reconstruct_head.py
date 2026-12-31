"""Local Studio entry point. Never invokes a remote service."""
from pathlib import Path
import argparse
import json
import tempfile

import numpy as np
from PIL import Image, ImageOps

from fit_head import run
from video_views import extract
from surface_capture import main as capture
from studio import build
import skin_refinement


def skin_inputs(models, fit_path, photos, settings):
    """GNM Head v4 regions and per-region skin colour from the registered front and turns."""
    model = skin_refinement.load_model(models)
    with np.load(fit_path, allow_pickle=False) as saved:
        fit = {key: saved[key][:, :3] for key in ("xy", "xyz")}
    images = []
    for path in photos[:3]:
        with Image.open(path) as image:
            images.append(np.asarray(ImageOps.exif_transpose(image).convert("RGB")))
    references = skin_refinement.photo_references(model, fit, images)
    return dict(model=model, settings=settings, references=references)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--budget", type=int, default=150000)
    parser.add_argument("--video", type=Path)
    parser.add_argument("--at", type=float, action="append", help="Video time in seconds, repeat for each view")
    parser.add_argument("--skin-refinement", default="{}",
                        help="JSON object of skinRefinement settings, e.g. '{\"strength\": 0.8}'")
    parser.add_argument("photos", nargs="+", type=Path)
    args = parser.parse_args()
    try:
        settings = json.loads(args.skin_refinement)
        skin_refinement.settings(settings)
    except (ValueError, skin_refinement.ProviderUnavailable) as exc:
        parser.error(str(exc))
    if bool(args.video) != bool(args.at):
        parser.error("--video and --at must be supplied together")
    if args.out.exists():
        parser.error("choose a new destination")
    with tempfile.TemporaryDirectory() as tmp:
        if args.video:
            args.photos.extend(extract(args.video, args.at, args.photos[0], tmp))
        fit = Path(tmp) / "fit.npz"
        glb = Path(tmp) / "head.glb"
        run(args.models, args.photos, fit)
        capture(args.models, fit, glb, args.photos)
        build(glb, args.out, args.budget, skin=skin_inputs(args.models, fit, args.photos, settings))


if __name__ == "__main__":
    main()

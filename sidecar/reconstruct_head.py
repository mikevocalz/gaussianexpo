"""Local Studio entry point. Never invokes a remote service."""
from pathlib import Path
import argparse
import tempfile

from fit_head import run
from surface_capture import main as capture
from studio import build


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--budget", type=int, default=150000)
    parser.add_argument("photos", nargs="+", type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error("choose a new destination")
    with tempfile.TemporaryDirectory() as tmp:
        fit = Path(tmp) / "fit.npz"
        glb = Path(tmp) / "head.glb"
        run(args.models, args.photos, fit)
        capture(args.models, fit, glb, args.photos)
        build(glb, args.out, args.budget)


if __name__ == "__main__":
    main()

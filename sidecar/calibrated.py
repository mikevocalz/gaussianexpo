"""Explicit local adapters for the optional calibrated multi-camera toolchain."""
import argparse
from pathlib import Path
import subprocess
import sys


def execute(*args):
    subprocess.run([str(x) for x in args], check=True)


def run(argv=None, invoke=execute):
    parser = argparse.ArgumentParser()
    tasks = parser.add_subparsers(dest="task", required=True)
    capture = tasks.add_parser("capture")
    capture.add_argument("output", type=Path)
    capture.add_argument("videos", type=Path, nargs="+")
    groom = tasks.add_parser("groom")
    groom.add_argument("capture", type=Path)
    groom.add_argument("registered_obj", type=Path)
    groom.add_argument("output", type=Path)
    groom.add_argument("--device", choices=["cpu", "cuda"], required=True)
    actor = tasks.add_parser("verify-actor")
    actor.add_argument("project", type=Path)
    actor.add_argument("--checkpoint", required=True)
    args = parser.parse_args(argv)
    if args.task == "verify-actor":
        invoke("gaussian-head-actor", "verify", args.project.resolve(strict=True),
               "--checkpoint", args.checkpoint, "--render", "--device", "cpu")
        return
    out = args.output.resolve()
    if out.exists():
        raise FileExistsError(out)
    if args.task == "capture":
        invoke("gaussian-capture", "reconstruct", *(v.resolve(strict=True) for v in args.videos),
               "--out", out, "--save-frames")
        invoke("gaussian-capture", "validate", out)
        return
    mesh = args.registered_obj.resolve(strict=True)
    bundle = args.capture.resolve(strict=True)
    if mesh.suffix.lower() != ".obj":
        raise ValueError("Supply a registered millimetre OBJ for strict QA")
    invoke("gaussian-capture", "validate", bundle)
    out.mkdir()
    invoke(sys.executable, "-m", "gaussian_gnm_fit.head.rig_qa", "strict-qa",
           mesh, "--strict-qa", "--report", out/"qa.json")
    job = out/"hair"
    invoke("gaussian-hair-groom", "from-bundle", bundle, "--mesh", mesh, "--out", job, "--rods")
    for stage in ("head", "run", "check"):
        invoke("gaussian-hair-groom", stage, job/"capture.json", "--device", args.device)
    return (job/"groom.npz").resolve(strict=True)


if __name__ == "__main__":
    run()

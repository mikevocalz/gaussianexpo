"""Local Google GNM Head Prediction v4 release verification and staging."""
import argparse
import hashlib
from pathlib import Path
import shutil
import tempfile

if __package__:
    from .gnm_head import verify_archives
else:
    from gnm_head import verify_archives

BODY_SHA = "262c7a3ff1a3b28926b3b251324a58c465eace7a8d1950c9da28f41db3556353"
# Official Hub repository, immutable snapshot and relative release directory.
RELEASES = {
    "gnm-v4": ("8d61589a34a9d2edbaf29a36bf280421f3aab632", None),
    "glr-v4": ("e7139c988ea7c1c6f0fc481fc0a5d7198f0f217a", "glr_head_large"),
    "gmr-v4": ("d035e2875e132e7b82924862c5e05974b041364c", "gmr_head"),
    "gnm-expression-mapper-v4": ("90363294a9c1d3cefc2e983c6ab9e75ae34d178f", "gnm_head_pca_to_openxr"),
}


def check(folder, *, body=False):
    digests = {
        "glr_head_large": "78a9d416fa61f290d0c1a22be8a60626e0b6ce4befab048b8f8ba0e5039459cc",
        "gmr_head": "6ad55f8ce0404940b7ac1da758ec7a663f7b433de20f6d3146c41506ddf7e877",
        "gnm_head_pca_to_openxr": "3ad858ea7c74dc6f01af3a76f442717d99de555d19616254a2271d0b5df97ea1",
    }
    metadata = {
        "glr_head_large": "6e3426d4e9d84eeef0fc6fd29b00ed01ce7ea57d7da85e729a00c16bf41102b2",
        "gmr_head": "2f5a27643cbf29a6d534668f2228aa8b86e2d701e61c9c78d19225025dad15e8",
        "gnm_head_pca_to_openxr": "d331bceff88edda9d328d1fc5cb475f98cbacd958048ee989dd0df0cfb95f367",
    }
    verify_archives(folder)
    if body or (folder / "gnm_body.npz").exists():
        with (folder / "gnm_body.npz").open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != BODY_SHA:
                raise ValueError("GNM Body v4 checksum mismatch")
    for name, digest in metadata.items():
        if (
            hashlib.sha256((folder / name / "metadata.json").read_bytes()).hexdigest()
            != digest
        ):
            raise ValueError(name + " metadata mismatch")
    for name, expected in digests.items():
        with (folder / name / "model.tflite").open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                raise ValueError(name + " checksum mismatch")


def release_files(hub):
    for repo, (revision, directory) in RELEASES.items():
        base = hub / f"models--google--{repo}" / "snapshots" / revision / "v4_0"
        if directory is None:
            for name in ("gnm_head.npz", "gnm_openxr_head.npz", "gnm_body.npz"):
                yield base / name, Path(name)
        else:
            for name in ("metadata.json", "model.tflite"):
                relative = Path(directory) / name
                yield base / "tflite" / relative, relative


def stage(hub, target):
    """Keep the last working model directory intact on any failure."""
    if target.exists():
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        root = Path(tmp) / "models"
        for source, relative in release_files(hub):
            destination = root / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, destination)
        check(root, body=True)
        root.rename(target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("models", type=Path)
    parser.add_argument("--stage-from-hub", type=Path, help="Local Hugging Face hub cache")
    args = parser.parse_args()
    if args.stage_from_hub:
        stage(args.stage_from_hub, args.models)
    else:
        check(args.models, body=True)

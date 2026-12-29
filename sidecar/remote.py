"""Explicit remote creation client. No implicit fallback or redirects."""
import http.client
import io
import json
import os
from pathlib import Path
import re
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit
from zipfile import ZipFile

from PIL import Image

from .bundle import BUDGETS, digest
from .pipeline import portrait

MAX = 512 * 1024**2


def receive(data, dest, fingerprint, target):
    dest = Path(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with ZipFile(data) as z, TemporaryDirectory(dir=dest.parent) as tmp:
        entries = ["manifest.json", "rig.gnmpack", "splats.ply", "refresh/sums.bin"]
        if sorted(z.namelist()) != sorted(entries) or sum(i.file_size for i in z.infolist()) > MAX:
            raise ValueError("unexpected remote bundle")
        if z.getinfo(entries[0]).file_size > 65536:
            raise ValueError("oversized manifest")
        raw = z.read(entries[0])
        m = json.loads(raw)
        if (m["version"] != 1 or m["format"] != "ply" or m["source"] != "single-image"
                or m["refresh"]["decoderSha256"] != fingerprint or m["refresh"]["version"] != 0
                or not 0 < m["splatCount"] <= BUDGETS[target] or m["shDegree"] != 1
                or "dynamic" in m or "faceTracks" in m):
            raise ValueError("unexpected model or target")
        root = Path(tmp) / "result"
        (root / "refresh").mkdir(parents=True)
        for path, meta in zip(entries[1:], (m["rig"], m["splats"], m["refresh"]["sums"]), strict=True):
            payload = z.read(path)
            if len(payload) != meta["bytes"] or digest(payload) != meta["sha256"]:
                raise ValueError("corrupt remote result")
            (root / path).write_bytes(payload)
        (root / entries[0]).write_bytes(raw)
        if dest.exists():
            raise FileExistsError(dest)
        root.rename(dest)


def create(args):
    url = urlsplit(args.endpoint)
    if url.scheme != "https" or not url.hostname or url.username or url.query or url.fragment:
        raise ValueError("explicit HTTPS URL required")
    if not re.fullmatch("[0-9a-f]{64}", args.sha256):
        raise ValueError("checkpoint SHA-256 required")
    pixels, _ = portrait(args.image, "cpu")
    data = io.BytesIO()
    Image.fromarray((pixels[0].permute(1, 2, 0) * 255).round().byte().numpy()).save(data, "PNG")
    client = http.client.HTTPSConnection(url.hostname, url.port, timeout=120)
    headers = {"Content-Type": "image/png", "X-Avatar-Target": args.target,
               "X-Avatar-Model": args.sha256, "Authorization": "Bearer " + os.environ["AVATAR_TOKEN"]}
    try:
        client.request("POST", url.path or "/", data.getvalue(), headers)
        response = client.getresponse()
        if response.status != 200:
            raise RuntimeError(f"remote creation failed ({response.status})")
        result = response.read(MAX + 1)
        if len(result) > MAX:
            raise ValueError("remote result too large")
        receive(io.BytesIO(result), args.output, args.sha256, args.target)
    finally:
        client.close()

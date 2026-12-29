"""Single operator, single capture. Bind behind a private authenticated HTTPS proxy."""
import argparse
from functools import lru_cache
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile
from threading import Thread

from guided_checks import PLAN, SLOTS, inspect_capture

PROMPTS = [p[1] for p in PLAN["photos"] + PLAN["video"]]


@lru_cache(maxsize=len(PROMPTS))
def speech(index):
    # Only fixed phrases from the project plan enter the filter.
    text = PROMPTS[index].replace(",", " ")
    return subprocess.check_output([
        "ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"flite=text='{text}':voice=slt",
        "-filter:a", "atempo=1.12", "-ac", "1", "-ar", "24000", "-f", "wav", "-"
    ], timeout=10)


class Job:
    def __init__(self, root, options):
        self.root = root
        self.options = options
        self.state = {"stage": "capture"}

    def run(self):
        try:
            failures = inspect_capture(self.root, self.options.task)
            if failures:
                self.state = {"stage": "retake", "failures": failures}
                return
            self.state = {"stage": "fitting"}
            # Back, crown, expression and extreme profiles are review references.
            # Feeding those into a frontal face detector can corrupt the identity fit.
            subprocess.run([
                sys.executable, str(Path(__file__).with_name("reconstruct_head.py")),
                "--models", str(self.options.models), "--out", str(self.root/"result"),
                "--budget", str(self.options.budget),
                *[str(self.root/k) for k in ("front", "left45", "right45")]
            ], check=True, timeout=1800)
            self.state = {"stage": "review"}
        except Exception:
            self.state = {"stage": "failed"}

    def start(self):
        self.state = {"stage": "checking"}
        Thread(target=self.run).start()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, data, code=200, mime="application/json"):
        if not isinstance(data, bytes):
            data = json.dumps(data).encode()
        self.send_response(code)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def handle_request(self):
        if not secrets.compare_digest(self.headers.get("Authorization", "").encode(),
                                      self.server.auth):
            return self.reply({"error": "Pairing failed"}, 401)
        job = self.server.job
        root, stage = job.root, job.state["stage"]
        if self.command == "GET":
            if self.path == "/status":
                return self.reply(job.state)
            if self.path in {f"/cue/{i}" for i in range(len(PROMPTS))}:
                try:
                    return self.reply(speech(int(self.path[5:])), mime="audio/wav")
                except (OSError, subprocess.SubprocessError):
                    return self.reply({"error": "Install FFmpeg with flite for voice cues."}, 503)
            if stage == "review" and self.path in ("/rig.gnmpack", "/splats.ply", "/manifest.json", "/motion.f32"):
                folder = root if self.path == "/motion.f32" else root/"result"/"bundle"
                return self.reply((folder/self.path[1:]).read_bytes(), mime="application/octet-stream")
        if stage in ("checking", "fitting"):
            return self.reply({"error": "Job running"}, 409)
        if self.command == "DELETE" and self.path == "/session":
            for p in root.iterdir():
                if p.is_dir():
                    shutil.rmtree(p)
                else:
                    p.unlink()
            job.state = {"stage":"capture"}
            return self.reply(job.state)
        if self.command == "POST" and self.path == "/approve" and stage == "review":
            dest = job.options.output
            if dest.exists():
                return self.reply({"error":"Choose a new output directory."},409)
            shutil.copyfile(root/"motion.f32", root/"result"/"motion.f32")
            (root/"result").rename(dest)
            for p in root.iterdir():
                p.unlink()
            job.state = {"stage":"saved"}
            return self.reply(job.state)
        if stage in ("capture","retake","failed"):
            if self.command == "PUT" and self.path in {"/media/"+k for k in SLOTS}:
                slot = self.path.split("/")[-1]
                limit = (512 if slot=="video" else 24)*1024*1024
                size = self.headers.get("Content-Length","")
                if not size.isdigit() or len(size)>10 or not 0<int(size)<=limit:
                    return self.reply({"error":"Missing size or file too large"},413)
                self.connection.settimeout(120)
                remaining = int(size)
                with (root/"receiving").open("wb") as out:
                    while remaining:
                        chunk = self.rfile.read(min(remaining, 256*1024))
                        if not chunk:
                            return self.reply({"error":"Incomplete upload"},400)
                        out.write(chunk)
                        remaining -= len(chunk)
                (root/"receiving").replace(root/slot)
                return self.reply({"received":slot})
            if self.command == "POST" and self.path == "/build":
                if not all((root/k).is_file() for k in SLOTS):
                    return self.reply({"error":"All eight photos and the video are required."},400)
                job.start()
                return self.reply(job.state,202)
        self.reply({"error":"Invalid capture step"},409)

    do_GET = do_PUT = do_POST = do_DELETE = handle_request


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    for name in ["task","models","output"]:
        p.add_argument("--"+name, type=Path, required=True)
    p.add_argument("--budget",type=int,default=150000,choices=[150000])
    args = p.parse_args()
    token = os.environ.get("STUDIO_TOKEN","")
    if len(token)<32 or args.output.exists() or not args.task.is_file() or not args.models.is_dir():
        p.error("Provide a long private token, local models and a fresh destination.")
    os.umask(0o077)
    with tempfile.TemporaryDirectory(dir=args.output.parent) as root, HTTPServer(("127.0.0.1",8765), Handler) as server:
        server.job = Job(Path(root),args)
        server.auth = ("Bearer "+token).encode()
        server.serve_forever()

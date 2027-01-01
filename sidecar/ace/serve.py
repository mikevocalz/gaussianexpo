"""One Audio2Face host for every face: Natalie's and the personas'.

Wraps a local NVIDIA ACE A2F controller in the endpoint moyolearn's ADR-112
specifies and `packages/voice/src/a2f.ts` calls:

    POST /v1/face    audio in the body; x-a2f-emotion and
                     x-a2f-emotion-intensity optionally name the emotion
                     -> {"fps", "names", "frames", "emotion"}
    GET  /v1/health  -> 200 once the controller answers

`content-type: audio/L16; rate=24000` bodies are raw little-endian PCM (what a
live voice sends); anything else goes through ffmpeg. Audio is held in memory
for one request and never written to disk or logged. Binds to loopback unless
told otherwise, and then insists on a token.
"""
import argparse
import hmac
import json
import os
import re
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import BoundedSemaphore

if __package__:
    from .bake import mapping
else:
    from bake import mapping

RATE = 16000
MAX_BYTES = 8 * 1024 * 1024
MAX_SECONDS = 60
INTENSITY = {"none": 0., "low": .35, "med": .6, "high": .9}
# The tone palette's words for a feeling, as the controller's.
FEELING = {"joy": "joy", "warmth": "joy", "concern": "sadness", "neutral": "neutral"}


class BadRequest(ValueError):
    pass


def decode(body, content_type):
    """16 kHz mono int16 PCM from a request body."""
    kind = content_type.lower()
    raw = ["-f", "wav"] if "wav" in kind else []
    if kind.startswith("audio/l16"):
        rate = re.search(r"rate\s*=\s*(\d+)", kind)
        rate = int(rate[1]) if rate else RATE
        if not 8000 <= rate <= 48000 or len(body) % 2:
            raise BadRequest("Expected 16-bit PCM at 8 to 48 kHz")
        if rate == RATE:
            return body
        raw = ["-f", "s16le", "-ar", str(rate), "-ac", "1"]
    try:
        done = subprocess.run(
            ["ffmpeg", "-v", "error", "-protocol_whitelist", "pipe", *raw, "-i", "pipe:0", "-ar", str(RATE), "-ac", "1",
             "-t", str(MAX_SECONDS), "-f", "s16le", "pipe:1"],
            input=body, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True, timeout=20)
    except subprocess.CalledProcessError as error:
        raise BadRequest("Undecodable audio") from error
    return done.stdout


def requests(pcm, feeling=None, strength=.6):
    """The controller's stream; a named feeling leads, otherwise the voice decides."""
    from nvidia_ace.audio.v1_pb2 import AudioHeader
    from nvidia_ace.controller.v1_pb2 import AudioStream, AudioStreamHeader
    from nvidia_ace.a2f.v1_pb2 import (AudioWithEmotion, EmotionPostProcessingParameters,
                                       EmotionWithTimeCode)

    yield AudioStream(audio_stream_header=AudioStreamHeader(
        audio_header=AudioHeader(samples_per_second=RATE, channel_count=1, bits_per_sample=16,
                                 audio_format=AudioHeader.AUDIO_FORMAT_PCM),
        emotion_post_processing_params=EmotionPostProcessingParameters(
            emotion_contrast=1., live_blend_coef=.7, enable_preferred_emotion=feeling is not None,
            preferred_emotion_strength=.7, emotion_strength=strength, max_emotions=3)))
    for i in range(0, len(pcm), 2 * RATE):
        emotions = [EmotionWithTimeCode(time_code=0., emotion={feeling: 1.})] \
            if feeling and i == 0 else []
        yield AudioStream(audio_with_emotion=AudioWithEmotion(
            audio_buffer=pcm[i:i + 2 * RATE], emotions=emotions))
    yield AudioStream(end_of_audio=AudioStream.EndOfAudio())


def collect(messages):
    """Named frames and the strongest emotion heard, from the controller's answer."""
    from nvidia_ace.emotion_aggregate.v1_pb2 import EmotionAggregate

    names, rows, heard, success = None, [], {}, False
    for msg in messages:
        if msg.HasField("status"):
            if msg.status.code not in (0, 1, 2):
                raise RuntimeError("Controller refused the audio")
            success |= msg.status.code == 0
        elif msg.HasField("animation_data_stream_header"):
            names = list(msg.animation_data_stream_header.skel_animation_header.blend_shapes)
            mapping(names)  # refuses anything but unique ARKit speech channels
        elif msg.HasField("animation_data"):
            data = msg.animation_data
            rows += [(w.time_code, list(w.values)) for w in data.skel_animation.blend_shape_weights]
            found = EmotionAggregate()
            if "emotion_aggregate" in data.metadata and \
                    data.metadata["emotion_aggregate"].Unpack(found):
                for key in found.a2e_output:
                    for name, value in key.emotion.items():
                        heard[name] = heard.get(name, 0.) + value
    if not success or not names or not rows:
        raise RuntimeError("No animation came back")
    return names, rows, max(heard, key=heard.get) if heard else None


def performance(names, rows, seconds, fps=30):
    """Evenly spaced frames that cover `seconds`, weights within 0 and 1."""
    frames, j = [], 0
    for i in range(max(1, round(seconds * fps))):
        t = i / fps
        while j + 1 < len(rows) and rows[j + 1][0] <= t:
            j += 1
        (a, x), (b, y) = rows[j], rows[min(j + 1, len(rows) - 1)]
        f = min(1., max(0., (t - a) / (b - a))) if b > a else 0.
        frames.append([round(min(1., max(0., p + f * (q - p))), 4)
                       for p, q in zip(x, y, strict=True)])
    return {"fps": fps, "names": names, "frames": frames}


def ace(address):
    """Runs one utterance through the controller at `address`."""
    import grpc
    from nvidia_ace.services.a2f_controller.v1_pb2_grpc import A2FControllerServiceStub

    channel = grpc.insecure_channel(address)
    stub = A2FControllerServiceStub(channel)

    def run(pcm, feeling, strength):
        return collect(stub.ProcessAudioStream(requests(pcm, feeling, strength), timeout=20))

    def ready():
        try:
            grpc.channel_ready_future(channel).result(timeout=1)
            return True
        except grpc.FutureTimeoutError:
            return False
    return run, ready


def handler(run, ready, token, streams):
    slots = BoundedSemaphore(streams)

    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"
        timeout = 15

        def answer(self, status, value):
            body = json.dumps(value, allow_nan=False, separators=(",", ":")).encode()
            self.send_response(status)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(body)))
            if status >= 400:
                self.send_header("connection", "close")
                self.close_connection = True
            self.end_headers()
            self.wfile.write(body)

        def allowed(self):
            given = self.headers.get("authorization", "")
            if not token or hmac.compare_digest(given.encode(), f"Bearer {token}".encode()):
                return True
            self.answer(401, {"error": "unauthorized"})
            return False

        def do_GET(self):
            if self.path != "/v1/health":
                return self.answer(404, {"error": "not found"})
            if self.allowed():
                up = ready()
                self.answer(200 if up else 503, {"ok": up})

        def do_POST(self):
            if self.path != "/v1/face":
                return self.answer(404, {"error": "not found"})
            if not self.allowed():
                return
            size = self.headers.get("content-length", "")
            if not (size.isascii() and size.isdigit()) or not 0 < int(size) <= MAX_BYTES:
                return self.answer(413, {"error": "audio missing or too large"})
            body = self.rfile.read(int(size))
            # A late face is worth nothing, so a full host says so at once.
            if not slots.acquire(blocking=False):
                return self.answer(503, {"error": "busy"})
            try:
                pcm = decode(body, self.headers.get("content-type", ""))
                if len(pcm) < RATE // 5:
                    raise BadRequest("Send at least a tenth of a second")
                named = self.headers.get("x-a2f-emotion", "").lower()
                feeling = FEELING.get(named)
                strength = INTENSITY.get(
                    self.headers.get("x-a2f-emotion-intensity", "med").lower(), .6)
                names, rows, heard = run(pcm, feeling, strength)
                self.answer(200, {**performance(names, rows, len(pcm) / 2 / RATE),
                                  "emotion": heard})
            except BadRequest as error:
                self.answer(400, {"error": str(error)})
            except Exception as error:  # the caller plays the voice either way
                print(f"face failed: {type(error).__name__}", file=sys.stderr)
                self.answer(502, {"error": "no face"})
            finally:
                slots.release()

        def log_message(self, *args):
            pass

    return Handler


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8011)
    parser.add_argument("--ace", default="127.0.0.1:52000", help="A2F controller address")
    parser.add_argument("--streams", type=int, default=4, help="faces computed at once")
    args = parser.parse_args()
    token = os.environ.get("AUDIO2FACE_TOKEN", "").strip()
    if args.host not in ("127.0.0.1", "::1", "localhost") and not token:
        parser.error("Set AUDIO2FACE_TOKEN before listening beyond this machine")
    run, ready = ace(args.ace)
    server = ThreadingHTTPServer((args.host, args.port), handler(run, ready, token, args.streams))
    server.daemon_threads = True
    print(f"Faces at http://{args.host}:{args.port}/v1/face", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()

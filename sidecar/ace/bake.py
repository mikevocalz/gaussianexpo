"""Bake speech with a local NVIDIA ACE controller. No model runs on the headset."""
import argparse
import hashlib
import json
import math
import struct
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

if __package__:
    from .order import OPENXR
else:
    from order import OPENXR

# Semantic approximation, not a learned inverse of Google's expression mapper.
PAIRS = {
    "browDown": "brow_lowerer", "browOuterUp": "outer_brow_raiser",
    "cheekSquint": "cheek_raiser", "eyeBlink": "eyes_closed",
    "eyeSquint": "lid_tightener", "eyeWide": "upper_lid_raiser",
    "mouthDimple": "dimpler", "mouthFrown": "lip_corner_depressor",
    "mouthLowerDown": "lower_lip_depressor", "mouthPress": "lip_pressor",
    "mouthSmile": "lip_corner_puller", "mouthStretch": "lip_stretcher",
    "mouthUpperUp": "upper_lip_raiser", "noseSneer": "nose_wrinkler",
}
TARGETS = {
    "jawOpen": "jaw_drop", "jawForward": "jaw_thrust",
    "jawLeft": "jaw_sideways_left", "jawRight": "jaw_sideways_right",
    "mouthLeft": "mouth_left", "mouthRight": "mouth_right",
    "mouthClose": "lips_toward", "tongueOut": "tongue_out",
    "mouthShrugLower": "chin_raiser_b", "mouthShrugUpper": "chin_raiser_t",
    "mouthFunnel": "lip_funneler_lb lip_funneler_lt lip_funneler_rb lip_funneler_rt",
    "mouthPucker": "lip_pucker_l lip_pucker_r", "cheekPuff": "cheek_puff_l cheek_puff_r",
    "mouthRollLower": "lip_suck_lb lip_suck_rb", "mouthRollUpper": "lip_suck_lt lip_suck_rt",
    "browInnerUp": "inner_brow_raiser_l inner_brow_raiser_r",
}
for label, suffix in (("Left", "_l"), ("Right", "_r")):
    for source, dest in PAIRS.items():
        TARGETS[source + label] = dest + suffix
INDEX = {k.lower(): [OPENXR.index(d) for d in v.split()] for k, v in TARGETS.items()}


def mapping(names):
    keys = [s.lower() for s in names]
    if len(set(keys)) != len(keys) or not {"jawopen", "mouthclose", "mouthsmileleft",
                                          "mouthsmileright"} <= set(keys):
        raise ValueError("Expected unique named ARKit speech channels")
    return [INDEX.get(k, []) for k in keys]


def convert(indices, values):
    frame = [0.] * 68
    for targets, value in zip(indices, values, strict=True):
        if not math.isfinite(value):
            raise ValueError("Nonfinite weight")
        for i in targets:
            frame[i] = min(1., max(0., value))
    return frame


def resample(rows, samples):
    count = (samples * 30 + 15999) // 16000
    if not rows or rows[0][0] > .1 or abs(rows[-1][0] - samples / 16000) > .12:
        raise ValueError("Animation does not cover the audio")
    last = -1.
    for t, _ in rows:
        if not math.isfinite(t) or t < 0 or t <= last or (last >= 0 and t-last > .15):
            raise ValueError("Invalid timecode or missing frames")
        last = t
    output = bytearray()
    j = 0
    for i in range(count):
        t = i / 30
        while j + 1 < len(rows) and rows[j+1][0] <= t:
            j += 1
        start, a = rows[j]
        end, b = rows[min(j+1, len(rows)-1)]
        f = max(0., (t-start)/(end-start)) if end > start else 0.
        output.extend(struct.pack("<68f", *(x + f*(y-x) for x, y in zip(a, b, strict=True))))
    return output


def requests(pcm, strength):
    from nvidia_ace.audio.v1_pb2 import AudioHeader
    from nvidia_ace.controller.v1_pb2 import AudioStream, AudioStreamHeader
    from nvidia_ace.a2f.v1_pb2 import AudioWithEmotion, EmotionPostProcessingParameters

    yield AudioStream(audio_stream_header=AudioStreamHeader(
        audio_header=AudioHeader(samples_per_second=16000, channel_count=1,
                                 bits_per_sample=16, audio_format=AudioHeader.AUDIO_FORMAT_PCM),
        emotion_post_processing_params=EmotionPostProcessingParameters(
            emotion_contrast=1., live_blend_coef=.7, enable_preferred_emotion=False,
            emotion_strength=strength, max_emotions=3)))
    for i in range(0, len(pcm), 32000):
        yield AudioStream(audio_with_emotion=AudioWithEmotion(audio_buffer=pcm[i:i+32000]))
    yield AudioStream(end_of_audio=AudioStream.EndOfAudio())


def receive(messages):
    from nvidia_ace.emotion_aggregate.v1_pb2 import EmotionAggregate

    rows, emotions = [], []
    indices = None
    success = False
    for msg in messages:
        if msg.HasField("status"):
            if msg.status.code not in (0, 1, 2):
                raise RuntimeError(msg.status.message)
            success |= msg.status.code == 0
        elif msg.HasField("animation_data_stream_header"):
            if indices is not None:
                raise ValueError("Duplicate header")
            indices = mapping(msg.animation_data_stream_header.skel_animation_header.blend_shapes)
        elif msg.HasField("animation_data"):
            if indices is None:
                raise ValueError("Missing header")
            data = msg.animation_data
            for item in data.skel_animation.blend_shape_weights:
                rows.append((item.time_code, convert(indices, item.values)))
            agg = EmotionAggregate()
            if "emotion_aggregate" in data.metadata and data.metadata["emotion_aggregate"].Unpack(agg):
                for key in agg.a2e_output:
                    if key.emotion:
                        emotions.append([key.time_code, dict(key.emotion)])
    if not success or not rows or not emotions:
        raise RuntimeError("Require ACE success, Audio2Face frames and Audio2Emotion metadata")
    return rows, emotions


def main():
    import grpc
    from nvidia_ace.services.a2f_controller.v1_pb2_grpc import A2FControllerServiceStub

    parser = argparse.ArgumentParser()
    parser.add_argument("audio", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--port", type=int, default=52000)
    parser.add_argument("--strength", type=float, default=.6)
    args = parser.parse_args()
    if args.output.exists() or not 0 < args.strength <= 1 or not 0 < args.port < 65536:
        parser.error("Choose a fresh directory, valid port and strength in (0,1]")
    source = args.audio.read_bytes()
    pcm = subprocess.run(["ffmpeg", "-v", "error", "-f", "wav", "-i", "pipe:0",
                          "-ar", "16000", "-ac", "1", "-f", "s16le", "pipe:1"],
                         input=source, stdout=subprocess.PIPE, check=True).stdout
    if not pcm or not any(pcm):
        raise ValueError("Supply a voiced WAV")
    with grpc.insecure_channel(f"127.0.0.1:{args.port}") as channel:
        responses = A2FControllerServiceStub(channel).ProcessAudioStream(
            requests(pcm, args.strength), timeout=180)
        rows, emotions = receive(responses)
    out = resample(rows, len(pcm)//2)
    info = dict(frames=len(out)//272, channels=68, fps=30, dtype="float32-le",
                controls="speech-68.f32", audio="voice.wav", strength=args.strength,
                audioSHA256=hashlib.sha256(source).hexdigest(),
                controlsSHA256=hashlib.sha256(out).hexdigest(), a2e=emotions)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.output.parent) as temp:
        dest = Path(temp)/"performance"
        dest.mkdir()
        (dest/"speech-68.f32").write_bytes(out)
        (dest/"voice.wav").write_bytes(source)
        (dest/"performance.json").write_text(json.dumps(info, allow_nan=False))
        dest.rename(args.output)


if __name__ == "__main__":
    main()

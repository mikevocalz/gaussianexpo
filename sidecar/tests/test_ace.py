import ast
import struct
import unittest
from pathlib import Path
from sidecar.ace.bake import OPENXR, convert, mapping, resample, receive, requests

NAMES = ["JawOpen", "mouthClose", "MouthSmileLeft", "mouthSmileRight", "eyeLookUpLeft"]


class AceTests(unittest.TestCase):
    def test_order(self):
        src = Path(__file__).parents[1] / "studio.py"
        value = next(n.value for n in ast.parse(src.read_text()).body
                     if isinstance(n, ast.Assign) and n.targets[0].id == "OPENXR")
        self.assertEqual(OPENXR, value.func.value.value.split())

    def test_named_mapping(self):
        row = convert(mapping(NAMES), [1.1, -.1, .6, .2, 1])
        self.assertEqual([row[24], row[50], row[32], row[33], row[20]], [1, 0, .6, .2, 0])
        for names in (NAMES[:-2], NAMES + ["jawopen"]):
            self.assertRaises(ValueError, mapping, names)
        for values in ([0]*4, [float("nan")]*5):
            self.assertRaises(ValueError, convert, mapping(NAMES), values)

    def test_clock(self):
        rows = [(0., [0.]*68), (2/30, [1.]*68)]
        data = resample(rows, 1600)
        self.assertEqual(len(data), 3*272)
        self.assertEqual(struct.unpack_from("<f", data, 272)[0], .5)
        for invalid in ([], rows[::-1], rows + rows, rows[:1]+[(.9, rows[1][1])]):
            self.assertRaises(ValueError, resample, invalid, 1600)

    def test_protocol(self):
        try:
            from nvidia_ace.controller.v1_pb2 import AnimationDataStream
            from nvidia_ace.emotion_aggregate.v1_pb2 import EmotionAggregate
        except ImportError:
            self.skipTest("Optional NVIDIA ACE protocol wheel")
        packets = list(requests(bytes(32002), .6))
        self.assertTrue(packets[-1].HasField("end_of_audio"))
        self.assertEqual(len(packets), 4)
        header, data, status = [AnimationDataStream() for _ in range(3)]
        header.animation_data_stream_header.skel_animation_header.blend_shapes.extend(NAMES)
        anim = data.animation_data
        anim.skel_animation.blend_shape_weights.add(values=[.5, 0, 0, 0, 0])
        status.status.code = 0
        self.assertRaises(RuntimeError, receive, [header, data, status])
        agg = EmotionAggregate()
        agg.a2e_output.add().emotion["joy"] = .5
        anim.metadata["emotion_aggregate"].Pack(agg)
        rows, emotions = receive([header, data, status])
        self.assertEqual(rows[0][1][24], .5)
        self.assertEqual(emotions[0][1]["joy"], .5)
        status.status.code = 3
        self.assertRaises(RuntimeError, receive, [header, data, status])

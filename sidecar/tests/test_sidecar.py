import io
import json
from pathlib import Path
import tempfile
import unittest
from zipfile import ZipFile

import numpy as np
from PIL import Image
import torch

from sidecar import bundle, pipeline, registry, remote
from sidecar.reconstruct_single import Reconstructor, rays


class Architecture(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(2)
        torch.manual_seed(15)
        self.model = Reconstructor(8, 8)
        self.atlas = torch.zeros(3, 8, 8)
        self.body = torch.zeros(1, 8, 8)

    def test_synthesis_and_observation(self):
        portrait = torch.rand(2, 3, 32, 32)
        angles = torch.tensor([-.6, .1, .6])
        rgb, depth = self.model.synth(portrait, angles)
        self.assertEqual(rgb.shape, (2, 3, 3, 32, 32))
        self.assertEqual(depth.shape, (2, 1, 16, 16))
        d, m = rays(angles, 8).chunk(2, 1)
        self.assertLess((d * m).sum(1).abs().max().item(), 1e-5)
        self.body[:, 6:] = 1
        sums, w = self.model.observe(portrait, angles, self.atlas, self.body)
        self.assertEqual(sums.shape, (2, 8, 8, 8))
        self.assertEqual(w.shape, (2, 1, 8, 8))
        rows, delta = self.model.decode(sums, w, self.atlas)
        self.assertEqual(rows.shape, (2, 23, 8, 8))
        self.assertEqual(delta.shape, (2, 3, 8, 8))
        self.assertTrue(torch.isfinite(rows).all())
        self.assertTrue(torch.allclose(rows[:, 19:].norm(dim=1), torch.ones_like(w[:, 0])))

    def test_invisible_refresh_is_noop(self):
        atlas = self.atlas.clone()
        atlas[0] = 3
        sample, weight = self.model.observe(torch.rand(2, 3, 16, 16), torch.zeros(1),
                                             atlas, self.body, refresh=True)
        self.assertEqual(sample.count_nonzero(), 0)
        self.assertEqual(weight.count_nonzero(), 0)

    def test_region_budget(self):
        rows = torch.zeros(50, 23)
        rows[:, 19] = 1
        rows[:, 0] = torch.arange(50)
        rows[-3:, 15] = -20
        labels = torch.zeros(50, dtype=torch.long)
        labels[-3:] = torch.tensor([1, 2, 3])
        result = bundle.prune(rows, labels, 9)
        self.assertEqual(len(result), 9)
        self.assertEqual(result[-3:, 0].tolist(), [47, 48, 49])
        with self.assertRaises(ValueError):
            bundle.prune(rows, labels, 3)

    def test_registry_never_downloads_or_substitutes_mock(self):
        with self.assertRaises(FileNotFoundError):
            registry.load("missing.pt", "0"*64, "cpu")
        with self.assertRaises(ValueError):
            registry.resolve("hf://org/model@main/x.pt")
        with self.assertRaises(ValueError):
            registry.load(__file__, "0"*64, "cpu")

    def test_fixture_and_incremental_writer(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            fixture = root / "fixture"
            pipeline.mock(fixture)
            m = json.loads((fixture / "manifest.json").read_text())
            self.assertIn("MOCK", m["provenance"])
            assets = dict(pack=(fixture / "rig.gnmpack").read_bytes(), vertex_uv=torch.zeros(3, 2),
                          atlas=self.atlas, rest=self.atlas, body=self.body, labels=torch.ones(1, 8, 8, dtype=torch.long))
            # In-memory random tensor shape test only. No checkpoint is written.
            with torch.no_grad():
                self.model.uv.offset.bias[3] = 5
            for i in [1, 2]:
                Image.fromarray(np.full((24, 24, 3), 40*i, dtype=np.uint8)).save(root / f"{i}.png")
            def create(i, dest, prior=None):
                pipeline.reconstruct(self.model, assets, "a"*64, [(root / f"{i}.png", 0)],
                                     root / dest, "visionOS27", root / prior if prior else None)
            create(1, "first")
            with self.assertRaisesRegex(ValueError, "no new"):
                create(1, "dup", "first")
            create(2, "second", "first")
            state = bundle.read_state(root / "second", "a"*64, "visionOS27")
            self.assertEqual((state[3], len(state[2])), (1, 2))
            with self.assertRaises(ValueError):
                bundle.read_state(root / "second", "b"*64, "visionOS27")
            buf = io.BytesIO()
            with ZipFile(buf, "w") as archive:
                for p in (root / "first").rglob("*"):
                    if p.is_file():
                        archive.write(p, p.relative_to(root / "first"))
            remote.receive(buf, root / "remote", "a"*64, "visionOS27")
            self.assertEqual((root / "first/splats.ply").read_bytes(), (root / "remote/splats.ply").read_bytes())
            (root / "first/splats.ply").write_bytes(b"damaged")
            with self.assertRaisesRegex(ValueError, "corrupt"):
                create(2, "corrupt", "first")
            self.assertFalse((root / "corrupt").exists())

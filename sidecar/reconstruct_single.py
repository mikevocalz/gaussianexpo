"""Single-image research architecture. There are no bundled model parameters."""
import torch
from torch import nn
from torch.nn import functional as F


def block(n, width):
    return nn.Sequential(nn.Conv2d(n, width, 3, padding=1), nn.GroupNorm(4, width), nn.SiLU())


def rays(angles, size):
    """Orthographic Plücker rays, cameras orbiting the head about +Y."""
    axis = torch.linspace(-1, 1, size, device=angles.device, dtype=angles.dtype)
    y, x = torch.meshgrid(-axis, axis, indexing="ij")
    c, s = angles.cos(), angles.sin()
    z = torch.zeros_like(c)
    right = torch.stack((c, z, -s), 1)
    direction = torch.stack((-s, z, -c), 1)[:, :, None, None].expand(-1, -1, size, size)
    origin = right[:, :, None, None] * x + angles.new_tensor([0, 1, 0])[None, :, None, None] * y
    return torch.cat([direction, torch.linalg.cross(origin, direction, dim=1)], 1)


class Synthesizer(nn.Module):
    """Depth-conditioned view generator with shared identity and cross-view mixing."""

    def __init__(self, width):
        super().__init__()
        self.encoder = nn.Sequential(block(3, width), nn.AvgPool2d(2), block(width, width))
        self.depth = nn.Conv2d(width, 1, 1)
        self.condition = block(width + 7, width)
        self.mix = nn.MultiheadAttention(width, 4, batch_first=True)
        self.to_rgb = nn.Sequential(block(width, width), nn.Conv2d(width, 3, 1), nn.Sigmoid())

    def forward(self, image, angles):
        if image.ndim != 4 or image.shape[1] != 3 or image.shape[2] != image.shape[3] or image.size(2) % 2:
            raise ValueError("expected square even-size BCHW RGB")
        if angles.ndim != 1 or not 1 <= angles.numel() <= 16:
            raise ValueError("expected 1 to 16 camera angles in radians")
        source = self.encoder(image)
        b, channels, h, _ = source.shape
        count = angles.numel()
        depth = self.depth(source)
        cond = torch.cat((source, depth), 1)[:, None].expand(-1, count, -1, -1, -1)
        camera = rays(angles, h)[None].expand(b, -1, -1, -1, -1)
        views = self.condition(torch.cat((cond, camera), 2).flatten(0, 1))
        tokens = views.mean((2, 3)).reshape(b, count, channels)
        mixed, _ = self.mix(tokens, tokens, tokens, need_weights=False)
        views = views + mixed.flatten(0, 1)[:, :, None, None]
        rgb = F.interpolate(self.to_rgb(views), scale_factor=2, mode="bilinear", align_corners=False)
        return rgb.reshape(b, count, 3, h * 2, h * 2), depth


class UVEncoder(nn.Module):
    """Aggregate observations in a common atlas. Keep visibility separate from pose."""

    def __init__(self, width, size):
        super().__init__()
        self.query = nn.Parameter(torch.empty(1, width, size, size))
        nn.init.normal_(self.query, std=0.02)
        self.encoder = nn.Sequential(block(9, width), nn.AvgPool2d(2), block(width, width))
        self.offset = nn.Conv2d(width, 4, 1)
        self.body_alignment = nn.Conv2d(width, 2, 1)

    def forward(self, images, angles, atlas, body):
        b, count, _, h, w = images.shape
        size = self.query.shape[-1]
        if count != angles.numel() or atlas.shape != (3, size, size) or body.shape != (1, size, size):
            raise ValueError("camera, UV or clothing mask mismatch")
        camera = rays(angles, h)[None].expand(b, -1, -1, -1, -1)
        features = self.encoder(torch.cat((images, camera), 2).flatten(0, 1))
        x, y, z = atlas.unbind()
        a = angles[:, None, None]
        grid = torch.stack((x * a.cos() - z * a.sin(), -y.expand(count, -1, -1)), -1)
        grid = grid.repeat(b, 1, 1, 1)
        initial = F.grid_sample(features, grid, align_corners=True) + self.query
        correction = self.offset(initial)
        offset = correction[:, :2] + body * self.body_alignment(initial)
        grid = grid + 0.25 * offset.tanh().movedim(1, -1)
        sampled = F.grid_sample(features, grid, align_corners=True)
        valid = (grid.abs() <= 1).all(-1).unsqueeze(1)
        # Predicted visibility and positive normal/view cosine.
        weight = correction[:, 2:3].sigmoid() * correction[:, 3:4].tanh().clamp_min(0) * valid
        return (sampled * weight).reshape(b, count, -1, size, size).sum(1), weight.reshape(b, count, 1, size, size).sum(1)


class Reconstructor(nn.Module):
    def __init__(self, width=32, size=128):
        super().__init__()
        self.synth = Synthesizer(width)
        self.uv = UVEncoder(width, size)
        self.decoder = nn.Sequential(block(width, width), block(width, width), nn.Conv2d(width, 23, 1))

    def observe(self, image, angles, atlas, body, *, refresh=False):
        # Refresh uses measured pixels only. Camera yaw comes from the observation.
        if refresh:
            return self.uv(image[:, None], angles, atlas, body)
        views, _ = self.synth(image, angles)
        all_views = torch.cat((image[:, None], views), 1)
        return self.uv(all_views, F.pad(angles, (1, 0)), atlas, body)

    def decode(self, sums, weights, rest):
        if weights.shape != sums[:, :1].shape or rest.shape != (3, *sums.shape[-2:]):
            raise ValueError("incompatible atlas")
        latent = self.uv.query + sums / weights.clamp_min(1e-6)
        raw = self.decoder(latent)
        delta = 0.025 * raw[:, :3].tanh()
        # Existing 3DGS binary PLY property order. Scale and opacity are pre-activation.
        rotation = raw[:, 19:23] + raw.new_tensor([1, 0, 0, 0])[None, :, None, None]
        rows = torch.cat((rest + delta, raw[:, 3:15], raw[:, 15:16],
                          raw[:, 16:19].clamp(-5, 2) - 6, F.normalize(rotation, dim=1)), 1)
        return rows, delta

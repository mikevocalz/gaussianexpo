"""Lower-bust presentation, composited beneath the likeness instead of baked into it."""
import argparse
from pathlib import Path

import numpy as np
from PIL import Image

COLOR = (134, 164, 221)
PEAK_ALPHA = 0.24


def halo_tile(width=128, height=32):
    """Return a transparent RGBA backplate with smooth, fully transparent edges."""
    yy, xx = np.meshgrid(
        np.linspace(-1, 1, height), np.linspace(-1, 1, width), indexing="ij"
    )
    distance = xx**2 + yy**2
    alpha = PEAK_ALPHA * np.maximum(0.0, 1.0 - distance)**3
    tile = np.empty((height, width, 4), dtype=np.uint8)
    tile[:, :, :3] = COLOR
    tile[:, :, 3] = np.rint(255 * alpha).astype("uint8")
    return Image.fromarray(tile)


def preview_backdrop(side, show_glow=True):
    """Use the preview camera's lower-bust position, independent of texture pixels."""
    background = Image.new("RGBA", (side, side), (21, 24, 31, 255))
    if show_glow:
        width, height = max(2, round(.91 * side)), max(2, round(.23 * side))
        tile = halo_tile().resize((width, height), Image.Resampling.BILINEAR)
        # Geometry starts fading at 1.405m. The offline camera looks at 1.55m.
        y = round((.48 + 2.8 * (1.55 - 1.405)) * side)
        background.alpha_composite(tile, ((side - width) // 2, y - height // 2))
    return np.asarray(background)[:, :, :3]


def composite_preview(rgb, alpha, *, show_glow=True):
    """Layer opaque skin identically with or without the halo."""
    background = preview_backdrop(rgb.shape[0], show_glow)
    return np.clip(rgb * alpha + background * (1 - alpha), 0, 255).astype("uint8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("png", type=Path)
    args = parser.parse_args()
    halo_tile().save(args.png, optimize=True)

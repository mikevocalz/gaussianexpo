"""Private-fit texture blending and lower-bust presentation."""
import numpy as np


def smoothstep(low, high, values):
    x = np.clip((values - low) / (high - low), 0, 1)
    return x * x * (3 - 2 * x)


def match_exposure(reference, source, overlap):
    """Conservatively align channels to the frontal photo using matched surface samples."""
    # Exclude clipped/specular and very dark samples. Never alter the anchor image.
    valid = (overlap & (reference.min(axis=1) > 16) & (reference.max(axis=1) < 232)
             & (source.min(axis=1) > 16) & (source.max(axis=1) < 232))
    if np.count_nonzero(valid) < 128:
        return source
    gain = np.clip(np.median(reference[valid] / source[valid], axis=0), .83, 1.20)
    # Use a common exposure correction plus a smaller white-balance correction.
    exposure = np.median(gain)
    gain = exposure + (gain - exposure) * .50
    return np.clip(source * gain, 0, 255)


def bust_fade(vertices, is_hand):
    """Blend the lower bust and lateral shoulder edges out in model space."""
    y = smoothstep(1.405, 1.463, vertices[:, 1])
    side = 1 - smoothstep(.121, .148, np.abs(vertices[:, 0]))
    return np.where(is_hand, 1., np.minimum(y, side))


def finish_bust(points, colors, is_hand):
    """A subtle cool edge under the shoulders; face, hair and hands are untouched."""
    rise = smoothstep(1.407, 1.423, points[:, 1])
    fall = 1 - smoothstep(1.431, 1.483, points[:, 1])
    tint = np.where(is_hand, 0., .20 * rise * fall)
    return colors * (1 - tint[:, None]) + np.array([104., 127., 165.]) * tint[:, None]


def selfie_masks(photo, model_path):
    """Return foreground and hair confidence in source pixels."""
    import mediapipe as mp
    from mediapipe.tasks.python import BaseOptions, vision

    options = vision.ImageSegmenterOptions(base_options=BaseOptions(model_asset_path=str(model_path)),
                                          output_confidence_masks=True)
    with vision.ImageSegmenter.create_from_options(options) as segmenter:
        if not segmenter.labels or [x.lower() for x in segmenter.labels[:2]] != ['background', 'hair']:
            raise ValueError('Expected the MediaPipe Selfie Multiclass segmenter')
        result = segmenter.segment(mp.Image(image_format=mp.ImageFormat.SRGB, data=photo))
        background = result.confidence_masks[0].numpy_view().reshape(photo.shape[:2])
        hair = result.confidence_masks[1].numpy_view().reshape(photo.shape[:2])
        return np.clip(1. - background, 0., 1.), np.clip(hair, 0., 1.)

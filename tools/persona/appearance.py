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


def correct_outliers(points, colors, eligible, radius=.003):
    """Replace isolated projection specks only when neighboring samples agree."""
    from scipy.spatial import cKDTree
    result = colors.copy()
    ids = np.flatnonzero(eligible)
    if len(ids)<10:
        return result
    tree = cKDTree(points[ids])
    for start in range(0,len(ids),32768):
        slot = ids[start:start+32768]
        distance, index = tree.query(points[slot], k=10)
        neighbors = colors[ids[index[:,1:]]]
        center = np.median(neighbors,axis=1)
        spread = np.median(np.linalg.norm(neighbors-center[:,None],axis=2),axis=1)
        isolated = (distance[:,-1]<radius) & (np.linalg.norm(colors[slot]-center,axis=1)>np.maximum(45,5*spread))
        result[slot[isolated]] = center[isolated]
    return result


def scalp_transfer(colors, points, rgb, hair_confidence, visible):
    """Use segmented crown evidence only on the upper scalp."""
    alpha = smoothstep(1.647,1.699,points[:,1])*smoothstep(.60,.93,hair_confidence)
    alpha *= visible
    return colors+(rgb-colors)*alpha[:,None]


def align_crown(projected, foreground):
    """Correct vertical drift from an extreme pitch using the central hair silhouette."""
    mid = int(np.median(projected[:,0]))
    width = max(1, int(np.ptp(projected[:,0])*.18))
    start,stop = max(mid-width,0), min(mid+width,foreground.shape[1])
    if stop <= start:
        raise ValueError('Crown lies outside the image')
    band = foreground[:,start:stop]>.75
    if not np.any(band):
        raise ValueError('No crown detected')
    top = np.median(np.argmax(band[:,band.any(0)],axis=0))
    return float(np.clip(top-np.percentile(projected[:,1],1),-.12*len(foreground),.12*len(foreground)))


def fill_scalp(points, colors, confidence, mask, measured, crown_rgb):
    """Fill upper rear scalp gaps from the nearest confidently observed hair."""
    from scipy.spatial import cKDTree
    x,y,z=points.T
    area = np.maximum(smoothstep(1.609,1.68,y)*(1-smoothstep(.044,.087,z)),smoothstep(1.548,1.60,y)*(1-smoothstep(-.017,.021,z)))
    source = (confidence>.75) & mask & (y>1.635)
    if source.sum()<32:
        return colors
    missing = (area>0) & ~source & ~measured
    near = cKDTree(points[source]).query(points[missing],k=6)[1]
    fill = crown_rgb[source][near].mean(axis=1)
    out=colors.copy()
    out[missing]+=(fill-out[missing])*area[missing,None]
    return out

"""Offline mesh attributes for captured avatars. No device or checkpoint required."""
import numpy as np


def components(triangles, vertex_count):
    """Topology labels only. Semantic names require verified asset-specific metadata."""
    t = np.asarray(triangles)
    if t.ndim != 2 or t.shape[1] != 3 or t.dtype.kind not in 'iu':
        raise ValueError('expected integer triangles')
    if np.any(t < 0) or np.any(t >= vertex_count):
        raise ValueError('invalid vertex')
    parent = list(range(vertex_count))

    def root(a):
        while a != parent[a]:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    for a, b, c in t.tolist():
        for v in (b, c):
            x, y = root(a), root(v)
            parent[max(x, y)] = min(x, y)
    return np.unique([root(i) for i in range(vertex_count)], return_inverse=True)[1].reshape(-1)


def surface_ids(triangles, vertex_count, face_ids, count):
    """Validate the bound prefix and explicitly mark unbound splats as -1."""
    labels = components(triangles, vertex_count)
    faces = np.asarray(face_ids)
    if faces.dtype.kind not in 'iu' or faces.ndim != 1 or len(faces) > count:
        raise ValueError('invalid face map')
    if np.any(faces < 0) or np.any(faces >= len(triangles)):
        raise ValueError('unknown face')
    result = np.full(count, -1, dtype=np.int32)
    result[:len(faces)] = labels[np.asarray(triangles)[faces, 0]]
    return result


def local_contrast(xy, samples, regions, weights, radius=7.0):
    """Per-splat reflectance proxy. Remove local illumination within each surface.

    Inputs are projected pixel coordinates, linear luminance, semantic labels
    and calibrated visibility weights. Never infer a BRDF from one observation.
    """
    n = len(xy)
    if xy.shape != (n, 2) or any(v.shape != (n,) for v in (samples, regions, weights)):
        raise ValueError('attribute shape mismatch')
    if not all(np.isfinite(v).all() for v in (xy, samples, weights, regions)):
        raise ValueError('nonfinite observation')
    if not np.isfinite(radius) or radius <= 0 or (samples < 0).any() or (weights < 0).any() or (weights > 1).any():
        raise ValueError('invalid parameters')
    valid = (weights > 0) & (regions >= 0)
    out = np.zeros(n, dtype=np.float32)
    if not valid.any():
        return out
    p = xy[valid] / radius
    w = weights[valid]
    v = samples[valid]
    mean = np.zeros_like(v, dtype=float)
    for offset in ((0, 0), (0.5, 0), (0, 0.5), (0.5, 0.5)):
        key = np.column_stack((regions[valid], np.floor(p + offset)))
        ix = np.unique(key, axis=0, return_inverse=True)[1].reshape(-1)
        mean += (np.bincount(ix, weights=w*v) / np.bincount(ix, weights=w))[ix] / 4
    out[valid] = w * np.clip((v - mean) / np.maximum(mean, 0.01), -0.75, 1.5)
    return out

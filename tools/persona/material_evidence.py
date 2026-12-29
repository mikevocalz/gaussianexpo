"""Fuse already-corresponded, semantically labeled surface observations.

This module does not detect landmarks, infer labels, fit geometry, or remove
directional shadows. RGB gains model only per-view exposure and white balance.
"""
from dataclasses import dataclass
from enum import IntEnum

import numpy as np


class Material(IntEnum):
    UNKNOWN = 0
    SKIN = 1
    BEARD = 2
    BRAIDS = 3
    GLASSES = 4


@dataclass(frozen=True)
class Evidence:
    linear_rgb: np.ndarray
    material: np.ndarray
    support: np.ndarray
    log_gain: np.ndarray
    calibrated: np.ndarray


def _weighted_median(values, weight):
    order = np.argsort(values, kind="stable")
    cumulative = np.cumsum(weight[order])
    return values[order[np.searchsorted(cumulative, cumulative[-1] / 2)]]


def fuse_material_evidence(rgb_srgb, labels, confidence, *, anchor=0,
                           min_overlap=16, min_support=2, agreement=.75):
    """Estimate anchor-relative linear RGB and independent material evidence.

    Inputs are [views, points, 3] sRGB in [0,1], integer Material labels
    [views, points], and [views, points] confidence/visibility in [0,1].
    Point IDs must refer to the same surface points between views. Use UNKNOWN
    or zero confidence for unobserved/occluded points; confidence below .5 is
    ignored. Skin alone estimates camera gains; hair and eyewear cannot drive
    normalization. Glasses labels count as evidence but never emit base RGB.
    Unknown material or unqualified color returns NaN, never a substitute.
    Only use fitting views here; reserve held-out views for evaluation.
    """
    rgb = np.asarray(rgb_srgb, dtype=np.float64)
    labels = np.asarray(labels)
    quality = np.asarray(confidence, dtype=np.float64)
    if rgb.ndim != 3 or rgb.shape[-1] != 3 or labels.shape != rgb.shape[:2] or quality.shape != labels.shape:
        raise ValueError("expected [views, points, 3] RGB and aligned [views, points] labels/confidence")
    views, points = labels.shape
    if (not isinstance(anchor, (int, np.integer)) or not 0 <= anchor < views
            or not isinstance(min_overlap, (int, np.integer)) or min_overlap < 1
            or not isinstance(min_support, (int, np.integer)) or min_support < 1
            or not .5 < agreement <= 1):
        raise ValueError("invalid anchor, support or agreement")
    if (not np.issubdtype(labels.dtype, np.integer)
            or np.any((labels < 0) | (labels > int(Material.GLASSES)))
            or not np.all(np.isfinite(rgb) & (rgb >= 0) & (rgb <= 1))
            or not np.all(np.isfinite(quality) & (quality >= 0) & (quality <= 1))):
        raise ValueError("expected valid material IDs and finite RGB/confidence in [0,1]")

    linear = np.where(rgb <= .04045, rgb / 12.92, ((rgb + .055) / 1.055) ** 2.4)
    visible = quality >= .5
    # Ignore saturated observations, and for calibration ignore near-black
    # samples where quantization would amplify ratios. Hair color may be dark.
    usable = visible & (rgb.max(axis=2) < .98)
    skin = usable & (labels == Material.SKIN) & (rgb.min(axis=2) > .04)
    log_rgb = np.log(np.maximum(linear, 1e-8))
    edges = []
    connected = {anchor}
    for i in range(views):
        for j in range(i + 1, views):
            overlap = skin[i] & skin[j]
            if overlap.sum() < min_overlap:
                continue
            delta = log_rgb[i, overlap] - log_rgb[j, overlap]
            center = np.median(delta, axis=0)
            # Reject pairwise disagreement caused by motion, reflections or
            # local shading changes. Never bridge via an unreliable edge.
            good = np.max(np.abs(delta - center), axis=1) <= .18
            if good.sum() < min_overlap or good.mean() < .6:
                continue
            edges.append((i, j, np.median(delta[good], axis=0), np.sqrt(good.sum())))
    while True:
        expanded = connected | {j if i in connected else i for i, j, _, _ in edges
                                if i in connected or j in connected}
        if expanded == connected:
            break
        connected = expanded
    calibrated = np.array([i in connected for i in range(views)])
    gains = np.zeros((views, 3))
    unknown = {v: c for c, v in enumerate(sorted(connected - {anchor}))}
    if unknown:
        rows, targets = [], []
        for i, j, delta, weight in edges:
            if i not in connected or j not in connected:
                continue
            row = np.zeros(len(unknown))
            if i != anchor:
                row[unknown[i]] = -weight
            if j != anchor:
                row[unknown[j]] = weight
            rows.append(row)
            targets.append(delta * weight)
        matrix = np.asarray(rows)
        target = np.asarray(targets)
        solution = np.linalg.lstsq(matrix, target, rcond=None)[0]
        # Downweight inconsistent cycles without deleting the only bridge.
        weights = np.asarray([w for i, j, _, w in edges if i in connected and j in connected])
        for _ in range(3):
            residual = np.max(np.abs(matrix @ solution - target), axis=1) / weights
            robust = np.sqrt(np.minimum(1., .12 / np.maximum(residual, 1e-8)))
            solution = np.linalg.lstsq(matrix * robust[:, None], target * robust[:, None], rcond=None)[0]
        for v, c in unknown.items():
            if np.max(np.abs(solution[c])) <= np.log(3):
                gains[v] = solution[c]
            else:
                calibrated[v] = False

    corrected = linear * np.exp(gains[:, None, :])
    # A strong disagreement from another labeled observation counts even when
    # that view is unusable for base color. UNKNOWN itself is not a vote.
    votes = np.stack([(quality * (visible & (labels == m))).sum(axis=0)
                      for m in list(Material)[1:]])
    winner = votes.argmax(axis=0) + 1
    mass = votes.sum(axis=0)
    share = votes.max(axis=0) / np.maximum(mass, 1e-8)
    eligible = visible & (labels == winner[None, :])
    counts = eligible.sum(axis=0)
    material = np.where((share >= agreement) & (counts >= min_support), winner, Material.UNKNOWN)
    color = np.full((points, 3), np.nan)
    support = np.where(material != Material.UNKNOWN, counts, 0)
    for point in np.flatnonzero((material > Material.UNKNOWN) & (material < Material.GLASSES)):
        valid = (usable[:, point] & calibrated & eligible[:, point]
                 & (corrected[:, point].max(axis=1) <= 1))
        samples = np.log(np.maximum(corrected[valid, point], 1e-6))
        if len(samples) >= min_support:
            # A material vote is not proof of photometric consistency.
            # Withhold unresolved color when too few views agree.
            center = np.median(samples, axis=0)
            match = np.max(np.abs(samples - center), axis=1) <= .25
            if match.any() and np.ptp(samples[match], axis=0).max() > .25:
                match[:] = False
            valid[np.flatnonzero(valid)[~match]] = False
        if valid.sum() >= min_support:
            for channel in range(3):
                color[point, channel] = _weighted_median(corrected[valid, point, channel], quality[valid, point])
    return Evidence(color, material, support, gains, calibrated)

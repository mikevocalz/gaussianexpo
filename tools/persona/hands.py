"""Gender-selected skinned hand rig, toned from the persona's own observed face skin.

hand-rig.bin, little endian, read by the splat pass's skinned hands:
  'HRG1', u32 version (2), u32 count, u32 bones (20), f32 radius_mm,
  f32 ambient, f32 key, f32 occlusion
  count x { f32 position[3] (mm, wrist at origin, fingers +Y), f32 normal[3],
            f32 albedo[3], f32 ao, f32 fade, f32 armBlend, u8 bone[4] (255 none), f32 weight[4] }
  u32 body splat count (0)
The renderer decodes albedo from sRGB, multiplies it by
(ambient + key*max(0, n.KEY) + .06*n.z) * (1 - occlusion*ao) in linear light and re-encodes to sRGB.
"""
import hashlib
import json
import os
import struct
from pathlib import Path

import numpy as np

# Per template: environment variable with its private path, sha256 of the
# reviewed file and the (ambient, key, occlusion) chosen from its reviewed renders.
TEMPLATES = {
    'male': ('PERSONA_HAND_MALE', 'c7deb7c91c353c2b0360411919ac06d152ed430afad58c554430fb9c5cce23db',
             (.42, .37, .82)),
    'female': ('PERSONA_HAND_FEMALE', '7f5c69d4b9562bcbb65ccb1795474909d6d5ca3a7bc12054d276bcfb68718be9',
               (.53, .285, .62)),
}
JOINTS = 22
BONES = 20
KEY = np.array([-.5, .63, .59])
LUMA = np.array([.25, .63, .12])
GAMMA = 2.2
FACE_REGIONS = ('forehead_region', 'left_cheek_region', 'right_cheek_region')
SPLATS = 45000
RECORD = np.dtype([('p', '<f4', 3), ('n', '<f4', 3), ('c', '<f4', 3), ('ao', '<f4'), ('fade', '<f4'),
                   ('arm', '<f4'), ('bone', 'u1', 4), ('w', '<f4', 4)])


def check(arrays):
    """Validate a hand template's keys, shapes and values; return float32 copies."""
    t = {k: np.asarray(arrays[k]) for k in ('p', 'n', 'c', 'ao', 'j', 'w', 'names')}
    count = len(t['p'])
    shapes = dict(p=(count, 3), n=(count, 3), c=(count, 3), ao=(count,), j=(JOINTS, 3),
                  w=(count, BONES), names=(JOINTS,))
    if count < 1000 or any(t[k].shape != shape for k, shape in shapes.items()):
        raise ValueError('Unexpected hand template shape')
    if t['names'].dtype.kind != 'U':
        raise ValueError('Expected joint names')
    t = {k: v if k == 'names' else v.astype('f4') for k, v in t.items()}
    if not all(np.isfinite(t[k]).all() for k in ('p', 'n', 'c', 'ao', 'j', 'w')):
        raise ValueError('Non-finite hand template values')
    if (t['c'] <= 0).any() or (t['w'] < 0).any() or (t['w'].sum(axis=1) > 1.001).any():
        raise ValueError('Invalid hand template colours or weights')
    if not np.allclose(np.linalg.norm(t['n'], axis=1), 1, atol=1e-3):
        raise ValueError('Hand template normals must be unit length')
    return t


def load(gender):
    variable, digest, _ = TEMPLATES[gender]
    path = Path(os.environ[variable])
    with path.open('rb') as f:
        if hashlib.file_digest(f, 'sha256').hexdigest() != digest:
            raise ValueError(f'Unexpected {gender} hand template')
    with np.load(path, allow_pickle=False) as arrays:
        return check(arrays)


def face_skin(colors, coverage, observed):
    """Median colour of photographed forehead and cheek samples, in 0-255 units."""
    take = observed & (coverage > .5)
    if np.count_nonzero(take) < 64:
        raise ValueError('Too little observed face skin to tone the hands')
    return np.median(colors[take], axis=0)


def _smooth(x):
    y = np.clip(x, 0, 1)
    return y * y * (3 - 2 * y)


def shade(normals, ao, shading):
    ambient, key, occlusion = shading
    light = np.maximum(0, normals @ KEY)
    return (ambient + key * light + .06 * normals[:, 2]) * (1 - occlusion * ao)


def lit(albedo, normals, ao, shading):
    """sRGB colour the renderer shows for sRGB albedo, shaded in linear light."""
    return (albedo ** GAMMA * shade(normals, ao, shading)[:, None]) ** (1 / GAMMA)


def tone(colors, normals, ao, fade, skin, shading):
    """Carry the template's relative texture onto the measured skin colour.

    Albedo is solved per channel so the rig-lit hand, averaged in linear light,
    equals the face skin.
    """
    lum = colors @ LUMA
    rel = lum / lum.mean()
    chroma = colors / colors.mean(axis=0) / rel[:, None]
    texture = (1 + .85 * (rel[:, None] - 1)) * (1 + .5 * (chroma - 1))
    linear = texture ** GAMMA * shade(normals, ao, shading)[:, None]
    base = (np.asarray(skin, float) / 255) / np.average(linear, axis=0, weights=fade) ** (1 / GAMMA)
    return (base * texture).astype('f4')


def rig(template, skin, shading, splats=SPLATS):
    """Return hand-rig records and the radius, drawn from the template's visible forearm and hand."""
    p = template['p']
    fade = _smooth((p[:, 1] + 144) / 104)
    visible = np.flatnonzero(fade * 8 > 1e-3)
    pick = np.sort(np.random.default_rng(0).choice(visible, size=min(splats, len(visible)), replace=False))
    radius = .81 * np.sqrt(len(visible) / len(pick))
    w = template['w'][pick]
    order = np.argsort(-w, axis=1)[:, :4]
    weights = np.take_along_axis(w, order, axis=1)
    records = np.zeros(len(pick), RECORD)
    records['p'], records['n'] = p[pick], template['n'][pick]
    records['ao'], records['fade'] = template['ao'][pick], fade[pick]
    records['c'] = tone(template['c'][pick], records['n'], records['ao'], records['fade'], skin, shading)
    records['arm'] = _smooth((p[pick, 1] + 34) / 55)
    records['bone'] = np.where(weights > 1e-6, order, 255)
    records['w'] = np.where(weights > 1e-6, weights, 0)
    return records, float(radius)


def write(folder, gender, template, skin):
    """Write hand-rig.bin and hand-rig.json for this persona into its output folder."""
    _, digest, shading = TEMPLATES[gender]
    records, radius = rig(template, skin, shading)
    with (folder / 'hand-rig.bin').open('wb') as f:
        f.write(b'HRG1' + struct.pack('<IIIffff', 2, len(records), BONES, radius, *shading))
        f.write(records.tobytes())
        f.write(struct.pack('<I', 0))
    ambient, key, occlusion = shading
    (folder / 'hand-rig.json').write_text(json.dumps({
        'version': 2, 'bodySplats': 0, 'names': [str(x) for x in template['names']],
        'joints': np.round(template['j'].astype(float), 3).tolist(), 'splats': len(records), 'radiusMm': radius,
        'gender': gender, 'template': digest,
        'shading': dict(ambient=ambient, key=key, occlusion=occlusion, source='reviewed persona renders'),
        'skin': dict(rgb=np.round(np.asarray(skin, float), 2).tolist(),
                     source='median observed forehead and cheek splat colour'),
    }, allow_nan=False))

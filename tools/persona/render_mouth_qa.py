"""Render named public GNM template mouth poses to CPU-reference material IDs.

This is a triangle/depth reference for mouth geometry, not a native splat render
or a personal likeness. Requires the same three GNM files as the exporter.
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image

import body
import controls

WIDTH, HEIGHT = 260, 160
POSES = ('speech_closed', 'speech_open', 'speech_round', 'speech_l', 'tongue_out')
MATERIALS = {
    'upper_lip': 7, 'lower_lip': 8, 'upper_teeth_and_gums': 9,
    'lower_teeth_and_gums': 10, 'tongue': 11, 'mouth_sock': 12,
}


def rasterize(points, triangles, materials, yaw=0):
    """Opaque nearest-triangle IDs with a fixed orthographic mouth crop."""
    radians = np.deg2rad(yaw)
    x, y, z = (points - [0., 1.533, .13]).T
    cosine, sine = np.cos(radians), np.sin(radians)
    projected = np.column_stack((((x*cosine + z*sine)/.09 + .5)*WIDTH,
                                 (.5-y/.055)*HEIGHT, z*cosine-x*sine))
    depth = np.full((HEIGHT, WIDTH), -np.inf)
    ids = np.zeros((HEIGHT, WIDTH), dtype=np.uint8)
    for triangle, material in zip(triangles, materials):
        a, b, c = projected[triangle]
        u, v = b-a, c-a
        area = u[0]*v[1]-u[1]*v[0]
        if abs(area) < 1e-12:
            continue
        low = np.maximum(np.floor(np.minimum.reduce([a, b, c])[:2]).astype(int), 0)
        high = np.minimum(np.ceil(np.maximum.reduce([a, b, c])[:2]).astype(int), [WIDTH-1, HEIGHT-1])
        if np.any(low > high):
            continue
        ys, xs = slice(low[1], high[1]+1), slice(low[0], high[0]+1)
        yy, xx = np.mgrid[ys, xs] + .5
        s = ((xx-a[0])*v[1]-(yy-a[1])*v[0])/area
        t = (u[0]*(yy-a[1])-u[1]*(xx-a[0]))/area
        level = a[2]+s*u[2]+t*v[2]
        hit = (s >= -1e-8) & (t >= -1e-8) & (s+t <= 1+1e-8) & (level > depth[ys, xs])
        depth[ys, xs][hit] = level[hit]
        ids[ys, xs][hit] = material
    return ids


def render(out):
    model = body.load()
    base = model['template_vertex_positions']
    groups = dict(zip(model['vertex_group_names'], model['vertex_groups'] > .5))
    keep = (abs(base[:, 0]) <= .05) & (abs(base[:, 1]-1.533) < .043) & (base[:, 2] > .058)
    triangles = model['triangles']
    triangles = triangles[keep[triangles].all(axis=1)]
    apertures = np.zeros(len(triangles), dtype=np.uint8)
    for group, material in MATERIALS.items():
        membership = groups[group]
        if group.endswith('_teeth_and_gums'):
            membership = membership & groups['teeth']
        apertures[membership[triangles].sum(axis=1) >= 2] = material
    triangles = keep.cumsum()[triangles]-1
    rest = base[keep]
    basis = model['expression_basis'][:, keep]
    poses = dict(zip(controls.PRESETS, controls.targets(), strict=True))
    palette = np.tile([135, 94, 75], (13, 1)).astype(np.uint8)
    palette[7:] = [[147, 76, 78], [151, 83, 79], [224, 215, 200],
                   [211, 197, 179], [156, 64, 85], [47, 20, 29]]
    out.mkdir(parents=True, exist_ok=True)
    report = {}
    for pose in POSES:
        offset = np.einsum('i,ijk->jk', poses[pose], basis)
        for name, yaw in (('front', 0), ('left', -22), ('right', 22)):
            ids = rasterize(rest + offset, triangles, apertures, yaw)
            Image.fromarray(ids).save(out / f'{pose}-{name}-ids.png')
            Image.fromarray(palette[ids]).save(out / f'{pose}-{name}-materials.png')
            if name == 'front':
                roi = ids[45:120, 47:213]
                report[pose] = {group: int((roi == value).sum()) for group, value in MATERIALS.items()}
                report[pose]['mean_displacement_mm'] = {
                    group: float(np.linalg.norm(offset[groups[group][keep]].mean(axis=0)) * 1000)
                    for group in ('upper_teeth_and_gums', 'lower_teeth_and_gums', 'tongue')
                }
                interior = np.isin(roi, [9, 10, 11, 12])
                report[pose]['interior_rows'] = int(interior.any(axis=1).sum())
    (out / 'mouth-template-report.json').write_text(json.dumps(report, indent=2) + '\n')
    closed, opened, rounded, tongue_l, tongue_out = (report[p] for p in POSES)
    checks = (
        (all(closed[name] == 0 for name in
             ('upper_teeth_and_gums', 'lower_teeth_and_gums', 'tongue', 'mouth_sock')),
         'Neutral lips must occlude the oral interior'),
        (opened['lower_teeth_and_gums'] > 50 and opened['tongue'] > 50,
         'Open mouth must reveal lower teeth and tongue'),
        (opened['interior_rows'] > rounded['interior_rows'] > 0,
         'Rounded aperture must be shorter than the open mouth'),
        (opened['mean_displacement_mm']['upper_teeth_and_gums'] < .01,
         'Upper arch must remain head-fixed'),
        (opened['mean_displacement_mm']['lower_teeth_and_gums'] > 3.,
         'Lower arch must move when the jaw opens'),
        (tongue_l['tongue'] > 50 and tongue_out['tongue'] > 50,
         'L and tongue-out must both reveal tongue geometry'),
    )
    for passed, message in checks:
        if not passed:
            raise ValueError(message)
    # Compare L against an equal-jaw control without its independent tongue
    # channels. Tongue motion must not piggyback on lower-dentition motion.
    jaw_only = controls.targets({'jaw_only': dict(jaw_drop=.34, lower_lip_depressor=.12)})[0]
    tongue_delta = np.einsum('i,ijk->jk', poses['speech_l']-jaw_only, basis)
    movement = lambda group: np.linalg.norm(tongue_delta[groups[group][keep]], axis=1).mean()
    if not (movement('tongue') > .001 and movement('tongue') > 5*movement('lower_teeth_and_gums')):
        raise ValueError('Tongue-tip channels must not move the lower arch like the tongue')
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    print(json.dumps(render(args.out), indent=2))

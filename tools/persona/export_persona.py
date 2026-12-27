"""Photo-projected Body v4 bust with a baked identity and the original rig."""
import json
import os
from pathlib import Path
import struct
import numpy as np
from PIL import Image, ImageOps
import appearance
import body
import controls
import mouth


def write_pack(path, model, vertices, joints, triangles, expressions, keep, fade, regions):
    n = len(vertices)
    with path.open('wb') as stream:
        def count(value):
            stream.write(struct.pack('<I', value))

        def array(values, dtype):
            count(len(values))
            stream.write(np.asarray(values, dtype=dtype).tobytes())

        stream.write(b'GNMP')
        count(1)
        array(vertices, '<f4')
        array(regions, 'u1')
        array(fade, '<f4')
        array(triangles, '<u4')
        count(0)
        count(len(expressions))
        for component in expressions:
            delta = component[keep].astype(np.float64)
            step = np.max(np.abs(delta)) / 32767
            if not np.isfinite(step):
                raise ValueError('Invalid expression basis')
            offset = np.rint(delta / step) if step else delta
            active = np.flatnonzero(offset.any(axis=1))
            stream.write(struct.pack('<f', step))
            array(active, '<u2')
            array(offset[active], '<i2')
        names = '\n'.join(model['joint_names']).encode()
        array(list(names), 'u1')
        array(model['joint_parent_indices'].astype('uint32'), '<u4')
        array(joints, '<f4')
        array([], '<f4')
        array(model['bone_aligned_template_joint_orientations'].transpose(0, 2, 1), '<f4')
        prefix = 'deformation_rig/'
        array(model[prefix+'control_joint_indices'], '<u4')
        array(model[prefix+'twist_driver_indices'].astype('uint32'), '<u4')
        array(model[prefix+'twist_fractions'], '<f4')
        weights = model[prefix+'skinning_weights'][:, keep].T
        width = int((weights != 0).sum(axis=1).max())
        indices = np.argsort(-weights, axis=1)[:, :width]
        count(width)
        array(indices.ravel(), 'u1')
        array(np.take_along_axis(weights, indices, axis=1).ravel(), '<f4')


def _surface(vertices, triangles, count=120000, density=None):
    """Stratify by triangle area, then draw uniform barycentrics per sample."""
    a, b, c = vertices[triangles].transpose(1, 0, 2)
    areas = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
    weighted = areas if density is None else areas * density
    total = weighted.sum()
    if not 0 < total < 1:
        raise ValueError('Invalid head surface area')
    rng = np.random.default_rng(0)
    bins = (np.arange(count) + rng.random(count)) * (total / count)
    indices = np.searchsorted(weighted.cumsum(), bins, side='right')
    u, v = rng.random((2, count))
    r = np.sqrt(u)
    local_density = np.ones(count) if density is None else density[indices]
    return (triangles[indices], np.stack([1-r, r*(1-v), r*v], axis=1),
            np.sqrt(total / count / local_density))


def visible(points, pose, photo, spacing, foreground=None):
    h, w = photo.shape[:2]
    xy_float = body.project(points, pose)
    xy = np.rint(xy_float).astype(int)
    x, y = xy.T
    direction = -np.cross(*pose[:, :3])
    norm = np.linalg.norm(direction)
    direction /= norm
    z = points @ direction
    valid = (x >= 0) & (x < w) & (y >= 0) & (y < h)
    cell = max(1, round(1.6 * spacing * np.sqrt(norm)))
    bins = (y[valid] // cell) * ((w+cell-1)//cell) + x[valid] // cell
    depth = np.full(((h+cell-1)//cell)*((w+cell-1)//cell), -np.inf)
    np.maximum.at(depth, bins, z[valid])
    valid[valid] = z[valid] >= depth[bins] - 5 * spacing
    if foreground is not None:
        if foreground.shape != (h, w):
            raise ValueError('Foreground confidence must match photo size')
        valid &= foreground[y.clip(0,h-1), x.clip(0,w-1)] >= .94
    # Sample subpixels instead of copying one photo pixel onto a dense run of splats.
    xf, yf = xy_float.T
    xf, yf = np.clip(xf, 0, w - 1), np.clip(yf, 0, h - 1)
    x0, y0 = xf.astype(int), yf.astype(int)
    x1, y1 = np.minimum(x0 + 1, w - 1), np.minimum(y0 + 1, h - 1)
    dx, dy = (xf - x0)[:, None], (yf - y0)[:, None]
    rgb = ((photo[y0, x0] * (1 - dx) + photo[y0, x1] * dx) * (1 - dy)
           + (photo[y1, x0] * (1 - dx) + photo[y1, x1] * dx) * dy)
    return valid, rgb, direction


def preview(path, points, colors, angle=0, side=640, opacity=None):
    from math import sin, cos, radians
    theta = radians(angle)
    x, y, z = points.T
    px = x*cos(theta) + z*sin(theta)
    depth = z*cos(theta) - x*sin(theta)
    x, y = np.rint((np.stack([px, -y], axis=1) * 2.8 + [0.5,0.48])*side).astype(int).T
    from scipy.ndimage import gaussian_filter, maximum_filter
    z = np.full((side,side), -np.inf)
    inside=(x>=0)&(x<side)&(y>=0)&(y<side)
    np.maximum.at(z,(y[inside],x[inside]),depth[inside])
    z=maximum_filter(z,size=3)
    k=np.flatnonzero(inside)
    k=k[depth[k]>=z[y[k],x[k]]-.004]
    weight=np.zeros_like(z)
    frame=np.zeros((*z.shape,3))
    samples = np.ones(len(k)) if opacity is None else opacity[k]
    np.add.at(weight,(y[k],x[k]),samples)
    np.add.at(frame,(y[k],x[k]),colors[k] * samples[:,None])
    sigma=side/650
    density=gaussian_filter(weight,sigma)
    rgb=gaussian_filter(frame,(sigma,sigma,0))/np.maximum(density[:,:,None],1e-9)
    alpha=np.clip(density[:,:,None]*8,0,1)
    crop=np.minimum((.97-np.arange(side)/side)[:,None],(.443-abs(np.arange(side)/side-.5))[None,:])
    alpha*=np.clip(crop[:,:,None]*7,0,1)
    Image.fromarray((rgb*alpha+[21,24,31]*(1-alpha)).clip(0,255).astype('u1')).save(path)


def register_ears(vertices, center, retention):
    """Scale pinna projection relative to the temple, in the rest pose."""
    if not 0 <= retention <= 1:
        raise ValueError('Expected ear retention in [0,1]')
    x,y,z = ((vertices-center)*1000).T
    fall = np.minimum.reduce([(y+23)/16,(73-y)/20,(z+45)/19,(29-z)/18]).clip(0,1)
    vertices[:,0] -= np.sign(x)*np.maximum(abs(x)-72,0)*.001*(1-retention)*fall


def ear_colors(points, colors, profiles):
    """Independently map full-profile reference images over the temple and pinna."""
    from scipy.ndimage import map_coordinates
    x,y,z = (points*1000).T
    for side, photo, top, bottom, rear, width, slope in profiles:
        if side not in (-1,1) or bottom <= top or width <= 0:
            raise ValueError('Invalid ear calibration')
        h = (54-y)/63
        px = rear-side*((z+27)/41*width + slope*h)
        py = top+h*(bottom-top)
        strength = np.minimum.reduce([(x*side-55)/11,(y+31)/18,(81-y)/19,
                                      (z+58)/21,(37-z)/20]).clip(0,1)
        area = strength>0
        col = np.stack([map_coordinates(c,[py[area],px[area]],order=1,mode='nearest')
                        for c in photo.transpose(2,0,1)],1)
        w = strength[area,None]
        colors[area] = colors[area]*(1-w)+col*w


def build(model, fit, photos, out, poses=None, profiles=(), ear_retention=1., texture_count=3, preview_turns=False):
    v, joints, basis, channels, cameras, errors, _ = fit
    poses = cameras if poses is None else poses
    center = np.array([0,1.55,0.04])
    keep = (v[:,1] > 1.375) & (abs(v[:,0]) < .165)
    groups = dict(zip(model['vertex_group_names'], model['vertex_groups'] > .5))
    region = np.zeros(len(v), dtype='u1')
    region[groups['left_hand']] = 1
    region[groups['right_hand']] = 2
    keep |= region > 0
    tri = model['triangles']
    tri = tri[keep[tri].all(axis=1)]
    tri = (keep.cumsum()-1)[tri]
    vertices = v[keep]
    mouth_groups = {name: groups[name][keep] for name in mouth.GROUPS}
    density = mouth.sampling_density(tri, mouth_groups)
    corners, weights, scales = _surface(vertices, tri, 630000, density)
    spacing = float(scales.max())
    points = np.einsum('ijk,ij->ik',vertices[corners],weights)
    a,b,c = vertices[corners].transpose(1,0,2)
    normals = np.cross(b-a,c-a)
    normals /= np.maximum(np.linalg.norm(normals,axis=1)[:,None],1e-10)
    hand = region[keep][corners[:,0]] > 0
    colors = np.zeros_like(points)
    total = np.zeros(len(points))
    anchor_rgb = anchor_visible = None
    segmenter = os.environ.get("PERSONA_SEGMENTATION_MODEL")
    hair_colors = np.zeros_like(points) if segmenter else None
    hair_total = np.zeros(len(points)) if segmenter else None
    hair_evidence = np.zeros(len(points)) if segmenter else None
    # Match only central exposed facial surfaces, away from side silhouettes and clothing.
    anchor_zone = ((np.abs(points[:,0]) < .047) & (points[:,1] > 1.54)
                   & (points[:,1] < 1.67) & (points[:,2] > .070) & ~hand)
    for i, (pose, photo) in enumerate(zip(poses[:texture_count],photos[:texture_count])):
        expression = channels[i] if i < len(channels) else channels[0]
        posed = vertices + np.einsum('i,ijk->jk',expression,basis[:,keep])
        offset = np.einsum('ijk,ij->ik',posed[corners],weights)
        foreground, hair = appearance.selfie_masks(photo, segmenter) if segmenter else (None, None)
        mask, rgb, direction = visible(offset, pose, photo, spacing, foreground)
        incidence = np.abs(normals @ direction)
        score = (.12 + .88 * incidence**2) * mask
        if i == 0:
            anchor_rgb, anchor_visible = rgb, mask & (incidence > .55)
        else:
            rgb = appearance.match_exposure(anchor_rgb, rgb,
                                            anchor_visible & mask & (incidence > .52) & anchor_zone)
        # Crossfade around the temples. Favour the frontal view in the eye
        # sockets even when eyelashes or eyelids partly obscure the surface.
        xx,yy,zz = points.T
        front = np.clip((zz-.052)/.051,0,1)
        front = np.maximum(front, np.clip((.085-np.abs(xx))/.023,0,1)*np.clip((zz-.052)/.035,0,1))
        front *= np.clip((.082-np.abs(xx))/.020,0,1)
        front = np.maximum(front, np.clip((1.49-yy)/.055,0,1)*np.clip(zz/.040,0,1))
        front *= np.clip((1.701-yy)/.035,0,1)
        profile = abs(direction[0])>.86 or i >= 3
        if i == 0:
            score *= front
            central_face = (zz>.09) & (abs(xx)<.062) & (yy>1.49)
            score[central_face] = np.maximum(score[central_face], mask[central_face] * .85)
        else:
            score *= 1-front
            if profile:
                score *= np.clip((xx*np.sign(direction[0])+.01)/.02,0,1)
        score[hand] = 0
        if hair is not None:
            yx = np.rint(body.project(offset, pose)).astype(int)
            x, y = yx.T
            hair_confidence = hair[y.clip(0,hair.shape[0]-1), x.clip(0,hair.shape[1]-1)]
            hair_weight = score * appearance.smoothstep(.62, .90, hair_confidence)
            hair_colors += rgb * hair_weight[:,None]
            hair_total += hair_weight
            hair_evidence = np.maximum(hair_evidence, np.where(mask, hair_confidence, 0.))
        colors += rgb * score[:,None]
        total += score
    seen = total > .0001
    sampled = seen.copy()
    if seen.mean() < .1:
        raise ValueError('Insufficient visible surface')
    colors[seen] /= total[seen,None]
    if hair_total is not None:
        # Where a calibrated photograph clearly sees hair on the upper head,
        # don't wash it out by blending in a different view's forehead pixels.
        prefer_hair = appearance.smoothstep(.70, .93, hair_evidence)
        prefer_hair *= appearance.smoothstep(1.668, 1.697, points[:,1])
        measured = (hair_total > .0001) & seen
        sharp = hair_colors[measured] / hair_total[measured,None]
        weight = prefer_hair[measured,None] * .88
        colors[measured] = colors[measured] * (1 - weight) + sharp * weight
    from scipy.spatial import cKDTree
    skin = seen & (points[:,1] > 1.62) & (points[:,2] > .095)
    colors[hand] = np.median(colors[skin if skin.any() else seen],axis=0) * (.65+.35*abs(normals[hand,2:3]))
    seen |= hand
    if not seen.all():
        nearest = cKDTree(points[seen]).query(points[~seen])[1]
        colors[~seen] = colors[seen][nearest]
    if profiles:
        ear_colors(points-center, colors, profiles)
        register_ears(vertices, center, ear_retention)
        points = np.einsum('ijk,ij->ik',vertices[corners],weights)
    fade = appearance.bust_fade(vertices, region[keep] > 0)
    colors = appearance.finish_bust(points, colors, hand)
    colors = mouth.shade(colors, normals, mouth.group_weights(corners, weights, mouth_groups),
                         sampled=sampled)
    for i, name in enumerate(['left_eye','right_eye']):
        eye = groups[name][keep][corners[:,0]]
        x,y,_ = (points-joints[i+6]).T
        colors[eye] = [179,164,152]
        colors[eye & (np.hypot(x,y+.0006)<.0064)] = [39,24,21]
        colors[eye & (np.hypot(x,y+.0006)<.0034)] = [12,9,10]
    records = np.empty(len(points), dtype=[
        ('position','<f4',3),('scale','<f4',3),('rgba','u1',4),('wxyz','u1',4)])
    records['position'] = points - center
    records['scale'] = scales[:, None] * .83
    records['rgba'][:,:3] = colors.clip(0,255)
    records['rgba'][:,3] = 245
    records['wxyz'] = [255,128,128,128]
    out.mkdir(parents=True, exist_ok=True)
    write_pack(out/'persona.gnmpack',model,vertices-center,joints-center,tri,basis,keep,fade,region[keep])
    records.tofile(out/'persona.splat')
    sample_opacity = np.einsum('ij,ij->i', fade[corners], weights) * (~hand)
    preview(out/'preview.png',points-center,records['rgba'][:,:3],opacity=sample_opacity)
    if preview_turns:
        for label, angle in [('left', -32), ('right', 32)]:
            preview(out/f'preview-{label}.png', points-center, records['rgba'][:,:3],
                    angle=angle, opacity=sample_opacity)
    (out/'expressions.json').write_text(json.dumps(
        np.vstack((channels[:3], channels[texture_count:], controls.targets())).tolist(), allow_nan=False))
    return records


def read_photo(path):
    with Image.open(path) as image:
        if image.width * image.height > 16000000:
            raise ValueError('Image too large')
        image = ImageOps.exif_transpose(image).convert('RGB')
        image.thumbnail((1600,1600))
        return np.asarray(image)


def export_persona(images: list[Path], out: Path, *, texture_count=3, preview_turns=False):
    if not 3 <= texture_count <= 5 or not texture_count <= len(images) <= texture_count + 4:
        raise ValueError('Expected three neutral views, up to two extra texture views and up to four expressions')
    photos = [read_photo(path) for path in images]
    observations = body.detect(photos)
    model = body.load()
    fit = body.fit(model, observations, neutral_count=texture_count)
    for error, landmarks in zip(fit[5], observations):
        if not np.isfinite(error) or error > np.ptp(landmarks[:,0])*.1:
            raise ValueError('Landmark fit failed quality check')
    return build(model,fit,photos,out,texture_count=texture_count,preview_turns=preview_turns)

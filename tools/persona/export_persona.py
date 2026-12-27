"""Photo-projected Body v4 bust with a baked identity and the original rig."""
import json
from pathlib import Path
import struct
import numpy as np
from PIL import Image, ImageOps
import body
import controls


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


def _surface(vertices, triangles, count=120000):
    """Stratify by triangle area, then draw uniform barycentrics per sample."""
    a, b, c = vertices[triangles].transpose(1, 0, 2)
    areas = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
    total = areas.sum()
    if not 0 < total < 1:
        raise ValueError('Invalid head surface area')
    rng = np.random.default_rng(0)
    bins = (np.arange(count) + rng.random(count)) * (total / count)
    indices = np.searchsorted(areas.cumsum(), bins, side='right')
    u, v = rng.random((2, count))
    r = np.sqrt(u)
    return triangles[indices], np.stack([1-r, r*(1-v), r*v], axis=1), np.sqrt(total / count)


def visible(points, pose, photo, spacing):
    h, w = photo.shape[:2]
    xy = np.rint(body.project(points, pose)).astype(int)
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
    return valid, photo[y.clip(0,h-1), x.clip(0,w-1)], direction


def preview(path, points, colors, angle=0, side=640):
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
    np.add.at(weight,(y[k],x[k]),1.)
    np.add.at(frame,(y[k],x[k]),colors[k])
    sigma=side/650
    density=gaussian_filter(weight,sigma)
    rgb=gaussian_filter(frame,(sigma,sigma,0))/np.maximum(density[:,:,None],1e-9)
    alpha=np.clip(density[:,:,None]*8,0,1)
    crop=np.minimum((.97-np.arange(side)/side)[:,None],(.443-abs(np.arange(side)/side-.5))[None,:])
    alpha*=np.clip((.905-np.arange(side)[:,None,None]/side)*8,0,1)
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


def build(model, fit, photos, out, poses=None, profiles=(), ear_retention=1.):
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
    corners, weights, spacing = _surface(vertices, tri, 630000)
    points = np.einsum('ijk,ij->ik',vertices[corners],weights)
    a,b,c = vertices[corners].transpose(1,0,2)
    normals = np.cross(b-a,c-a)
    normals /= np.maximum(np.linalg.norm(normals,axis=1)[:,None],1e-10)
    hand = region[keep][corners[:,0]] > 0
    colors = np.zeros_like(points)
    total = np.zeros(len(points))
    for i, (pose, photo) in enumerate(zip(poses[:3],photos[:3])):
        expression = channels[i] if i < len(channels) else channels[0]
        posed = vertices + np.einsum('i,ijk->jk',expression,basis[:,keep])
        offset = np.einsum('ijk,ij->ik',posed[corners],weights)
        mask, rgb, direction = visible(offset,pose,photo,spacing)
        score = (.18+.82*np.abs(normals @ direction)) * mask
        # Crossfade around the temples. Favour the frontal view in the eye
        # sockets even when eyelashes or eyelids partly obscure the surface.
        xx,yy,zz = points.T
        front = np.clip((zz-.052)/.051,0,1)
        front = np.maximum(front, np.clip((.085-np.abs(xx))/.023,0,1)*np.clip((zz-.052)/.035,0,1))
        front *= np.clip((.082-np.abs(xx))/.020,0,1)
        front = np.maximum(front, np.clip((1.49-yy)/.055,0,1)*np.clip(zz/.040,0,1))
        front *= np.clip((1.701-yy)/.035,0,1)
        profile = abs(direction[0])>.86
        if i == 0:
            score *= front
            score[(zz>.09)&(abs(xx)<.062)&(yy>1.49)] = 1
        else:
            score *= 1-front
            if profile:
                score *= np.clip((xx*np.sign(direction[0])+.01)/.02,0,1)
        score[hand] = 0
        colors += rgb * score[:,None]
        total += score
    seen = total > .0001
    if seen.mean() < .1:
        raise ValueError('Insufficient visible surface')
    colors[seen] /= total[seen,None]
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
    fade = np.minimum(((vertices[:,1]-1.402)/.046).clip(0,1),
                      ((.145-np.abs(vertices[:,0]))/.035).clip(0,1))
    fade[region[keep] > 0] = 1
    for name, color in [('mouth_sock',[57,22,25]), ('gums',[132,63,63]),
                        ('teeth',[219,207,188]), ('tongue',[186,83,96])]:
        colors[groups[name][keep][corners[:,0]]] = color
    for i, name in enumerate(['left_eye','right_eye']):
        eye = groups[name][keep][corners[:,0]]
        x,y,_ = (points-joints[i+6]).T
        colors[eye] = [179,164,152]
        colors[eye & (np.hypot(x,y+.0006)<.0064)] = [39,24,21]
        colors[eye & (np.hypot(x,y+.0006)<.0034)] = [12,9,10]
    records = np.empty(len(points), dtype=[
        ('position','<f4',3),('scale','<f4',3),('rgba','u1',4),('wxyz','u1',4)])
    records['position'] = points - center
    records['scale'] = spacing * .83
    records['rgba'][:,:3] = colors.clip(0,255)
    records['rgba'][:,3] = 245
    records['wxyz'] = [255,128,128,128]
    out.mkdir(parents=True, exist_ok=True)
    write_pack(out/'persona.gnmpack',model,vertices-center,joints-center,tri,basis,keep,fade,region[keep])
    records.tofile(out/'persona.splat')
    preview(out/'preview.png',points-center,records['rgba'][:,:3])
    (out/'expressions.json').write_text(json.dumps(np.vstack((channels,controls.targets())).tolist(),allow_nan=False))
    return records


def read_photo(path):
    with Image.open(path) as image:
        if image.width * image.height > 16000000:
            raise ValueError('Image too large')
        image = ImageOps.exif_transpose(image).convert('RGB')
        image.thumbnail((1600,1600))
        return np.asarray(image)


def export_persona(images: list[Path], out: Path):
    if not 3 <= len(images) <= 7:
        raise ValueError('Expected three to seven capture images')
    photos = [read_photo(path) for path in images]
    observations = body.detect(photos)
    model = body.load()
    fit = body.fit(model, observations)
    for error, landmarks in zip(fit[5], observations):
        if not np.isfinite(error) or error > np.ptp(landmarks[:,0])*.1:
            raise ValueError('Landmark fit failed quality check')
    return build(model,fit,photos,out)

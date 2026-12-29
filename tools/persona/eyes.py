"""Independent eye surfaces for the private GNM Body v4 exporter."""
import numpy as np
from scipy.spatial.transform import Rotation

EYE_NAMES = ('left_eye', 'right_eye')


def islands(vertices, triangles, groups, joint_names, joints, orientations):
    """Resolve disconnected, rigid eye triangles by semantic name rather than index."""
    names = list(joint_names)
    results = []
    occupied = np.zeros(len(triangles), dtype=bool)
    for name in EYE_NAMES:
        if names.count(name) != 1 or name not in groups:
            raise ValueError(f'Missing unambiguous {name} geometry')
        joint = names.index(name)
        orientation = np.asarray(orientations[joint])
        # This model's eye joints use rig-aligned axes. Don't pass a different
        # model through the gaze writer with an assumed axis convention.
        if not np.allclose(orientation, np.eye(3), atol=1e-5, rtol=0):
            raise ValueError(f'Mismatched {name} orientation')
        mask = np.asarray(groups[name], bool)
        if mask.shape != (len(vertices),):
            raise ValueError(f'Invalid {name} vertex mask')
        membership = mask[triangles]
        eye = membership.all(axis=1)
        if not eye.any() or (membership.any(axis=1) & ~eye).any() or (eye & occupied).any():
            raise ValueError(f'{name} is not an independent triangle island')
        occupied |= eye
        surface = vertices[triangles[eye]]
        center = np.asarray(joints[joint], dtype=float)
        radius = np.median(np.linalg.norm(surface.reshape(-1, 3) - center, axis=1))
        if not np.isfinite(radius) or not .006 < radius < .025:
            raise ValueError(f'Unexpected {name} globe radius')
        results.append((triangles[eye], center, radius))
    return ~occupied, results


def materials(points, center, radius):
    """Shade a geometric iris/pupil on the +Z cap; keep the back of the eye sclera."""
    p = (points - center) / radius
    r = np.linalg.norm(p[:, :2], axis=1)
    front = p[:, 2] > 0
    smooth = lambda t: t.clip(0, 1)**2 * (3 - 2*t.clip(0, 1))
    iris = (1 - smooth((r - .405) / .055)) * front
    pupil = (1 - smooth((r - .19) / .037)) * front
    angle = np.arctan2(p[:, 1], p[:, 0])
    fibers = (np.sin(29*angle + 11*r) + np.sin(61*angle - 7*r)) * 2.0
    edge = 1 - .40*smooth((r - .32) / .13)
    iris_rgb = (np.array([69, 46, 34]) + fibers[:, None]) * edge[:, None]
    sclera = np.array([204, 192, 187]) * (.89 + .11*p[:, 2:3].clip(0, 1))
    colors = sclera*(1-iris[:, None]) + iris_rgb*iris[:, None]
    colors = colors*(1-pupil[:, None]) + np.array([13, 11, 10])*pupil[:, None]
    return colors


def frames(vertices, corners, center):
    """Encoded tangent-aligned wxyz quaternions for thin surface splats."""
    a, b, c = vertices[corners].transpose(1, 0, 2)
    tangent = b - a
    tangent /= np.linalg.norm(tangent, axis=1)[:, None]
    normal = np.cross(tangent, c - a)
    normal /= np.linalg.norm(normal, axis=1)[:, None]
    normal *= np.where(np.sum(normal * (a-center), axis=1) < 0, -1, 1)[:, None]
    basis = np.stack([tangent, np.cross(normal, tangent), normal], axis=-1)
    xyzw = Rotation.from_matrix(basis).as_quat()
    wxyz = xyzw[:, [3, 0, 1, 2]]
    return np.rint(wxyz*128 + 128).clip(0, 255).astype(np.uint8)

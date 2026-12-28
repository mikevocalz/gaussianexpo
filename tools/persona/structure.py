"""Regularized neutral corrections and optional external beard envelope in metres."""
import numpy as np
import body
from appearance import smoothstep


def refine(fit, observations, beard_depth=0.):
    """Triangulate repeated residuals from neutral views before fitting facial hair.

    Use only the first three neutral views. Keep a conservative prior on poorly
    observed depth and transfer the correction to the eye pivots as well.
    """
    if not 0 <= beard_depth <= .045:
        raise ValueError('Expected beard extension between 0 and 45 mm')
    v, joints, basis, channels, poses, errors, rest = fit
    if min(len(observations), len(poses)) < 3:
        raise ValueError('Three views required')
    a = np.vstack([p[:,:3] for p in poses[:3]])
    if np.linalg.cond(a) > 6:
        raise ValueError('Opposing turns required to constrain depth')
    local = np.einsum('knji,nj->kni', basis[:,body.MAP['vertices'],:], body.MAP['weights'])
    offsets = np.einsum('fk,kni->fni', channels[:3], local)
    residual = np.hstack([o-body.project(rest+d,p)
                          for o,p,d in zip(observations[:3],poses[:3],offsets)])
    weight = np.linalg.norm(a, axis=1).mean()
    step = np.linalg.solve(a.T@a + np.eye(3)*(.52*weight)**2, a.T@residual.T).T
    step *= np.minimum(1., .009/np.maximum(np.linalg.norm(step,axis=1,keepdims=True),1e-9))
    # Silhouette landmarks slide on turns. Downweight the temple and preserve jaw depth.
    step[:17,2] *= .35
    step[[0,1,15,16]] *= .22
    radius = .017
    def kernel(q):
        return np.exp(-np.sum((q[:,None]-rest[None])**2,axis=2)/(2*radius**2))
    coefficients = np.linalg.solve(kernel(rest)+.38*np.eye(len(rest)),step)
    def adjust(q):
        return q + kernel(q)@coefficients
    fitted = adjust(v)
    shape = adjust(rest)
    measured = [float(np.sqrt(np.mean(np.sum((body.project(shape+d,p)-o)**2,axis=1))))
                for o,p,d in zip(observations[:3],poses[:3],offsets)]
    if beard_depth:
        fitted = beard_envelope(fitted, shape, beard_depth)
    return fitted, adjust(joints), basis, channels, poses, measured+list(errors[3:]), shape


def beard_envelope(vertices, landmarks, depth):
    """Extend the visible beard below the lip, keeping the neck and mouth fixed."""
    v = vertices.copy()
    x,y,z = (v-landmarks[8]).T
    gap = landmarks[57,1]-landmarks[8,1]
    front = smoothstep(-.099,-.048,z)
    below = 1-smoothstep(.002, max(.008,gap-.004),y)
    neck = smoothstep(-.052,-.009,y)
    side = smoothstep(.018,.048,np.abs(x))
    extent = front*below*neck*(1-.34*side)
    v[:,1] -= depth*extent
    v[:,0] += np.sign(x)*depth*.26*side*extent
    v[:,2] += depth*.46*extent
    return v

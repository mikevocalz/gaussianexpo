"""Replay a local bound GNMP v1 splat bundle with NumPy and a local compositor."""
import argparse
import ctypes as ct
import json
from pathlib import Path
import numpy as np


def read_basis(path, controls):
    with path.open('rb') as f:
        def read(dtype, count):
            a = np.fromfile(f, dtype, count)
            if len(a) != count:
                raise ValueError('Truncated GNMP')
            return a

        def size(limit):
            n = int(read('<u4', 1)[0])
            if n > limit:
                raise ValueError('Invalid GNMP count')
            return n

        if f.read(8) != b'GNMP\x01\x00\x00\x00':
            raise ValueError('Expected GNMP v1')
        n = size(65535)
        read('<f4', 3*n)
        for dtype in ('u1','<f4'):
            if size(n) != n:
                raise ValueError('Invalid surface attributes')
            read(dtype,n)
        read('<u4', size(n*4)*3)
        if size(0) or size(383) != 383 or controls.shape != (8,383):
            raise ValueError('Expected eight v4 targets and a bare mesh')
        result = np.zeros((8,n,3),'f4')
        for i in range(383):
            step = read('<f4',1)[0]
            ix = read('<u2',size(n))
            if size(n) != len(ix) or np.any(ix>=n):
                raise ValueError('Invalid basis indices')
            delta = read('<i2',3*len(ix)).reshape(-1,3)*step
            result[:,ix] += controls[:,i,None,None]*delta
        if not np.isfinite(result).all():
            raise ValueError('Invalid displacements')
        return result


def load(folder):
    r = np.fromfile(folder/'persona.splat','u1').reshape(-1,32)
    p = r[:,:12].copy().view('<f4')*1000
    colors = np.column_stack((r[:,24:27],np.ones(len(r)))).astype('f4')
    targets = json.loads((folder/'expressions.json').read_text())
    order = ['smile','blink','raised_brows','speech_open','speech_round','tongue_out','speech_closed','speech_l']
    # Exported lists append the eight controls after capture coefficients.
    rows = targets[-len(order):] if isinstance(targets,list) else [targets[k] for k in order]
    basis = read_basis(folder/'persona.gnmpack',np.array(rows,'f4'))
    with np.load(folder/'binding.npz',allow_pickle=False) as data:
        tri, weights, eyes = (data[k] for k in ('corners','weights','eye'))
    if (tri.shape != p.shape or weights.shape != p.shape or eyes.shape != (len(p),)
            or eyes.dtype != bool or tri.dtype.kind != 'u' or tri.max() >= basis.shape[1]
            or not np.allclose(weights.sum(1),1) or np.any(weights<0)):
        raise ValueError('Invalid binding')
    return p,colors,basis,tri,weights,eyes


def pose(asset, coefficients, gaze):
    rest,colors,basis,tri,weights,eyes = asset
    p = rest.copy()
    delta = np.einsum('i,ijk->jk',np.asarray(coefficients,'f4'),basis)
    p += 1000*np.einsum('ijk,ij->ik',delta[tri],weights)
    for mask in (eyes & (rest[:,0]>0), eyes & (rest[:,0]<0)):
        if not mask.any():
            continue
        pivot = np.median(rest[mask],axis=0)
        x,_,z = (p[mask]-pivot).T
        p[mask,0] += x*(np.cos(gaze)-1)+z*np.sin(gaze)
        p[mask,2] += z*(np.cos(gaze)-1)-x*np.sin(gaze)
    p[:,1] *= -1
    p[:,1],p[:,2] = .998*p[:,1]-.055*(p[:,2]-54),.998*p[:,2]+.055*p[:,1]
    return p*1.55


def smoothstep(low,high,values):
    x = np.clip((values-low)/(high-low),0,1)
    return x*x*(3-2*x)


def pointer(array):
    if not array.flags.c_contiguous or array.dtype != np.float32:
        raise ValueError('Invalid buffer')
    return ct.c_void_p(array.ctypes.data)


def render(lib, points, colors, center, yaw, side=720):
    if points.shape!=(len(colors),3) or colors.shape!=(len(points),4) or not np.isfinite(points).all():
        raise ValueError('Invalid cloud')
    c,s=np.cos(yaw),np.sin(yaw)
    coords=(points-center)@np.array([[c,0,-s],[0,1,0],[s,0,c]])
    coords=coords*side/610+[side*.5,side*.45,0]
    coords=np.ascontiguousarray(coords,dtype='f4')
    rgba=np.ascontiguousarray(colors,dtype='f4').copy()
    rgba[:,:3]*=rgba[:,3:4]
    image=np.zeros((side,side,4),'f4')
    lib.draw(side,side,len(coords),pointer(coords),pointer(rgba),pointer(image),ct.c_float(.81*side/720))
    pixels=image[:,:,:3]/np.maximum(image[:,:,3:],1e-6)
    alpha=np.clip(image[:,:,3:]/.12,0,1)
    y,x=np.mgrid[:side,:side].astype('f4')/side
    r=((x-.5)/.46)**2+((y-.46)/.52)**2
    fade=1-smoothstep(.50,1.02,r)
    fade=np.maximum(fade,1-smoothstep(.54,.82,y))
    fade*=1-smoothstep(.72,.849,y)
    alpha*=fade[:,:,None]
    back=np.array([14,19,29],'f4')+np.exp(-r*1.35)[:,:,None]*np.array([21,30,42],'f4')
    halo=np.exp(-(((x-.5)/.12)**2+((y-.839)/.085)**2))
    back+=halo[:,:,None]*np.array([39,55,76],'f4')
    return np.clip(pixels*alpha+back*(1-alpha),0,255).astype('u1')


if __name__ == '__main__':
    from PIL import Image
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    cli.add_argument('output',type=Path)
    cli.add_argument('--library',required=True,type=Path)
    cli.add_argument('--frame',type=int,default=0)
    cli.add_argument('--yaw',type=float,help='override yaw in degrees')
    args = cli.parse_args()
    lib = ct.CDLL(str(args.library.resolve(strict=True)))
    lib.draw.restype = None
    asset = load(args.folder)
    yaw,coefficients,gaze = json.loads((args.folder/'timeline.json').read_text())[args.frame]
    if args.yaw is not None:
        yaw = np.radians(args.yaw)
    if not np.isfinite([yaw,gaze,*coefficients]).all() or len(coefficients)!=8:
        raise ValueError('Invalid frame')
    image = render(lib,pose(asset,coefficients,gaze),asset[1],[0,-5,50],yaw)
    Image.fromarray(image).save(args.output)

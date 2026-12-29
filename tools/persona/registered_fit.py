"""Combine tracked neutral landmarks with separately registered material observations."""
import numpy as np
import body
import multiview
from material_evidence import fuse_material_evidence, Material


def track_geometry(rest, fit_views, held_out, threshold=3.):
    views, tracks = {}, {}
    for role, observations in [('fit',fit_views), ('holdout',held_out)]:
        for index, points in enumerate(observations):
            name = f'{role}{index}'
            projection = np.vstack((body.camera(rest,points),[0,0,0,1]))
            views[name] = dict(projection=projection,role=role)
            for i,xy in enumerate(points):
                track=tracks.setdefault(str(i),dict(region='jaw' if i<17 else 'skin', observations={}))
                track['observations'][name] = dict(xy=xy)
    return multiview.reconstruct(dict(views=views,tracks=tracks,threshold_px=threshold,
                                       required_regions=['jaw','skin']))


def adjust_geometry(vertices,joints,rest,report):
    # Blend well-supported triangulation corrections into the prior. Contour
    # landmarks slide across the cheek, so cap their displacement separately.
    ids=np.array([int(k) for k,v in report['points'].items() if v['fit_inliers']>=4],int)
    if len(ids)<8:
        raise ValueError('Too few supported multi-view landmarks')
    offsets=np.array([report['points'][str(k)]['xyz'] for k in ids])-rest[ids]
    offsets*=np.minimum(1.,np.where(ids<17,.002,.004)/np.maximum(1e-9,np.linalg.norm(offsets,axis=1)))[:,None]
    def kernel(q):
        return np.exp(-np.sum(((q[:,None]-rest[ids])/.016)**2,axis=2)/2)
    weights=np.linalg.solve(kernel(rest[ids])+.6*np.eye(len(ids)),offsets)
    return tuple(q+kernel(q)@weights for q in (vertices,joints,rest))


def calibrate(rgb, labels, confidence):
    """Solve per-view gains on a spatially distributed sample before feathering."""
    if len(rgb.shape)!=3 or rgb.shape[1]<32:
        raise ValueError('Require registered view samples')
    sample = np.linspace(0,rgb.shape[1]-1,min(rgb.shape[1],10000),dtype=int)
    evidence=fuse_material_evidence(rgb[:,sample]/255.,labels[:,sample],confidence[:,sample])
    if not evidence.calibrated.all():
        raise ValueError('Insufficient common skin for calibration')
    return np.clip(np.exp(evidence.log_gain/2.2),.72,1.28)


def fuse(rgb, labels, confidence, gains):
    """Preserve a single material per point. Eyes and oral interiors are separate."""
    mass=np.stack([(confidence*(labels==m)).sum(axis=0) for m in (Material.SKIN,Material.BEARD,Material.BRAIDS)])
    winner=np.argmax(mass,axis=0)+1
    weight=np.where(labels==winner,confidence,0)
    valid=weight.sum(axis=0)>1e-6
    weight=weight/np.maximum(1e-6,weight.sum(axis=0))
    result=np.einsum('vnc,vc,vn->nc',rgb,gains,weight)
    result[~valid]=np.nan
    return result,valid


def skin_patch_gains(rgb,labels,confidence,points):
    """Calibrate on common diffuse cheek patches, excluding highlights and shadows."""
    views=len(rgb)
    patches=[]
    for i in range(1,views):
        ok=np.all((confidence[[0,i]]>.4)&(labels[[0,i]]==Material.SKIN),axis=0)
        ok &= (points[:,1]>-.005)&(points[:,1]<.105)&(np.abs(points[:,0])>.035)
        ok &= np.all((rgb[[0,i],:,0]>112)&(rgb[[0,i],:,0]<234)&(rgb[[0,i],:,2]>50),axis=0)
        if ok.sum()<160:
            raise ValueError('Insufficient diffuse skin overlap')
        # Disjoint 5 mm patches rather than high frequency differences at single texels.
        grid=np.floor(points[ok,:2]/.005).astype(int)
        _,idx=np.unique(grid,axis=0,return_inverse=True)
        pairs=rgb[[0,i]][:,ok]
        for k,count in enumerate(np.bincount(idx)):
            if count<10:continue
            patch=np.zeros((views,3))
            patch[[0,i]]=np.median(pairs[:,idx==k],axis=1)
            patches.append(patch)
    if len(patches)<32:
        raise ValueError('Not enough spatial support')
    samples=np.stack(patches,axis=1)
    visible=(samples[:,:,0]>0).astype(int)
    return calibrate(samples,visible,visible.astype(float))

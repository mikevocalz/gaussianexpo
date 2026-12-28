"""Removable 3D frame sample. Generate in GNM head coordinates before posing."""
import numpy as np


def frame_points(joints, landmarks, color=(44,34,29)):
    pivots = np.asarray(joints[6:8])
    distance = abs(pivots[0,0]-pivots[1,0])
    if not .04 < distance < .09:
        raise ValueError('Expected v4 eye pivots in metres')
    center = pivots.mean(0)
    bridge = landmarks[28]
    front = max(bridge[2]+.007,center[2]+.025)
    paths = []
    t = np.linspace(0,2*np.pi,720)
    def curve(x):
        return np.sign(x)*np.abs(x)**.64
    for sign in (-1,1):
        x = center[0]+distance*sign*(.53+.435*curve(np.cos(t)))
        y = center[1]+distance*(.296*curve(np.sin(t))-.028)
        z = front-.006*((x-center[0])/distance)**2
        paths.append(np.column_stack((x,y,z)))
        temple = np.array([center[0]+sign*distance*.956,center[1]+.005,front-.0055])
        hinge = np.array([center[0]+sign*.071,center[1]+.003,center[2]-.031])
        ear = np.array([center[0]+sign*.068,center[1]+.001,center[2]-.091])
        paths.extend([np.linspace(temple,hinge,230),np.linspace(hinge,ear,240)])
    t = np.linspace(-1,1,100)
    paths.append(np.stack((center[0]+.112*distance*t, center[1]+.005-.002*t**2,front+.002*(1-t*t)),1))
    ring = np.linspace(0,2*np.pi,16,endpoint=False)
    points,colors=[],[]
    for path in paths:
        tangent=np.gradient(path,axis=0)
        tangent/=np.linalg.norm(tangent,axis=1,keepdims=True)
        normal=np.cross(tangent,[0,0,1] if len(path) in (720,100) else [0,1,0])
        normal/=np.linalg.norm(normal,axis=1,keepdims=True)
        radial=normal[:,None]*np.cos(ring)[None,:,None]+np.cross(tangent,normal)[:,None]*np.sin(ring)[None,:,None]
        points.append((path[:,None]+radial*.00125).reshape(-1,3))
        light=np.maximum(0,radial.reshape(-1,3)@[-.25,.72,.64])[:,None]
        colors.append(np.array(color)[None]*(.68+.52*light)+90*light**12)
    return np.vstack(points),np.clip(np.vstack(colors),0,255)

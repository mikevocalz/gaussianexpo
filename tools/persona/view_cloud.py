"""Capture-conditioned point clouds. Each frame uses observed foreground and
GNM depth. This is an offline nearby-view diagnostic, not a free-view avatar."""
import ctypes as ct
from pathlib import Path
import numpy as np
import cv2
import body
from appearance import smoothstep


def pointer(array):
    if not array.flags.c_contiguous or array.dtype not in (np.int32,np.float32):
        raise ValueError('Expected contiguous 32-bit buffers')
    return ct.c_void_p(array.ctypes.data)


class ViewCloud:
    def __init__(self, library, model, fit, segmenter):
        self.lib = ct.CDLL(str(Path(library).resolve()))
        self.lib.depth.restype = self.lib.draw.restype = None
        self.segmenter = segmenter
        self.vertices, _, basis, _, _, _, self.rest = fit
        self.faces = np.ascontiguousarray(model['triangles'], dtype=np.int32)
        if self.faces.ndim!=2 or self.faces.shape[1]!=3 or self.faces.min()<0 or self.faces.max()>=len(self.vertices):
            raise ValueError('Invalid surface')
        self.expression = np.einsum('knji,nj->kni', basis[:,body.MAP['vertices'],:], body.MAP['weights'])
        self.active = np.flatnonzero(np.any(basis,axis=(0,2)))
        self.delta = np.ascontiguousarray(basis[:,self.active].reshape(len(basis),-1),dtype='f4')

    def pose(self, landmarks):
        o = landmarks[body.MAP['mediapipe']]
        pose = body.camera(self.rest,o)
        for _ in range(2):
            matrix = np.einsum('knc,pc->npk',self.expression,pose[:,:3]).reshape(-1,len(self.expression))
            residual = (o-body.project(self.rest,pose)).ravel()
            coeff = matrix.T@np.linalg.solve(matrix@matrix.T+np.eye(len(residual))*110,residual)
            pose = body.camera(self.rest+np.einsum('k,knc->nc',coeff,self.expression),o)
        return pose,coeff

    def surface(self, rgb, landmarks):
        import mediapipe as mp
        h,w=rgb.shape[:2]
        pose,coeff=self.pose(landmarks)
        vertices=self.vertices.copy()
        vertices[self.active]+=(coeff.astype('f4')@self.delta).reshape(-1,3)
        direction=-np.cross(*pose[:,:3])
        scale=np.sqrt(np.linalg.norm(direction))
        direction/=scale**2
        xyz=np.ascontiguousarray(np.column_stack((body.project(vertices,pose),
                                  (vertices-[0,1.55,.04])@direction*scale)),dtype='f4')
        depth=np.full((h,w),-10000,dtype='f4')
        self.lib.depth(w,h,pointer(xyz),len(self.faces),pointer(self.faces),pointer(depth))
        result=self.segmenter.segment(mp.Image(image_format=mp.ImageFormat.SRGB,data=rgb))
        fg=1-result.confidence_masks[0].numpy_view().reshape(h,w)
        alpha=smoothstep(.35,.88,fg)
        alpha=cv2.GaussianBlur(alpha,(5,5),.85)
        # Propagate boundary depth to measured hair, clothing and beard silhouettes.
        missing=(depth<-9000).astype('u1')
        _,labels=cv2.distanceTransformWithLabels(missing,cv2.DIST_L2,5,labelType=cv2.DIST_LABEL_PIXEL)
        known=missing==0
        if not known.any(): raise ValueError('No projected face')
        zmap=np.zeros(labels.max()+1,'f4')
        zmap[labels[known]]=depth[known]
        filled=zmap[labels]
        filled=cv2.GaussianBlur(filled,(0,0),6.5)
        y,x=np.where(alpha>.008)
        cloud=np.column_stack((x,y,filled[y,x])).astype('f4')
        colors=rgb[y,x].astype('f4')
        # Compress hard side lighting with a restrained luminance-only correction.
        light=cv2.GaussianBlur(cv2.cvtColor(rgb,cv2.COLOR_RGB2GRAY),(0,0),12)[y,x].astype('f4')
        gain=np.clip((124/(light+12))**.31,.85,1.32)
        colors=np.clip(colors*gain[:,None],0,255)
        return cloud,np.column_stack((colors,alpha[y,x])),coeff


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
    lib.draw(side,side,len(coords),pointer(coords),pointer(rgba),pointer(image),ct.c_float(.72*side/720))
    pixels=image[:,:,:3]/np.maximum(image[:,:,3:],1e-6)
    alpha=np.clip(image[:,:,3:]/1.45,0,1)
    y,x=np.mgrid[:side,:side].astype('f4')/side
    r=((x-.5)/.46)**2+((y-.46)/.52)**2
    fade=1-smoothstep(.50,1.02,r)
    fade=np.maximum(fade,1-smoothstep(.58,.86,y))
    alpha*=fade[:,:,None]
    back=np.array([14,19,29],'f4')+np.exp(-r*1.35)[:,:,None]*np.array([21,30,42],'f4')
    halo=np.exp(-(((x-.5)/.29)**2+((y-.839)/.085)**2))
    back+=halo[:,:,None]*np.array([39,55,76],'f4')
    return np.clip(pixels*alpha+back*(1-alpha),0,255).astype('u1')


def capture_review(video, output, library, times, beard_mm=0., glasses=False):
    """Render a local silent near-view preview. Never persist input video frames."""
    import os
    import mediapipe as mp
    from mediapipe.tasks.python import vision, BaseOptions
    from structure import refine
    from eyewear import frame_points
    if len(times)!=3 or not np.isfinite(times).all() or min(times)<0 or len(set(times))!=3:
        raise ValueError('Expected three distinct neutral timestamps')
    if Path(output).exists():
        raise FileExistsError(output)
    stream=cv2.VideoCapture(str(video))
    writer=None
    try:
        fps=stream.get(cv2.CAP_PROP_FPS)
        if not stream.isOpened() or not 0<fps<1000:
            raise ValueError('Unreadable input')
        anchors=[]
        for t in times:
            stream.set(cv2.CAP_PROP_POS_FRAMES,round(t*fps))
            ok,bgr=stream.read()
            if not ok:
                raise ValueError('Missing neutral frame')
            anchors.append(cv2.cvtColor(bgr,cv2.COLOR_BGR2RGB))
        obs=body.detect(anchors)
        model=body.load()
        fit=refine(body.fit(model,obs),obs,beard_mm/1000)
        segment=vision.ImageSegmenterOptions(base_options=BaseOptions(
            model_asset_path=os.environ['PERSONA_SEGMENTATION_MODEL']),output_confidence_masks=True)
        detect=vision.FaceLandmarkerOptions(base_options=BaseOptions(
            model_asset_path=os.environ['PERSONA_FACE_MODEL']),num_faces=2)
        stream.set(cv2.CAP_PROP_POS_FRAMES,0)
        step=max(1,round(fps/15))
        h,w=anchors[0].shape[:2]
        origin=np.r_[body.project(np.array([[0.,1.57,.04]]),fit[4][0])[0],.07*np.linalg.norm(fit[4][0][0,:3])]
        zoom=1790/np.linalg.norm(fit[4][0][0,:3])
        if glasses:
            frame,paint=frame_points(fit[1],fit[-1])
        with vision.ImageSegmenter.create_from_options(segment) as seg, vision.FaceLandmarker.create_from_options(detect) as det:
            if not seg.labels or seg.labels[0].lower()!='background':
                raise ValueError('Expected multiclass selfie segmenter')
            engine=ViewCloud(library,model,fit,seg)
            i=0
            while True:
                ok,bgr=stream.read()
                if not ok:
                    break
                i+=1
                if (i-1)%step:
                    continue
                rgb=cv2.cvtColor(bgr,cv2.COLOR_BGR2RGB)
                found=det.detect(mp.Image(image_format=mp.ImageFormat.SRGB,data=rgb)).face_landmarks
                if len(found)>1:
                    raise ValueError('Multiple subjects in frame')
                if not found:
                    if writer is not None:
                        writer.write(last)
                    continue
                loc=np.array([[p.x*w,p.y*h] for p in found[0]])
                p,c,_=engine.surface(rgb,loc)
                if glasses:
                    pose,_=engine.pose(loc)
                    direction=-np.cross(*pose[:,:3])
                    direction/=np.sqrt(np.linalg.norm(direction))
                    rims=np.column_stack((body.project(frame,pose),(frame-[0,1.55,.04])@direction))
                    p=np.vstack((p,rims))
                    c=np.vstack((c,np.column_stack((paint,np.ones(len(paint))))))
                view=render(engine.lib,(p-origin)*zoom,c,[0,0,0],.07*np.sin(i/fps*.55))
                last=cv2.cvtColor(view,cv2.COLOR_RGB2BGR)
                if writer is None:
                    writer=cv2.VideoWriter(str(output),cv2.VideoWriter_fourcc(*'mp4v'),fps/step,(720,720))
                    if not writer.isOpened():
                        raise OSError('Cannot open MP4 writer')
                writer.write(last)
        if writer is None:
            raise ValueError('No face detected')
    finally:
        stream.release()
        if writer is not None:
            writer.release()


if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('video',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('--seconds',type=float,nargs=3,required=True)
    parser.add_argument('--library',type=Path,required=True)
    parser.add_argument('--beard-mm',type=float,default=0.)
    parser.add_argument('--glasses',action='store_true')
    args=parser.parse_args()
    capture_review(args.video,args.output,args.library,args.seconds,args.beard_mm,args.glasses)

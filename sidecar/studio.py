"""Compile a local head_glb export into Avatar Bundle v1. All dimensions in metres."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import struct
from tempfile import TemporaryDirectory

import numpy as np
from PIL import Image
from scipy.spatial.transform import Rotation
from scipy.spatial import cKDTree

if __package__:
    from . import skin_refinement
else:
    import skin_refinement


OPENXR = """
brow_lowerer_l brow_lowerer_r cheek_puff_l cheek_puff_r cheek_raiser_l cheek_raiser_r
cheek_suck_l cheek_suck_r chin_raiser_b chin_raiser_t dimpler_l dimpler_r
eyes_closed_l eyes_closed_r eyes_look_down_l eyes_look_down_r eyes_look_left_l
eyes_look_left_r eyes_look_right_l eyes_look_right_r eyes_look_up_l eyes_look_up_r
inner_brow_raiser_l inner_brow_raiser_r jaw_drop jaw_sideways_left jaw_sideways_right
jaw_thrust lid_tightener_l lid_tightener_r lip_corner_depressor_l
lip_corner_depressor_r lip_corner_puller_l lip_corner_puller_r lip_funneler_lb
lip_funneler_lt lip_funneler_rb lip_funneler_rt lip_pressor_l lip_pressor_r
lip_pucker_l lip_pucker_r lip_stretcher_l lip_stretcher_r lip_suck_lb lip_suck_lt
lip_suck_rb lip_suck_rt lip_tightener_l lip_tightener_r lips_toward
lower_lip_depressor_l lower_lip_depressor_r mouth_left mouth_right nose_wrinkler_l
nose_wrinkler_r outer_brow_raiser_l outer_brow_raiser_r upper_lid_raiser_l
upper_lid_raiser_r upper_lip_raiser_l upper_lip_raiser_r tongue_out tongue_left
tongue_right tongue_up tongue_down
""".split()


def require(value, message):
    if not value:
        raise ValueError(message)


def u(n):
    return struct.pack("<I", n)


def array(a, dtype):
    return u(len(a)) + np.asarray(a, dtype=dtype).tobytes()


def rig(v, tri, joints, indices, weights, basis):
    """GNMP v1 baked identity, sparse int16 offsets and four joint controls."""
    n = len(v)
    require(0 < n <= 65536 and basis.shape == (68, n, 3), "Head shape")
    require(joints.shape == (4, 3) and weights.shape == indices.shape == (n, 4), "skin shape")
    require(tri.ndim == 2 and tri.shape[1] == 3 and 0 <= tri.min() and tri.max() < n, "triangle")
    require(indices.min() >= 0 and indices.max() < 4 and weights.min() >= 0
            and np.allclose(weights.sum(1), 1, atol=1e-5), "skin weights")
    require(all(np.isfinite(x).all() for x in (v, joints, basis, weights)), "nonfinite")
    data = bytearray(b"GNMP"+u(1)+array(v,"<f4")+array(np.zeros(n),"u1")
                     +array(np.ones(n),"<f4")+array(tri,"<u4")+u(0)+u(68))
    for delta in basis:
        step = max(float(np.abs(delta).max()) / 32767, 1e-12)
        offsets = np.rint(delta / step).clip(-32767,32767).astype("<i2")
        ids = np.flatnonzero(offsets.any(1))
        data += struct.pack("<f",step)+array(ids,"<u2")+array(offsets[ids],"<i2")
    names = b"neck\nhead\nleft_eye\nright_eye"
    data += u(len(names))+names+array([0,0,1,1],"<u4")+array(joints,"<f4")+u(0)
    data += array(np.tile(np.eye(3),(4,1,1)),"<f4")+array(range(4),"<u4")
    data += array([0xffffffff]*4,"<u4")+array([0]*4,"<f4")+u(4)
    return data+array(indices.ravel(),"u1")+array(weights.ravel(),"<f4")


class Head:
    """Reader restricted to the contiguous, embedded layout of head_glb.export."""
    def __init__(self, path):
        b = Path(path).read_bytes()
        magic, ver, total, size, tag = struct.unpack_from("<4sIII4s",b)
        require((magic,ver,total,tag)==(b"glTF",2,len(b),b"JSON"),"GLB header")
        d = self.doc = json.loads(b[20:20+size])
        require(struct.unpack_from("<I4s",b,20+size)==(len(b)-28-size,b"BIN\0"),"BIN")
        self.data = memoryview(b)[28+size:]
        head = d["meshes"][0]
        require(head["name"]=="GNM Head v4" and len(head["primitives"])==2, "Head v4 only")
        names = head["extras"]["targetNames"]
        require(names == OPENXR, "OpenXR order mismatch")
        nodes = d["nodes"]
        require([a["name"] for a in nodes[:4]]==["neck","head","left_eye","right_eye"]
                and d["skins"][0]["joints"]==[0,1,2,3],"joint order")
        self.joints = np.array([a["translation"] for a in nodes[:4]])
        self.joints[1] += self.joints[0]
        self.joints[2:] += self.joints[1]
        self.parts = []
        for mesh in d["meshes"]:
            for p in mesh["primitives"]:
                a = {k:self.read(i) for k,i in p["attributes"].items()}
                t = self.read(p["indices"]).reshape(-1,3)
                require(t.max()<len(a["POSITION"]) and t.dtype.kind=="u","bad triangle")
                self.parts.append((a,t))
        self.basis = np.stack([np.concatenate([self.read(p["targets"][i]["POSITION"])
                               for p in head["primitives"]]) for i in range(68)])
        self.v, self.ids, self.weights = (np.concatenate([a[key] for a,t in self.parts[:2]])
                                           for key in ("POSITION","JOINTS_0","WEIGHTS_0"))
        self.tri = np.vstack((self.parts[0][1],self.parts[1][1].astype("u4")+len(self.parts[0][0]["POSITION"])))
        self.texture = np.asarray(Image.open(io.BytesIO(self.view(d["images"][0]["bufferView"]))).convert("RGB"))

    def view(self, i):
        e = self.doc["bufferViews"][i]
        start, n = e.get("byteOffset",0), e["byteLength"]
        require(start>=0 and n>0 and start+n<=len(self.data) and "byteStride" not in e,"view")
        return self.data[start:start+n]

    def read(self,i):
        e = self.doc["accessors"][i]
        require(not e.get("byteOffset") and "sparse" not in e,"layout")
        a = np.frombuffer(self.view(e["bufferView"]),{5126:"<f4",5123:"<u2",5121:"u1"}[e["componentType"]])
        require(np.isfinite(a).all(),"invalid attribute")
        return a.reshape(e["count"],{"VEC3":3,"VEC4":4,"VEC2":2,"SCALAR":1}[e["type"]])

    def pack(self):
        return rig(self.v,self.tri,self.joints,self.ids,self.weights,self.basis)


def unit(a):
    return a / np.maximum(1e-12,np.linalg.norm(a,axis=-1,keepdims=True))


def sample(part,count,rng,texture):
    attr,t = part
    xyz = attr["POSITION"][t]
    area = np.linalg.norm(np.cross(xyz[:,1]-xyz[:,0],xyz[:,2]-xyz[:,0]),axis=1)/2
    # Stratification preserves small features without resampling identical points.
    cdf = np.cumsum(area,dtype=float)
    require(cdf[-1]>0,"empty surface")
    faces = np.searchsorted(cdf,(np.arange(count)+rng.random(count))*cdf[-1]/count,side="right")
    ids = t[faces]
    s = np.arange(count)[:,None]
    uv = (s * [0.75487766624669,0.56984029099805]+rng.random(2))%1
    uv[uv.sum(1)>1] = 1-uv[uv.sum(1)>1]
    b = np.column_stack([uv,1-uv.sum(1)])
    def interp(key):
        return np.einsum("ij,ijk->ik",b,attr[key][ids])
    p = interp("POSITION")
    n = unit(interp("NORMAL"))
    n[np.linalg.norm(n,axis=1)<.9]=[0,0,1]
    tangent = unit(np.cross(np.eye(3)[np.argmin(abs(n),axis=1)],n))
    rot = Rotation.from_matrix(np.stack([tangent,np.cross(n,tangent),n],axis=2)).as_quat()
    if "TEXCOORD_0" in attr:
        h,w = texture.shape[:2]
        uv = np.clip(interp("TEXCOORD_0"),0,1)
        x,y = np.minimum((uv*[w,h]).astype(int),[w-1,h-1]).T
        rgb = texture[y,x]/255
    else:
        rgb = interp("COLOR_0").clip(0,1)**(1/2.2)
    sigma = np.clip(.96*np.sqrt(cdf[-1]/count),.00016,.003)
    return np.column_stack([p,rgb,np.tile([sigma,sigma,sigma*.44],(count,1)),rot[:,[3,0,1,2]]])


def strands(path,head,count,rng,rgb):
    """Read gaussian-hair-groom output in registered millimetres, preserving strand breaks."""
    with np.load(path,allow_pickle=False) as f:
        p,r,o = f["points"]*.001,f["radii"]*.001,f["offsets"]
    require(p.shape==(len(r),3) and r.ndim==1 and o.ndim==1 and o.dtype.kind in "iu"
            and len(o)>1 and o[0]==0 and o[-1]==len(p) and np.all(np.diff(o.astype('i8'))>=2),"strand offsets")
    require(np.isfinite(p).all() and np.isfinite(r).all() and r.min()>=0,"strand values")
    require(cKDTree(head).query(p[o[:-1]])[0].max()<.015,"register scalp roots to head first")
    ids=np.delete(np.arange(len(p)),o[1:]-1)
    delta=p[ids+1]-p[ids]
    lengths=np.linalg.norm(delta,axis=1)
    require(lengths.sum()>0,"zero length groom")
    k=rng.choice(len(ids),size=count,p=lengths/lengths.sum())
    centers=p[ids[k]]+rng.random((count,1))*delta[k]
    z=unit(delta[k])
    x=unit(np.cross(np.eye(3)[np.argmin(abs(z),axis=1)],z))
    q=Rotation.from_matrix(np.stack((x,np.cross(z,x),z),axis=2)).as_quat()
    radius=np.clip(r[ids[k]],.00025,.002)
    return np.column_stack([centers,np.tile(rgb,(count,1)),radius,radius,
                            np.clip(lengths[k]*.55,.0005,.004),q[:,[3,0,1,2]]])


def encode(cloud):
    p,rgb,scale,q=np.split(cloud,[3,6,9],axis=1)
    require(np.isfinite(cloud).all() and np.all(scale>0),"invalid splat")
    alpha=np.clip((p[:,1]-.106)/.062,.002,.96)
    names=["x","y","z"]+[f"f_dc_{i}" for i in range(3)]+[f"f_rest_{i}" for i in range(9)]
    names+=["opacity"]+[f"scale_{i}" for i in range(3)]+[f"rot_{i}" for i in range(4)]
    header=f"ply\nformat binary_little_endian 1.0\nelement vertex {len(p)}\n"
    header+="".join(f"property float {x}\n" for x in names)+"end_header\n"
    ply=np.column_stack([p,(rgb-.5)/.2820947918,np.zeros((len(p),9)),
                         np.log(alpha/(1-alpha)),np.log(scale),q]).astype("<f4")
    plain=np.column_stack([p,scale]).astype("<f4").view("u1")
    color=np.round(np.column_stack([rgb,alpha])*255)
    raw=np.column_stack([plain,color,128+np.round(q*128)]).clip(0,255).astype("u1")
    return header.encode()+ply.tobytes(),raw.tobytes()


def refine_skin(head,cloud,skin_rows,skin):
    """Run Stage A skin refinement on the sampled cloud. Only RGB of skin samples changes."""
    model=skin["model"]
    ids=skin_refinement.studio_vertex_ids(model,head.tri)
    candidates=np.zeros(len(cloud),bool)
    candidates[:skin_rows]=True
    labels=skin_refinement.label_splats(cloud[:,:3],head.v,head.tri,ids,model,candidates)
    result=skin_refinement.refine(cloud[:,3:6]*255,labels,skin.get("references"),skin.get("settings"))
    refined=cloud.copy()
    refined[result.changed,3:6]=result.rgb[result.changed]/255
    report=dict(result.report)
    if report["applied"]:
        coefficient=lambda rgb:((rgb-.5)/.2820947918).astype("<f4")
        report["splats"]=int(np.any(coefficient(refined[:,3:6])!=coefficient(cloud[:,3:6]),axis=1).sum())
    return refined,report


def build(path,dest,budget=150000,groom=None,hair_rgb=None,skin=None):
    """skin is None or dict(model=GNM Head v4 archive, settings=overrides, references=RGB)."""
    require(1024<=budget<=400000,"budget must be 1024..400000")
    head=Head(path)
    packed=head.pack()
    rng=np.random.default_rng(141)
    parts=head.parts
    require([m["name"] for m in head.doc["meshes"]][1:] in ([],["Cornrows","Beard"])
            and len(parts) in (2,4),"unsupported accessory layout")
    hair=budget//6 if groom or len(parts)>2 else 0
    beard=budget//10 if len(parts)>2 else 0
    oral=budget//9
    layers=[sample(parts[0],budget-hair-beard-oral,rng,head.texture),
            sample(parts[1],oral,rng,None)]
    if groom:
        require(hair_rgb is not None and len(hair_rgb)==3 and all(0<=c<=1 for c in hair_rgb),"hair color")
        layers.append(strands(groom,head.v,hair,rng,hair_rgb))
    elif hair:
        layers.append(sample(parts[2],hair,rng,None))
    if beard:
        layers.append(sample(parts[3],beard,rng,None))
    cloud=np.vstack(layers)
    provenance="GNM Head v4 OpenXR 68. Baked surface color. No learned residual."
    if skin is not None:
        cloud,report=refine_skin(head,cloud,len(layers[0]),skin)
        provenance=skin_refinement.provenance(provenance,report)
    ply,plain=encode(cloud)
    dest=Path(dest)
    require(not dest.exists(),"choose a fresh output directory")
    with TemporaryDirectory(dir=dest.parent) as tmp:
        folder=Path(tmp)/"result"
        bundle=folder/"bundle"
        bundle.mkdir(parents=True)
        def emit(name,data):
            (bundle/name).write_bytes(data)
            return dict(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())
        manifest=dict(version=1,source="prebuilt",format="ply",upAxis="y-up",shDegree=1,
                      splatCount=budget,provenance=provenance,
                      rig=emit("rig.gnmpack",packed),splats=emit("splats.ply",ply),
                      alignment=dict(scale=1,rotation=dict(x=0,y=0,z=0,w=1),translation=dict(x=0,y=0,z=0)),
                      targets=dict(visionOS27=dict(backend="realitykit",splatBudget=150000,shDegree=1,bufferPadding=256),
                                   androidXR=dict(backend="openxr-vulkan",splatBudget=300000,shDegree=1),
                                   standalone=dict(backend="metal",splatBudget=400000,shDegree=1)),
                      refresh=dict(version=0,accumulation="visibility-angle-weighted-uv-sums"))
        (bundle/"manifest.json").write_text(json.dumps(manifest,indent=2)+"\n")
        (folder/"head.splat").write_bytes(plain)
        folder.rename(dest)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("head",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--budget",type=int,default=150000)
    parser.add_argument("--groom",type=Path)
    parser.add_argument("--hair-rgb",nargs=3,type=float)
    parser.add_argument("--models",type=Path,help="GNM v4_0 directory. Enables skin refinement")
    parser.add_argument("--skin-refinement",default="{}",help="JSON object of skinRefinement settings")
    args=parser.parse_args()
    settings=json.loads(args.skin_refinement)
    skin_refinement.settings(settings)
    skin=dict(model=skin_refinement.load_model(args.models),settings=settings) if args.models else None
    build(args.head,args.output,args.budget,args.groom,args.hair_rgb,skin)

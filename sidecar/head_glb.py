"""Create a binary glTF with a skinned Head and an ordered OpenXR morph set."""

import json
import struct

import numpy as np


def normals(vertices, triangles):
    a, b, c = vertices[triangles].transpose(1, 0, 2)
    n = np.cross(b - a, c - a)
    out = np.zeros_like(vertices)
    for ids in triangles.T:
        np.add.at(out, ids, n)
    length = np.linalg.norm(out, axis=1)
    out[length < 1e-12] = [0, 0, 1]
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


class BinaryScene:
    def __init__(self):
        self.data = bytearray()
        self.doc = {
            "asset": {
                "version": "2.0",
                "generator": "GaussianExpo Head v4",
                "copyright": "Includes derived Google GNM v4 data under Apache-2.0",
            },
            "scene": 0,
            "scenes": [{"nodes": [0, 4]}],
            "bufferViews": [],
            "accessors": [],
            "materials": [],
        }

    def view(self, b, target=None):
        self.data.extend(bytes(-len(self.data) % 4))
        entry = {"buffer": 0, "byteOffset": len(self.data), "byteLength": len(b)}
        if target:
            entry["target"] = target
        self.data.extend(b)
        views = self.doc["bufferViews"]
        views.append(entry)
        return len(views) - 1

    def acc(self, array, kind="VEC3", component=5126, bounds=False, target=34962):
        a = np.ascontiguousarray(
            array, dtype={5126: "<f4", 5123: "<u2", 5121: "u1"}[component]
        )
        if not np.isfinite(a).all():
            raise ValueError("non-finite accessor")
        d = dict(
            bufferView=self.view(a.tobytes(), target),
            componentType=component,
            count=len(a),
            type=kind,
        )
        if bounds:
            d.update(min=a.min(0).tolist(), max=a.max(0).tolist())
        self.doc["accessors"].append(d)
        return len(self.doc["accessors"]) - 1

    def finish(self, path):
        self.data.extend(bytes(-len(self.data) % 4))
        self.doc["buffers"] = [{"byteLength": len(self.data)}]
        j = json.dumps(self.doc, separators=(",", ":"), allow_nan=False).encode()
        j += b" " * (-len(j) % 4)
        with open(path, "wb") as f:
            f.write(
                struct.pack(
                    "<4sIII4s",
                    b"glTF",
                    2,
                    len(j) + len(self.data) + 28,
                    len(j),
                    b"JSON",
                )
            )
            f.write(j)
            f.write(struct.pack("<I4s", len(self.data), b"BIN\0"))
            f.write(self.data)


def skin_faces(model):
    """Faces that carry the photographic atlas. The oral cavity is split away from skin."""
    tri = model["triangles"]
    groups = dict(zip(model["vertex_group_names"], model["vertex_groups"]))
    return (groups["skin"][tri].min(1) > 0.5) & ~(groups["mouth_sock"][tri].mean(1) > 0.55)


def primitive_vertices(model, mask, textured):
    """Model vertex index per primitive vertex, the primitive's triangle indices and UVs.

    Textured vertices are unique per model vertex and UV, so UV seams duplicate them.
    """
    selected = model["triangles"][mask]
    if textured:
        uv = model["triangle_uvs"][mask].reshape(-1, 2)
        key = np.column_stack((selected.ravel(), uv))
        unique, index = np.unique(key, axis=0, return_inverse=True)
        tex = unique[:, 1:].copy()
        tex[:, 1] = 1 - tex[:, 1]
        return unique[:, 0].astype(int), index.reshape(-1), tex
    ids, index = np.unique(selected.ravel(), return_inverse=True)
    return ids, index.reshape(-1), None


def export(path, vertices, joints, model, atlas, skin_faces, colors, animation=None):
    scene = BinaryScene()
    d = scene.doc
    names = model["expression_names"].tolist()
    if (
        len(names) != 68
        or len(set(names)) != 68
        or model["joint_parent_indices"].tolist() != [-1, 0, 1, 1]
    ):
        raise ValueError("Expected GNM OpenXR Head v4")
    d["nodes"] = [
        dict(
            name=str(name),
            translation=(joints[i] - (joints[parent] if parent >= 0 else 0)).tolist(),
        )
        for i, (name, parent) in enumerate(
            zip(model["joint_names"], model["joint_parent_indices"])
        )
    ]
    d["nodes"][0]["children"] = [1]
    d["nodes"][1]["children"] = [2, 3]
    d["nodes"].append(dict(mesh=0, skin=0, name="Head"))
    matrices = np.repeat(np.eye(4)[None], 4, axis=0)
    matrices[:, 3, :3] = -joints
    d["skins"] = [
        dict(
            inverseBindMatrices=scene.acc(matrices, "MAT4", target=None),
            skeleton=0,
            joints=[0, 1, 2, 3],
        )
    ]
    d["images"] = [dict(bufferView=scene.view(atlas), mimeType="image/png")]
    d["textures"] = [dict(source=0)]
    prim = []
    d["meshes"] = [
        dict(
            name="GNM Head v4",
            primitives=prim,
            weights=[0.0] * 68,
            extras={"targetNames": names},
        )
    ]
    tri = model["triangles"]
    weights = model["skinning_weights"].T
    base_n = normals(vertices, tri)
    basis = model["expression_basis"]
    dn = np.array([normals(vertices + delta, tri) - base_n for delta in basis])
    for textured, mask in [(True, skin_faces), (False, ~skin_faces)]:
        pbr = dict(metallicFactor=0, roughnessFactor=0.72 if textured else 0.39)
        ids, index, tex = primitive_vertices(model, mask, textured)
        if textured:
            attrs = {"TEXCOORD_0": scene.acc(tex, "VEC2")}
            pbr["baseColorTexture"] = dict(index=0)
        else:
            attrs = {"COLOR_0": scene.acc(np.clip(colors[ids], 0, 1) ** 2.2)}
        if len(ids) >= 65535:
            raise ValueError("Vertex index overflow")
        ordered = np.broadcast_to(np.arange(4), (len(ids), 4)).copy()
        ordered[weights[ids] == 0] = 0
        attrs.update(
            POSITION=scene.acc(vertices[ids], bounds=True),
            NORMAL=scene.acc(base_n[ids]),
            JOINTS_0=scene.acc(ordered, "VEC4", 5121),
            WEIGHTS_0=scene.acc(weights[ids], "VEC4"),
        )
        d["materials"].append(
            dict(
                name="Skin" if textured else "Eyes and mouth", pbrMetallicRoughness=pbr
            )
        )
        targets = [
            dict(POSITION=scene.acc(delta[ids], bounds=True), NORMAL=scene.acc(nd[ids]))
            for delta, nd in zip(basis, dn)
        ]
        prim.append(
            dict(
                attributes=attrs,
                indices=scene.acc(index.ravel(), "SCALAR", 5123, target=34963),
                material=len(prim),
                targets=targets,
            )
        )
    if animation is not None:
        times, poses = animation
        if poses.shape != (len(times), 68) or not np.all(np.diff(times) > 0):
            raise ValueError("Invalid control track")
        time = scene.acc(times[:, None], "SCALAR", bounds=True, target=None)
        output = scene.acc(poses.flatten(), "SCALAR", target=None)
        d["animations"] = [
            dict(
                name="Expression check",
                samplers=[dict(input=time, output=output, interpolation="LINEAR")],
                channels=[dict(sampler=0, target=dict(node=4, path="weights"))],
            )
        ]
    scene.finish(path)

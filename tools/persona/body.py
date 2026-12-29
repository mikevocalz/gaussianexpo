"""Direct GNM Body v4.0 fitting. No Head identity coefficients are transferred."""
from pathlib import Path
import hashlib
import json
import os
import numpy as np

BODY_SHA = '262c7a3ff1a3b28926b3b251324a58c465eace7a8d1950c9da28f41db3556353'
MAP = json.loads(Path(__file__).with_name('body_landmarks.json').read_text())


def load():
    path = Path(os.environ['PERSONA_BODY_MODEL'])
    with path.open('rb') as f:
        if hashlib.file_digest(f, 'sha256').hexdigest() != BODY_SHA:
            raise ValueError('Expected GNM Body v4.0')
    return np.load(path, allow_pickle=False)


def detect(images):
    import mediapipe as mp
    from mediapipe.tasks.python import vision
    from mediapipe.tasks.python.core.base_options import BaseOptions
    opts = vision.FaceLandmarkerOptions(
        base_options=BaseOptions(model_asset_path=os.environ['PERSONA_FACE_MODEL']), num_faces=2)
    result = []
    with vision.FaceLandmarker.create_from_options(opts) as detector:
        for i, image in enumerate(images):
            faces = detector.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=image)).face_landmarks
            if len(faces) != 1:
                raise ValueError(f'Expected one detectable face in image {i+1}')
            pts = np.array([[p.x, p.y] for p in faces[0]]) * image.shape[1::-1]
            result.append(pts[MAP['mediapipe']])
    return result


def camera(points, observed):
    """Fit two perpendicular, equal-scale camera axes. Y runs down in photos."""
    x = points - points.mean(0)
    y = observed - observed.mean(0)
    linear = np.linalg.lstsq(x, y, rcond=None)[0].T
    u, _, vt = np.linalg.svd(linear, full_matrices=False)
    axes = u @ vt
    projected = x @ axes.T
    scale = (projected * y).sum() / (projected ** 2).sum()
    return np.column_stack((axes * scale, observed.mean(0) - axes @ points.mean(0) * scale))


def project(points, pose):
    return points @ pose[:, :3].T + pose[:, 3]


def fit(model, observations, iterations=12, neutral_count=3):
    ids = np.array(MAP['vertices'])
    weights = np.array(MAP['weights'])
    def sparse(v):
        return np.einsum('...nki,nk->...ni', v[..., ids, :], weights)
    template = model['template_vertex_positions']
    basis = model['vertex_identity_basis']
    # Fit only the residual facial modes. Preserve skeletal, hand and body defaults.
    face = np.flatnonzero(np.char.startswith(model['identity_names'], 'face_'))
    neutral = sparse(template)
    shape = sparse(basis[face])
    expressions = model['expression_basis']
    movement = sparse(expressions)
    identity = np.zeros(len(basis))
    channels = np.zeros((len(observations), len(movement)))
    cameras = [camera(neutral, pts) for pts in observations]
    def solve(a, b, ridge):
        # Solve in observation space for the underdetermined expression solve.
        if len(a) < a.shape[1]:
            return a.T @ np.linalg.solve(a @ a.T + np.eye(len(a)) * ridge**2, b)
        return np.linalg.solve(a.T @ a + np.eye(a.shape[1]) * ridge**2, a.T @ b)
    def design(modes, pose):
        return np.einsum('knc,pc->npk', modes, pose[:, :3]).reshape(-1, len(modes))
    def delta(modes, values):
        return np.einsum('knc,k->nc', modes, values)
    for _ in range(iterations):
        rows, residuals = [], []
        # Identity comes from neutral front and opposing turns only; a smile or open
        # mouth should adjust expression, not permanently change the jawline.
        for pose, obs, ex in zip(cameras[:3], observations[:3], channels[:3]):
            raw = obs - project(neutral + delta(movement, ex), pose)
            error = np.linalg.norm(obs - project(neutral + delta(shape, identity[face])
                                                + delta(movement, ex), pose), axis=1)
            reference = max(np.median(error), 1.)
            weight = np.sqrt(np.minimum(1., 2.5 * reference / np.maximum(error, 1e-6)))
            rows.append(design(shape, pose) * np.repeat(weight, 2)[:, None])
            residuals.append((raw * weight[:, None]).ravel())
        identity[face] = solve(np.vstack(rows), np.concatenate(residuals), 12).clip(-3, 3)
        rest = neutral + delta(shape, identity[face])
        for i, (pose, obs) in enumerate(zip(cameras, observations)):
            residual = (obs - project(rest, pose)).ravel()
            channels[i] = solve(design(movement, pose), residual, 25 if i < neutral_count else 10).clip(-3, 3)
            cameras[i] = camera(rest + delta(movement, channels[i]), obs)
    errors = [np.sqrt(np.mean(np.sum((project(rest + delta(movement, ex), pose) - obs)**2, axis=1)))
              for ex, pose, obs in zip(channels, cameras, observations)]
    vertices = template + delta(basis[face], identity[face])
    joints = model['template_joint_positions'] + delta(model['joint_identity_basis'], identity)
    return vertices, joints, expressions, channels, cameras, errors, rest

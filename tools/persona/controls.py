"""Generate pose targets in the shared v4 expression basis, never identity."""
import os
import numpy as np

PRESETS = {
    'smile': dict(jaw_drop=.23, lip_corner_puller=.94, cheek_raiser=.48, upper_lip_raiser=.28),
    'blink': dict(eyes_closed=1.),
    'raised_brows': dict(inner_brow_raiser=.65),
    'speech_open': dict(jaw_drop=.52, lower_lip_depressor=.14),
    'speech_round': dict(jaw_drop=.24, lip_pucker=.65),
    'tongue_out': dict(jaw_drop=.65, tongue_out=1., lower_lip_depressor=.15),
}


def targets():
    from gnm.shape import gnm_numpy
    from gnm.shape.conversion.openxr.openxr_to_pca.openxr_to_pca_converter import OpenXRToPCAConverter
    head, xr = [gnm_numpy.GNM.from_custom_file(os.environ[k])
                for k in ('PERSONA_HEAD_MODEL', 'PERSONA_OPENXR_MODEL')]
    names = np.load(os.environ['PERSONA_OPENXR_MODEL'])['expression_names']
    mapping = OpenXRToPCAConverter(head, xr)(np.eye(len(names)))
    if mapping.shape != (68, 383) or not np.isfinite(mapping).all():
        raise ValueError('Expected v4 OpenXR and PCA models')
    frames = []
    for preset in PRESETS.values():
        frame = np.zeros(383)
        for name, value in preset.items():
            indices = [i for i, n in enumerate(names) if n == name or n.startswith(name+'_')]
            if not indices:
                raise ValueError(name)
            frame += value * mapping[indices].sum(axis=0)
        frames.append(frame)
    return np.array(frames)

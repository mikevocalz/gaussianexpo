"""Materials and sampling on the existing deformable GNM Body oral surfaces.

GNM supplies the lip surfaces, enclosed mouth sock, separate upper/lower
dentition meshes and tongue. No geometry is inferred from a photograph here.
"""
import numpy as np

GROUPS = ('upper_lip', 'lower_lip', 'mouth_sock', 'upper_teeth_and_gums',
          'lower_teeth_and_gums', 'teeth', 'gums', 'tongue')


def sampling_density(triangles, groups):
    # Retain small folds and separate the thin labial/dental surfaces rather
    # than letting large body-sized splats extend across the mouth opening.
    mouth = np.logical_or.reduce([groups[name] for name in GROUPS])
    return np.where(mouth[triangles].any(axis=1), 3., 1.)


def group_weights(corners, weights, groups):
    return {name: np.clip(np.einsum('ij,ij->i', groups[name][corners], weights), 0, 1)
            for name in GROUPS}


def shade(colors, normals, weights, *, sampled):
    """Keep observed lip detail; explicitly shade oral surfaces from the rig.

    The lip border is interpolated barycentrically, never classified by the
    first corner alone. No tooth pixels from a photographed smile are used
    for the tooth mesh or mouth sock.
    """
    color = colors.copy()
    lip = np.minimum(weights['upper_lip'] + weights['lower_lip'], 1.)
    # A small relative tint preserves the capture's pigmentation and gradients.
    tint = np.clip(color * [1.025, .87, .88], 0, 255)
    lip_weight = lip * np.where(sampled, .32, .68)
    color += (tint - color) * lip_weight[:, None]

    light = .70 + .30 * np.clip(normals @ [.25, .45, .84], 0., 1.)
    arch = np.maximum(weights['upper_teeth_and_gums'], weights['lower_teeth_and_gums'])
    teeth = np.minimum(weights['teeth'], arch)
    gum = np.minimum(weights['gums'], arch)
    dental = np.maximum(teeth, gum)
    enamel = np.divide(teeth, teeth + gum, out=np.zeros_like(teeth), where=(teeth + gum) > 0)
    dental_color = (np.array([139., 74., 81.]) + enamel[:, None] * [81., 139., 118.])
    for coverage, material, lighting in (
        (weights['mouth_sock'], [48., 21., 28.], .85),
        (dental, dental_color, light[:, None]),
        (weights['tongue'], [158., 74., 89.], light[:, None]),
    ):
        color = color * (1 - coverage[:, None]) + np.asarray(material) * lighting * coverage[:, None]
    return color

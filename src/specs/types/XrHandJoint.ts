/**
 * An OpenXR hand joint (`XrHandJointEXT`), in spec order. {@linkcode HandSample.orientations}
 * holds one quaternion per joint in this order.
 */
export type XrHandJoint =
  | 'palm' | 'wrist'
  | 'thumb-metacarpal' | 'thumb-proximal' | 'thumb-distal' | 'thumb-tip'
  | 'index-metacarpal' | 'index-proximal' | 'index-intermediate' | 'index-distal' | 'index-tip'
  | 'middle-metacarpal' | 'middle-proximal' | 'middle-intermediate' | 'middle-distal' | 'middle-tip'
  | 'ring-metacarpal' | 'ring-proximal' | 'ring-intermediate' | 'ring-distal' | 'ring-tip'
  | 'little-metacarpal' | 'little-proximal' | 'little-intermediate' | 'little-distal' | 'little-tip';

import 'react-native-nitro-modules';

export { GaussianView, type GaussianViewProps } from './GaussianView';
export { GaussianScene } from './specs/GaussianScene.nitro';
export type {
  Alignment,
  LoadOptions,
  PersonaRegion,
  Quaternion,
  SplatFormat,
  UpAxis,
  Vector3,
} from './specs/GaussianScene.nitro';
export type { Camera } from './specs/NativeGaussianView.nitro';
export { createBodyV4GazeWriter, type EyeDirection } from './gaze';
export { GnmRig } from './specs/GnmRig.nitro';
export { createPersonaDriver, type ExpressionTimeline } from './performance';
export { createSpatialPersonaDriver, type AvatarBinding, type SpatialFrame } from './spatialPersona';

export {
  createExpressionController,
  type ExpressionController,
  type ExpressionProfile,
  type ExpressionRig,
} from './expression';

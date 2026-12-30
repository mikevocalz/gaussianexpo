import 'react-native-nitro-modules';

export { Avatar } from './specs/Avatar.nitro';
export type { AvatarManifest } from './avatarManifest';
export type { AvatarProfile } from './specs/types/AvatarProfile';
export type { BundleSource } from './specs/types/BundleSource';
export type { BundleTarget } from './specs/types/BundleTarget';
export type { LoadAvatarOptions } from './specs/types/LoadAvatarOptions';
export { getGaussianErrorCode, type GaussianErrorCode } from './errors';
export { GaussianView, type GaussianViewProps } from './GaussianView';
export { GaussianScene } from './specs/GaussianScene.nitro';
export type { Alignment } from './specs/types/Alignment';
export type { Camera } from './specs/types/Camera';
export type { LoadOptions } from './specs/types/LoadOptions';
export type { PersonaRegion } from './specs/types/PersonaRegion';
export type { Quaternion } from './specs/types/Quaternion';
export type { RigFrame } from './specs/types/RigFrame';
export type { SplatFormat } from './specs/types/SplatFormat';
export type { UpAxis } from './specs/types/UpAxis';
export type { Vector3 } from './specs/types/Vector3';
export { createBodyV4GazeWriter, type EyeDirection } from './gaze';
export { GnmRig } from './specs/GnmRig.nitro';
export type { RigBinding } from './specs/RigBinding.nitro';
export { createHeadSpeechPlayer, createPersonaDriver, type ExpressionTimeline } from './performance';
export {
  createExpressionController,
  type ExpressionController,
  type ExpressionProfile,
  type ExpressionRig,
} from './expression';

export { createSpatialPersonaDriver, type AvatarBinding, type SpatialFrame } from './spatialPersona';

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
export { createHeadSpeechPlayer, createPersonaDriver, type ExpressionTimeline } from './performance';
export {
  createExpressionController,
  type ExpressionController,
  type ExpressionProfile,
  type ExpressionRig,
} from './expression';

import { GaussianScene as Scenes } from './specs/GaussianScene.nitro';
import { GnmRig as Rigs } from './specs/GnmRig.nitro';
import { ingestAvatarBundle, type BundleSource, type BundleTarget } from './avatarBundle';

export type { AvatarManifest } from './avatarManifest';
export type { BundleSource, BundleTarget } from './avatarBundle';
export { parseAvatarManifest } from './avatarBundle';

/** Load a verified directory or streamed bundle through the existing Nitro objects. */
export function loadAvatarBundle(source: BundleSource, target: BundleTarget, deviceBudget?: number) {
  return ingestAvatarBundle(source, target, Scenes, Rigs, deviceBudget);
}
export { createSpatialPersonaDriver, type AvatarBinding, type SpatialFrame } from './spatialPersona';
export { loadHeadAvatar, type HeadBundleInput } from './AvatarStudio';
export { fetchApprovedAvatar } from './ApprovedAvatar';

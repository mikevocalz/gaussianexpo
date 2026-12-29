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
export { GnmRig } from './specs/GnmRig.nitro';
export { loadHeadAvatar, type HeadBundleInput } from './AvatarStudio';

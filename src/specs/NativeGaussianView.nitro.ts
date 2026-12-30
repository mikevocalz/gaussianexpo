import { Android, Apple, type HybridView } from 'react-native-nitro-modules';
import type { Camera } from './types/Camera';
import type { Color } from './types/Color';

export * from '#nitro/NativeGaussianView';

/**
 * The view behind `GaussianView`.
 *
 * Nitrogen cannot pass a C++ HybridObject to Swift or Kotlin, so this takes the scene's id.
 */
@Apple({
  language: 'swift',
  implementation: { className: 'HybridNativeGaussianView' },
})
@Android({
  language: 'kotlin',
  implementation: { className: 'HybridNativeGaussianView' },
})
export declare class NativeGaussianView extends HybridView {
  sceneId?: number;
  camera?: Camera;
  /** @default transparent */
  background?: Color;
  onReady?: () => void;
  onError?: (error: Error) => void;
}

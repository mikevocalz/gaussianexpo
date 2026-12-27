import { Android, Apple, type HybridView } from 'react-native-nitro-modules';
import type { Vector3 } from './GaussianScene.nitro';

export * from '#nitro/NativeGaussianView';

/** A perspective camera. */
export interface Camera {
  position: Vector3;
  target: Vector3;
  /** Vertical field of view in radians. */
  verticalFov: number;
  /** Near plane distance. */
  near: number;
  /** Far plane distance. */
  far: number;
}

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
  onReady?: () => void;
  onError?: (message: string) => void;
}

import type { Quaternion } from './Quaternion';
import type { Vector3 } from './Vector3';

/**
 * Moves a cloud onto a rig: scale first, then rotation, then translation.
 * @see {@linkcode GaussianScene.bindToRig}
 */
export interface Alignment {
  /** Uniform scale. Must be positive. */
  scale: number;
  /** Rotation after scaling. */
  rotation: Quaternion;
  /** Translation in metres, applied last. */
  translation: Vector3;
}

import type { Quaternion } from './Quaternion';
import type { Vector3 } from './Vector3';

/**
 * Moves a cloud onto a rig: scale first, then rotation, then translation.
 * @see {@linkcode GaussianScene.bindToRig}
 */
export interface Alignment {
  scale: number;
  rotation: Quaternion;
  translation: Vector3;
}

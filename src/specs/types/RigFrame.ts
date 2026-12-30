import type { Vector3 } from './Vector3';

/**
 * One frame of rig parameters for {@linkcode GnmRig.commitFrame}. Omitted fields keep their last
 * committed value. Buffers hold 32-bit floats and are copied once, under one lock.
 */
export interface RigFrame {
  /** {@linkcode GnmRig.expressionCount} coefficients in rig order. */
  expression?: ArrayBuffer;
  /** A bone-aligned axis-angle triplet per joint, in radians, in {@linkcode GnmRig.jointNames} order. */
  rotations?: ArrayBuffer;
  /** Root joint position in metres. */
  translation?: Vector3;
}

import type { Vector3 } from './Vector3';

/**
 * Pose supplied by the app, for example from an animation or a gesture library when nothing is
 * tracked. Drives head, neck and wrists, and fills untracked eyes and fingers.
 */
export interface PoseSample {
  /** A bone-aligned axis-angle triplet per joint, in radians, in {@linkcode GnmRig.jointNames} order. */
  rotations?: ArrayBuffer;
  /** Root joint position in metres. */
  translation?: Vector3;
  /** Weights in {@linkcode AvatarDriverOptions.expressionTargets} order, from 0 to 1. Added below tracking and speech. */
  expressionWeights?: ArrayBuffer;
}

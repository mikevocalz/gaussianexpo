import type { HandSide } from './HandSide';
import type { Quaternion } from './Quaternion';
import type { XrHandJoint } from './XrHandJoint';

/**
 * Maps one tracked OpenXR joint onto one rig joint, from the model's calibration.
 * @see {@linkcode AvatarDriverOptions.handBindings}
 */
export interface HandBinding {
  /** Rig joint name, from {@linkcode GnmRig.jointNames}. */
  joint: string;
  /** Which tracked hand drives the joint. */
  side: HandSide;
  /** Tracked joint that drives {@linkcode HandBinding.joint}. */
  source: XrHandJoint;
  /** Tracked joint the rotation is taken relative to. */
  parent: XrHandJoint;
  /** Neutral inverse-parent times child rotation. */
  rest: Quaternion;
  /** GNM bone axes in neutral child space. */
  basis: Quaternion;
}

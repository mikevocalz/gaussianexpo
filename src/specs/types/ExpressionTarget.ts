/**
 * A named, artist-calibrated expression: a signed delta from neutral in rig order.
 * @see {@linkcode AvatarDriverOptions.expressionTargets}
 */
export interface ExpressionTarget {
  /** Unique name. Idle motion drives targets named after OpenXR channels, such as `eyes_closed_l`. */
  name: string;
  /** {@linkcode GnmRig.expressionCount} float32 deltas. */
  delta: ArrayBuffer;
}

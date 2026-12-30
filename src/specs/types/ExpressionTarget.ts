/**
 * A named, artist-calibrated expression: a signed delta from neutral in rig order.
 * @see {@linkcode AvatarDriverOptions.expressionTargets}
 */
export interface ExpressionTarget {
  name: string;
  /** {@linkcode GnmRig.expressionCount} float32 deltas. */
  delta: ArrayBuffer;
}

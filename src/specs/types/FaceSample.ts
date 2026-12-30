/**
 * Tracked face for one {@linkcode AvatarDriver.update}. Channels that are not tracked fall back
 * to speech, then neutral. An explicit zero on a tracked channel wins.
 */
export interface FaceSample {
  /** {@linkcode GnmRig.expressionCount} float32 weights in rig order. */
  weights: ArrayBuffer;
  /**
   * One byte per channel; non-zero means tracked. Follows the OpenXR face tracker's validity.
   * @default every channel tracked
   */
  trackedChannels?: ArrayBuffer;
}

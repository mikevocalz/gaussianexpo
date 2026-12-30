/**
 * Baked speech motion, uploaded once and sampled natively at {@linkcode DriverInput.timeSeconds}.
 * @see {@linkcode AvatarDriverOptions.speechTrack}
 */
export interface SpeechTrack {
  /** Frames of {@linkcode GnmRig.expressionCount} float32 coefficients in rig order, back to back. */
  frames: ArrayBuffer;
  /** Frames per second of {@linkcode SpeechTrack.frames}. Must be positive. */
  framesPerSecond: number;
}

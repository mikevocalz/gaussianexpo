/**
 * Turns on the driver's own motion for whatever nothing else drives: blinks, saccades, gaze
 * breaks, breathing, sway, head drift, resting smiles, and beat gestures while speaking.
 * @see {@linkcode AvatarDriverOptions.idle}
 */
export interface IdleOptions {
  /**
   * Seeds the motion, so the same seed and inputs give the same frames. Give each persona its
   * own seed so that two of them never blink together.
   * @default 1
   */
  seed?: number;
}

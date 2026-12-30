/**
 * Gaze for one eye in avatar-local radians. Positive yaw turns +Z toward +X; positive pitch looks up.
 * @see {@linkcode GazeSample}
 */
export interface EyeDirection {
  /** Turn about +Y. Positive turns +Z toward +X. */
  yawRadians: number;
  /** Turn up or down. Positive looks up. */
  pitchRadians: number;
}

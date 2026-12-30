/**
 * Gaze for one eye in avatar-local radians. Positive yaw turns +Z toward +X; positive pitch looks up.
 * @see {@linkcode GazeSample}
 */
export interface EyeDirection {
  yawRadians: number;
  pitchRadians: number;
}

/** One tracked hand for {@linkcode HandsSample}, as reported by OpenXR hand tracking. */
export interface HandSample {
  /** 26 float32 quaternions (x, y, z, w) in {@linkcode XrHandJoint} order. */
  orientations: ArrayBuffer;
  /** One byte per joint; non-zero when the orientation is valid. Invalid joints fall back to the supplied pose. */
  orientationValid: ArrayBuffer;
}

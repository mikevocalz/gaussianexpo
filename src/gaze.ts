/** Gaze in avatar-local radians: positive yaw turns +Z toward +X; positive pitch looks up. */
export interface EyeDirection {
  readonly yaw: number;
  readonly pitch: number;
}

/**
 * Compile a per-eye writer for GNM Body v4 (rig-aligned eye joint axes).
 * Updates only the named eye triplets; the caller remains the sole writer of
 * the complete rotation buffer passed into GnmRig.setRotations.
 */
export function createBodyV4GazeWriter(jointNames: readonly string[]) {
  const index = (name: string) => {
    const i = jointNames.indexOf(name);
    if (i < 0 || jointNames.lastIndexOf(name) !== i) throw new RangeError(`Missing unique ${name} joint`);
    return i * 3;
  };
  const leftOffset = index('left_eye');
  const rightOffset = index('right_eye');
  const length = jointNames.length * 3;

  const clamp = (v: number, max: number) => Math.max(-max, Math.min(max, v));
  const write = (rotation: number[] | Float32Array, offset: number, dir?: EyeDirection) => {
    if (!dir || (dir.yaw === 0 && dir.pitch === 0)) {
      rotation[offset] = rotation[offset + 1] = rotation[offset + 2] = 0;
      return;
    }
    // Q = yaw(Y) * upPitch(-X), converted to a single axis-angle vector.
    const yaw = clamp(dir.yaw, .42) * .5;
    const pitch = clamp(dir.pitch, .32) * -.5;
    const cy = Math.cos(yaw), sy = Math.sin(yaw);
    const cx = Math.cos(pitch), sx = Math.sin(pitch);
    const x = cy * sx, y = sy * cx, z = -sy * sx, w = cy * cx;
    const magnitude = Math.hypot(x, y, z);
    const multiplier = magnitude > 1e-9 ? 2 * Math.atan2(magnitude, w) / magnitude : 2;
    rotation[offset] = x * multiplier;
    rotation[offset + 1] = y * multiplier;
    rotation[offset + 2] = z * multiplier;
  };

  return (rotation: number[] | Float32Array, left?: EyeDirection, right?: EyeDirection, preserveMissing = false) => {
    if (rotation.length !== length) throw new RangeError('Wrong GNM rotation buffer length');
    if ((left && (!Number.isFinite(left.yaw) || !Number.isFinite(left.pitch))) ||
        (right && (!Number.isFinite(right.yaw) || !Number.isFinite(right.pitch)))) {
      throw new RangeError('Gaze requires finite yaw and pitch');
    }
    if (left || !preserveMissing) write(rotation, leftOffset, left);
    if (right || !preserveMissing) write(rotation, rightOffset, right);
  };
}

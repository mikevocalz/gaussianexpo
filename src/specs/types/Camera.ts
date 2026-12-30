import type { Vector3 } from './Vector3';

/** A perspective camera for `GaussianView`. */
export interface Camera {
  /** Where the camera is, in metres. */
  position: Vector3;
  /** The point the camera looks at, in metres. Must differ from `position`. */
  target: Vector3;
  /**
   * The direction that appears upward on screen. It must not point along the line from
   * `position` to `target`.
   * @default { x: 0, y: 1, z: 0 }
   */
  up?: Vector3;
  /** Vertical field of view, between 0 and π. */
  verticalFovRadians: number;
  /** Near clip distance in metres. Must be positive. */
  nearM: number;
  /** Far clip distance in metres. Must be greater than `nearM`. */
  farM: number;
}

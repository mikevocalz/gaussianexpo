import type { Vector3 } from './Vector3';

/** A perspective camera for `GaussianView`. */
export interface Camera {
  position: Vector3;
  target: Vector3;
  /**
   * The direction that appears upward on screen. It must not point along the line from
   * `position` to `target`.
   * @default { x: 0, y: 1, z: 0 }
   */
  up?: Vector3;
  verticalFovRadians: number;
  nearM: number;
  farM: number;
}

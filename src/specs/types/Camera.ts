import type { Vector3 } from './Vector3';

/** A perspective camera for `GaussianView`. */
export interface Camera {
  position: Vector3;
  target: Vector3;
  /** Vertical field of view in radians. */
  verticalFov: number;
  /** Near plane distance. */
  near: number;
  /** Far plane distance. */
  far: number;
}

import { Android, Apple, type HybridObject } from 'react-native-nitro-modules';
import type { GnmRig } from './GnmRig.nitro';
import type { Alignment } from './types/Alignment';
import type { LoadOptions } from './types/LoadOptions';
import type { RigBinding } from './RigBinding.nitro';
import type { Vector3 } from './types/Vector3';

export * from '#nitro/GaussianScene';

/** A decoded splat cloud, optionally attached to a rig. */
@Apple({
  language: 'c++',
  implementation: { include: '"HybridGaussianScene.hpp"', className: 'HybridGaussianScene' },
})
@Android({
  language: 'c++',
  implementation: { include: '"HybridGaussianScene.hpp"', className: 'HybridGaussianScene' },
})
export declare class GaussianScene extends HybridObject {
  /** Decodes a PLY, SPZ or `.splat` file on a background thread. */
  static load(data: ArrayBuffer, options?: LoadOptions): Promise<GaussianScene>;

  /** Number that `GaussianView` uses to find this scene. */
  readonly id: number;
  /** Splats in the scene. */
  readonly splatCount: number;
  /** Splats left out because they held invalid values. */
  readonly skippedCount: number;
  /** Highest spherical-harmonic degree, from 0 to 3. */
  readonly shDegree: number;
  /** Smallest corner of the splat centers. */
  readonly min: Vector3;
  /** Largest corner of the splat centers. */
  readonly max: Vector3;

  /**
   * Attaches every splat to the rig's surface, using its current identity in the rest pose.
   *
   * When binds overlap, the last one called is attached, whichever finishes first. The others
   * resolve to bindings that are already stale.
   */
  bindToRig(rig: GnmRig, alignment?: Alignment): Promise<RigBinding>;
}

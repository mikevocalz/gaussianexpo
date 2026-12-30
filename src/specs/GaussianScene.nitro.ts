import { Android, Apple, type HybridObject } from 'react-native-nitro-modules';
import type { GnmRig } from './GnmRig.nitro';
import type { Alignment } from './types/Alignment';
import type { LoadOptions } from './types/LoadOptions';
import type { PersonaRegion } from './types/PersonaRegion';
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
   * Resolves to the largest distance from a splat to the surface, in metres. A large value
   * usually means that the alignment is wrong. Wait for it before changing the rig's identity or
   * binding again.
   */
  bindToRig(rig: GnmRig, alignment?: Alignment): Promise<number>;

  /** Fades one region of a bound scene, for example while a hand is not tracked. */
  setRegionOpacity(region: PersonaRegion, opacity: number): void;
}

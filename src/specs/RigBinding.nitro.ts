import { Android, Apple, type HybridObject } from 'react-native-nitro-modules';
import type { PersonaRegion } from './types/PersonaRegion';

export * from '#nitro/RigBinding';

/**
 * A scene attached to a rig's surface, returned by {@linkcode GaussianScene.bindToRig}.
 * A newer bind of the same scene replaces this one, even if it finishes first.
 */
@Apple({ language: 'c++', implementation: { include: '"HybridRigBinding.hpp"', className: 'HybridRigBinding' } })
@Android({ language: 'c++', implementation: { include: '"HybridRigBinding.hpp"', className: 'HybridRigBinding' } })
export declare class RigBinding extends HybridObject {
  /** Largest distance from a splat to the rig surface, in metres. A large value usually means a wrong alignment. */
  readonly maxDistanceM: number;
  /** Regions this rig can fade. `head-v4` has only `bust`. */
  readonly availableRegions: PersonaRegion[];
  /** True after the rig's identity changed or a newer bind replaced this one. */
  readonly isStale: boolean;

  /**
   * Fades one region, for example while a hand is not tracked.
   * @throws `E_REGION_UNAVAILABLE` for a region not in {@linkcode RigBinding.availableRegions}.
   * @throws `E_BINDING_STALE` when {@linkcode RigBinding.isStale} is true.
   */
  setRegionOpacity(region: PersonaRegion, opacity: number): void;
}

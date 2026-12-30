import { Android, Apple, type HybridObject } from 'react-native-nitro-modules';
import type { AvatarDriver } from './AvatarDriver.nitro';
import type { GaussianScene } from './GaussianScene.nitro';
import type { GnmRig } from './GnmRig.nitro';
import type { RigBinding } from './RigBinding.nitro';
import type { AvatarDriverOptions } from './types/AvatarDriverOptions';
import type { AvatarProfile } from './types/AvatarProfile';
import type { BundleSource } from './types/BundleSource';
import type { LoadAvatarOptions } from './types/LoadAvatarOptions';

export * from '#nitro/Avatar';

/**
 * A verified, bound persona from one Avatar Bundle v1: a scene, its rig and their binding.
 * Dispose it when the screen goes away; there is no cancellation for a pending load.
 */
@Apple({ language: 'c++', implementation: { include: '"HybridAvatar.hpp"', className: 'HybridAvatar' } })
@Android({ language: 'c++', implementation: { include: '"HybridAvatar.hpp"', className: 'HybridAvatar' } })
export declare class Avatar extends HybridObject {
  /**
   * Reads, hashes (SHA-256), budgets, decodes and binds a bundle. A failed load releases
   * everything it created before rejecting.
   * @throws `E_MANIFEST_INVALID`, `E_ASSET_READ`, `E_HASH_MISMATCH`, `E_CLOUD_TOO_LARGE`,
   *   `E_PROFILE_UNSUPPORTED`, `E_FILE_INVALID` or `E_INVALID_ARGUMENT`.
   */
  static load(source: BundleSource, options: LoadAvatarOptions): Promise<Avatar>;

  /** Which rig the bundle carries, derived from its expression and joint counts. */
  readonly profile: AvatarProfile;
  /** Pass to {@linkcode GaussianView}. */
  readonly scene: GaussianScene;
  /** The rig. While a driver exists, write to it only through {@linkcode Avatar.createDriver}. */
  readonly rig: GnmRig;
  /** The scene's attachment to the rig: fit distance and region opacity. */
  readonly binding: RigBinding;

  /**
   * Creates the rig's single native writer.
   * @throws `E_RIG_OWNED` if a driver for this avatar already exists, or `E_INVALID_ARGUMENT` for
   *   options that do not fit the rig.
   */
  createDriver(options: AvatarDriverOptions): AvatarDriver;
}

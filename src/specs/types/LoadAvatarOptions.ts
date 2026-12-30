import type { BundleTarget } from './BundleTarget';

/** Options for {@linkcode Avatar.load}. */
export interface LoadAvatarOptions {
  /** The manifest target to load. */
  target: BundleTarget;
  /**
   * Rejects with `E_CLOUD_TOO_LARGE` above this many splats. Lower than the target's own cap is
   * allowed; higher is clamped to it.
   * @default the target's cap from the engine's device policy
   */
  maxSplatCount?: number;
}

import { Android, Apple, type HybridObject } from 'react-native-nitro-modules';
import type { RigFrame } from './types/RigFrame';

export * from '#nitro/GnmRig';

/**
 * A GNM Body v4 or baked Head v4 model and the parameters that drive it.
 *
 * Inputs are copied, so an app can reuse one buffer for each frame. Buffers hold 32-bit floats and
 * must have exactly the length that the matching count asks for.
 */
@Apple({
  language: 'c++',
  implementation: { include: '"HybridGnmRig.hpp"', className: 'HybridGnmRig' },
})
@Android({
  language: 'c++',
  implementation: { include: '"HybridGnmRig.hpp"', className: 'HybridGnmRig' },
})
export declare class GnmRig extends HybridObject {
  /** Reads a `.gnmpack` file on a background thread. */
  static load(data: ArrayBuffer): Promise<GnmRig>;

  /** Number of identity coefficients. Zero if the identity was baked into the file. */
  readonly identityCount: number;
  /** Number of expression coefficients. */
  readonly expressionCount: number;
  /** Joint names, in rotation order. */
  readonly jointNames: string[];

  /** Sets the body and face shape. Bindings made before this become stale: bind the scenes again. */
  setIdentity(coefficients: ArrayBuffer): void;

  /**
   * Commits expression, rotations and translation together, so the renderer never draws half of a
   * frame. Omitted fields keep their last value. Throws without changing anything when a field does
   * not fit the rig.
   * @throws `E_RIG_OWNED` while an {@linkcode AvatarDriver} owns the rig.
   */
  commitFrame(frame: RigFrame): void;
}

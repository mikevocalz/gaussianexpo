import { Android, Apple, type HybridObject } from 'react-native-nitro-modules';

export * from '#nitro/GnmRig';

/**
 * A GNM Body v4 or baked Head v4 model and the parameters that drive it.
 *
 * Every setter copies its input, so an app can reuse one buffer for each frame. Buffers hold
 * 32-bit floats and must have exactly the length that the matching count asks for.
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

  /** Sets the body and face shape. Bind scenes after this, not before. */
  setIdentity(coefficients: ArrayBuffer): void;
  /** Sets the facial expression. */
  setExpression(coefficients: ArrayBuffer): void;
  /** Sets a bone-aligned axis-angle triplet per joint, in radians. */
  setRotations(rotations: ArrayBuffer): void;
  /** Moves the root joint, in metres. */
  setTranslation(x: number, y: number, z: number): void;
}

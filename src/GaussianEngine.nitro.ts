import type { HybridObject } from 'react-native-nitro-modules';

/** Native Gaussian engine contract. Rust owns scene and splat data. */
export interface GaussianEngine extends HybridObject<{
  ios: 'swift';
  android: 'kotlin';
}> {
  /** Returns the stable Rust C ABI version exposed by the native library. */
  getAbiVersion(): number;
  /** Returns the number of splats in a native cloud handle. */
  getSplatCount(handle: number): number;
  /** Creates an empty native cloud and returns its opaque handle. */
  createCloud(): number;
  /** Releases a cloud handle created by createCloud(). */
  destroyCloud(handle: number): void;
}

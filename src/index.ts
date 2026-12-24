import { NitroModules } from 'react-native-nitro-modules';
import type { GaussianEngine } from './GaussianEngine.nitro';

export type { GaussianEngine } from './GaussianEngine.nitro';

/** Creates the native Nitro HybridObject backed by GaussianExpo's Rust core. */
export function createGaussianEngine(): GaussianEngine {
  return NitroModules.createHybridObject<GaussianEngine>('GaussianEngine');
}

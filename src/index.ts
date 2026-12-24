import { requireNativeModule } from 'expo-modules-core';

export type GaussianEngineInfo = {
  name: 'GaussianExpo';
  engine: 'Rust';
  abiVersion: number;
  rendererStatus: 'not-integrated';
  expoSdk: 59;
};

type GaussianExpoNativeModule = {
  getEngineInfo(): GaussianEngineInfo;
};

const nativeModule = requireNativeModule<GaussianExpoNativeModule>('GaussianExpo');

/**
 * Returns native engine metadata. Renderer availability is reported explicitly.
 */
export function getGaussianEngineInfo(): GaussianEngineInfo {
  return nativeModule.getEngineInfo();
}

/** True when the native Expo module is installed in this binary. */
export function isGaussianExpoAvailable(): boolean {
  try {
    return nativeModule.getEngineInfo().engine === 'Rust';
  } catch {
    return false;
  }
}

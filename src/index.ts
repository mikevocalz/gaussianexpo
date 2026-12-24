import { requireNativeModule } from 'expo-modules-core';

export type GaussianEngineInfo = {
  name: 'GaussianExpo';
  engine: 'Rust';
  abiVersion: number;
  rustCoreLinked: boolean;
  rendererStatus: 'not-integrated';
  expoSdk: 59;
};

type GaussianExpoNativeModule = {
  getEngineInfo(): GaussianEngineInfo;
};

const nativeModule = requireNativeModule<GaussianExpoNativeModule>('GaussianExpo');

/** Returns native engine metadata, including explicit Rust-link and renderer status. */
export function getGaussianEngineInfo(): GaussianEngineInfo {
  return nativeModule.getEngineInfo();
}

/** True when the native Expo module is installed in this binary. */
export function isGaussianExpoAvailable(): boolean {
  try {
    return nativeModule.getEngineInfo().name === 'GaussianExpo';
  } catch {
    return false;
  }
}

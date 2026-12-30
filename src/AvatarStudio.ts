import { GaussianScene } from './specs/GaussianScene.nitro';
import { GnmRig } from './specs/GnmRig.nitro';
import { loadPair } from './loadPair';

interface Payload {
  bytes: number;
  sha256: string;
}

/** The host extracts the two files from a trusted v1 bundle and provides its native SHA-256. */
export interface HeadBundleInput {
  manifest: {
    version: number;
    format: string;
    upAxis: string;
    splatCount: number;
    shDegree: number;
    splats: Payload;
    rig: Payload;
    dynamic?: unknown;
    alignment: {
      scale: number;
      rotation: { x: number; y: number; z: number; w: number };
      translation: { x: number; y: number; z: number };
    };
  };
  splats: ArrayBuffer;
  rig: ArrayBuffer;
  splatBudget: number;
  sha256: (data: ArrayBuffer) => Promise<string>;
}

/** Load Studio's baked OpenXR Head. All deformation remains inside Nitro. */
export async function loadHeadAvatar(input: HeadBundleInput) {
  const { manifest: m, splatBudget, sha256 } = input;
  if (m.version !== 1 || m.format !== 'ply' || m.upAxis !== 'y-up' || m.dynamic !== undefined ||
      m.shDegree !== 1 || !Number.isSafeInteger(splatBudget) || splatBudget < 1 ||
      !Number.isSafeInteger(m.splatCount) || m.splatCount < 1 || m.splatCount > splatBudget) {
    throw new Error('Unsupported Studio head or exceeded splat budget');
  }
  async function check(data: ArrayBuffer, ref: Payload) {
    if (data.byteLength !== ref.bytes || !/^[a-f0-9]{64}$/.test(ref.sha256) ||
        await sha256(data) !== ref.sha256) throw new Error('Invalid avatar payload');
  }
  await Promise.all([check(input.splats, m.splats), check(input.rig, m.rig)]);
  return loadPair(
    GaussianScene.load(input.splats, { format: 'ply', upAxis: 'y-up' }),
    GnmRig.load(input.rig),
    async (scene, rig) => {
      if (rig.expressionCount !== 68 || rig.identityCount !== 0 ||
          rig.jointNames.join('/') !== 'neck/head/left_eye/right_eye' ||
          scene.skippedCount !== 0 || scene.splatCount !== m.splatCount || scene.shDegree !== 1) {
        throw new Error('Incompatible Head v4 rig or cloud');
      }
      const binding = await scene.bindToRig(rig, m.alignment);
      return { scene, rig, binding, maxDistance: binding.maxDistanceM };
    },
  );
}

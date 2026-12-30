const CODES = [
  'E_INVALID_ARGUMENT',
  'E_FILE_INVALID',
  'E_RELEASED',
  'E_GPU_LOST',
  'E_INTERNAL',
  'E_BINDING_STALE',
  'E_REGION_UNAVAILABLE',
  'E_MANIFEST_INVALID',
  'E_ASSET_READ',
  'E_HASH_MISMATCH',
  'E_CLOUD_TOO_LARGE',
  'E_PROFILE_UNSUPPORTED',
  'E_RIG_OWNED',
  'E_TIME_REWOUND',
] as const;

/**
 * A stable code that starts every native error message, for example `[E_FILE_INVALID] truncated file`.
 *
 * - `E_INVALID_ARGUMENT`: a value was the wrong length, out of range or not finite.
 * - `E_FILE_INVALID`: a splat or rig file could not be decoded.
 * - `E_RELEASED`: the scene, rig or driver was already released.
 * - `E_GPU_LOST`: the GPU could not be opened, or failed again right after the view recreated it.
 *   The view stays blank until its scene changes.
 * - `E_INTERNAL`: the engine hit a bug. Report the message.
 * - `E_BINDING_STALE`: a newer bind replaced the binding, or the rig's identity changed. Bind again.
 * - `E_REGION_UNAVAILABLE`: the bound rig has no such region.
 * - `E_MANIFEST_INVALID`: the bundle's `manifest.json` is not valid Avatar Bundle v1. The message names the field.
 * - `E_ASSET_READ`: `BundleSource.read` rejected, or delivered a different length than it was asked for.
 * - `E_HASH_MISMATCH`: an asset's SHA-256 differs from the manifest.
 * - `E_CLOUD_TOO_LARGE`: the cloud has more splats than the target or `maxSplatCount` allows.
 * - `E_PROFILE_UNSUPPORTED`: the rig is neither Head v4 nor Body v4.
 * - `E_RIG_OWNED`: an `AvatarDriver` owns the rig. Dispose it before `commitFrame` or another `createDriver`.
 * - `E_TIME_REWOUND`: `DriverInput.timeSeconds` went backwards. Call `reset` after a seek.
 */
export type GaussianErrorCode = (typeof CODES)[number];

const PATTERN = /\[(E_[A-Z_]+)\]/g;

/**
 * Reads the {@link GaussianErrorCode} from an error thrown by GaussianExpo or passed to `onError`.
 *
 * Nitro may put the method name before the native message, so the code is found anywhere in it.
 * When one message wraps another, the first known code wins.
 *
 * @returns The code, or `undefined` if `error` has no message or no known code.
 */
export function getGaussianErrorCode(error: unknown): GaussianErrorCode | undefined {
  if (typeof error !== 'object' || error === null || !('message' in error)) return undefined;
  const { message } = error;
  if (typeof message !== 'string') return undefined;
  for (const [, code] of message.matchAll(PATTERN)) {
    if ((CODES as readonly string[]).includes(code!)) return code as GaussianErrorCode;
  }
  return undefined;
}

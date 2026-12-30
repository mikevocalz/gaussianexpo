import { Android, Apple, type HybridObject } from 'react-native-nitro-modules';
import type { DriverInput } from './types/DriverInput';

export * from '#nitro/AvatarDriver';

/**
 * The one native writer of an avatar's rig, created by {@linkcode Avatar.createDriver}.
 *
 * Precedence per channel: face is tracked, then speech, then neutral; eyes are gaze, then pose;
 * fingers are tracked hand, then pose, then neutral; head, neck and wrists are pose, then neutral.
 * With {@linkcode AvatarDriverOptions.idle} on, idle motion fills in under all of them.
 * Dispose it to give {@linkcode GnmRig.commitFrame} back to the app.
 */
@Apple({ language: 'c++', implementation: { include: '"HybridAvatarDriver.hpp"', className: 'HybridAvatarDriver' } })
@Android({ language: 'c++', implementation: { include: '"HybridAvatarDriver.hpp"', className: 'HybridAvatarDriver' } })
export declare class AvatarDriver extends HybridObject {
  /**
   * Solves and commits one frame natively. Copies the input and returns without waiting for the renderer.
   * @throws `E_TIME_REWOUND` when `timeSeconds` is lower than the previous call's, or
   *   `E_INVALID_ARGUMENT` for an input that does not fit the rig.
   */
  update(input: DriverInput): void;
  /** Returns to neutral and forgets the last time, for example after a seek. */
  reset(): void;
}

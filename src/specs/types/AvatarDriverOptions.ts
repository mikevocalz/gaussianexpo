import type { ExpressionTarget } from './ExpressionTarget';
import type { HandBinding } from './HandBinding';
import type { IdleOptions } from './IdleOptions';
import type { SpeechTrack } from './SpeechTrack';

/** Options for {@linkcode Avatar.createDriver}. Everything is copied once at creation. */
export interface AvatarDriverOptions {
  /** Speech motion for untracked expression channels, sampled at {@linkcode DriverInput.timeSeconds}. */
  speechTrack?: SpeechTrack;
  /** Calibration for tracked hands. Required to use {@linkcode DriverInput.hands} on `body-v4`. */
  handBindings?: HandBinding[];
  /** Named expressions that {@linkcode PoseSample.expressionWeights} blends. */
  expressionTargets?: ExpressionTarget[];
  /**
   * Generates natural motion under tracking and the app's pose. On `head-v4`, blinks and facial
   * idles drive the OpenXR channels directly; on `body-v4`, they drive the
   * {@linkcode AvatarDriverOptions.expressionTargets} named after OpenXR channels, such as
   * `eyes_closed_l`, and are skipped when no such target exists.
   * @default off
   */
  idle?: IdleOptions;
}

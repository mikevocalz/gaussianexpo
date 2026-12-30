import type { ExpressionTarget } from './ExpressionTarget';
import type { HandBinding } from './HandBinding';
import type { SpeechTrack } from './SpeechTrack';

/** Options for {@linkcode Avatar.createDriver}. Everything is copied once at creation. */
export interface AvatarDriverOptions {
  speechTrack?: SpeechTrack;
  /** Calibration for tracked hands. Required to use {@linkcode DriverInput.hands} on `body-v4`. */
  handBindings?: HandBinding[];
  /** Named expressions that {@linkcode PoseSample.expressionWeights} blends. */
  expressionTargets?: ExpressionTarget[];
}

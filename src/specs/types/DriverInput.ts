import type { ConversationState } from './ConversationState';
import type { EyeDirection } from './EyeDirection';
import type { FaceSample } from './FaceSample';
import type { GazeSample } from './GazeSample';
import type { HandsSample } from './HandsSample';
import type { PoseSample } from './PoseSample';

/**
 * Everything the driver knows at one instant. Omitted inputs mean "not tracked now", not
 * "keep the last value".
 * @see {@linkcode AvatarDriver.update}
 */
export interface DriverInput {
  /** Monotonic seconds on the speech clock, from 0 to 604800 (one week). Must not decrease between calls until {@linkcode AvatarDriver.reset}. */
  timeSeconds: number;
  /** Tracked face weights. Tracked channels win over speech and idle motion. */
  face?: FaceSample;
  /** Tracked eyes. A tracked eye wins over the pose and idle motion. */
  gaze?: GazeSample;
  /** Tracked hands. A tracked hand drives the joints bound by {@linkcode AvatarDriverOptions.handBindings}. */
  hands?: HandsSample;
  /** The app's pose for every joint nothing tracks, and weights for the expression targets. */
  pose?: PoseSample;
  /**
   * Shapes idle motion. Ignored unless {@linkcode AvatarDriverOptions.idle} is set.
   * @default `speaking` while the speech track is voiced, otherwise `listening`
   */
  conversation?: ConversationState;
  /**
   * Where idle gaze rests, in avatar-local radians, for example toward the other person in a call.
   * Saccades and gaze breaks move around it, and the head follows partway. Ignored unless
   * {@linkcode AvatarDriverOptions.idle} is set.
   * @default straight ahead
   */
  lookDirection?: EyeDirection;
}

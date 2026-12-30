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
  /** Monotonic seconds on the speech clock. Must increase between calls until {@linkcode AvatarDriver.reset}. */
  timeSeconds: number;
  face?: FaceSample;
  gaze?: GazeSample;
  hands?: HandsSample;
  pose?: PoseSample;
}

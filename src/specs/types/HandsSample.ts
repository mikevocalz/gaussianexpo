import type { HandSample } from './HandSample';

/** Tracked hands for one {@linkcode AvatarDriver.update}. An omitted hand uses the supplied pose, then neutral. */
export interface HandsSample {
  /** The avatar's left hand. */
  left?: HandSample;
  /** The avatar's right hand. */
  right?: HandSample;
}

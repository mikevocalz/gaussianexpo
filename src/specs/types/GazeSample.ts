import type { EyeDirection } from './EyeDirection';

/** Tracked gaze for one {@linkcode AvatarDriver.update}. An omitted eye falls back to the supplied pose. */
export interface GazeSample {
  /** The avatar's left eye. */
  left?: EyeDirection;
  /** The avatar's right eye. */
  right?: EyeDirection;
}

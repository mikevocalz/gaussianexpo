/** A linear RGBA color with components from 0 to 1. */
export interface Color {
  /** Red, from 0 to 1. */
  red: number;
  /** Green, from 0 to 1. */
  green: number;
  /** Blue, from 0 to 1. */
  blue: number;
  /** Opacity, from 0 (transparent) to 1. */
  alpha: number;
}

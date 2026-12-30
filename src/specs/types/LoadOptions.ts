import type { SplatFormat } from './SplatFormat';
import type { UpAxis } from './UpAxis';

/** Options for {@linkcode GaussianScene.load}. */
export interface LoadOptions {
  /** @default detected from the file */
  format?: SplatFormat;
  /** @default `y-down`, which 3DGS trainers write */
  upAxis?: UpAxis;
}

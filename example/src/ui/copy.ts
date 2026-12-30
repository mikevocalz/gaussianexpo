import { getGaussianErrorCode } from 'gaussianexpo';
import { describe } from './messages';

export { HttpError, Shown } from './messages';

/** Logs `error` for developers and returns the sentence to show instead. */
export function explain(error: unknown, fallback: string): string {
  console.warn(error);
  return describe(error, fallback, getGaussianErrorCode);
}

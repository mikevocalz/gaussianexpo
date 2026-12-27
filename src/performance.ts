import type { GnmRig } from './specs/GnmRig.nitro';

/** Native Forge PersonaPerformance or another calibrated timeline, in rig order. */
export interface ExpressionTimeline {
  sample(seconds: number): readonly number[];
}

function fill(target: Float32Array, source: readonly number[]) {
  if (target.length !== source.length) throw new RangeError('Wrong rig channel count');
  for (let i = 0; i < target.length; i++) {
    target[i] = source[i]!;
    if (!Number.isFinite(target[i])) throw new RangeError('Invalid rig channel');
  }
}

/** Supply tracking and audio on the same monotonic clock. Call reset on a seek. */
export function createPersonaDriver(
  rig: Pick<GnmRig, 'expressionCount' | 'jointNames' | 'setExpression' | 'setRotations'>,
  audio?: ExpressionTimeline,
) {
  const expression = new Float32Array(rig.expressionCount);
  const rotation = new Float32Array(rig.jointNames.length * 3);
  let last = -Infinity;
  return {
    frame(seconds: number, tracked?: readonly number[], rotations?: readonly number[]) {
      if (!Number.isFinite(seconds) || seconds < 0 || seconds <= last) return false;
      const weights = tracked ?? audio?.sample(seconds);
      if (weights) fill(expression, weights);
      if (rotations) fill(rotation, rotations);
      if (weights) rig.setExpression(expression.buffer);
      if (rotations) rig.setRotations(rotation.buffer);
      last = seconds;
      return true;
    },
    reset() {
      last = -Infinity;
      rig.setExpression(expression.fill(0).buffer);
      rig.setRotations(rotation.fill(0).buffer);
    },
  };
}

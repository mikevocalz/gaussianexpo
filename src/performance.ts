import type { GnmRig } from './specs/GnmRig.nitro';

/** Calibrated timeline, in rig order. */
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
  rig: Pick<GnmRig, 'expressionCount' | 'jointNames' | 'commitFrame'>,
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
      if (weights || rotations) {
        rig.commitFrame({
          expression: weights ? expression.buffer : undefined,
          rotations: rotations ? rotation.buffer : undefined,
        });
      }
      last = seconds;
      return true;
    },
    reset() {
      last = -Infinity;
      rig.commitFrame({ expression: expression.fill(0).buffer, rotations: rotation.fill(0).buffer });
    },
  };
}

/** Expression channels of each supported rig (D8). */
const PROFILES: Readonly<Record<number, string>> = { 68: 'Head v4', 383: 'Body v4' };

/** Load a 30 Hz little-endian performance once, with one float per rig expression channel per frame.
 * Drive with the audio clock. Head pose and gaze stay with the tracker. Reset on interruption or
 * tracking takeover.
 */
export function createHeadSpeechPlayer(
  rig: Pick<GnmRig, 'expressionCount' | 'commitFrame'>,
  track: ArrayBuffer,
) {
  const channels = rig.expressionCount;
  const profile = PROFILES[channels];
  if (!profile) throw new RangeError(`Unsupported rig: expression count ${channels}`);
  const stride = channels * 4;
  if (!track.byteLength || track.byteLength % stride) {
    throw new RangeError(`Expected complete ${channels}-channel ${profile} frames`);
  }
  const frames = track.byteLength / stride;
  const view = new DataView(track);
  const buffers = Array.from({ length: frames }, (_, i) => {
    const row = new Float32Array(channels);
    for (let j = 0; j < channels; j++) {
      const value = view.getFloat32(i * stride + j * 4, true);
      if (!Number.isFinite(value) || value < 0 || value > 1) {
        throw new RangeError('Invalid expression weight');
      }
      row[j] = value;
    }
    return row.buffer;
  });
  const neutral = new ArrayBuffer(stride);
  let last = -1;
  return {
    frames,
    frame(seconds: number) {
      if (!Number.isFinite(seconds) || seconds < 0) throw new RangeError('Invalid audio time');
      const index = Math.min(frames, Math.floor(seconds * 30 + 1e-9));
      if (index === last) return false;
      rig.commitFrame({ expression: buffers[index] ?? neutral });
      last = index;
      return true;
    },
    reset() {
      rig.commitFrame({ expression: neutral });
      last = -1;
    },
  };
}

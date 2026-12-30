/** The expression-only portion of a GNM rig. No identity or pose setters are used. */
export interface ExpressionRig {
  readonly expressionCount: number;
  /** Copies one buffer of model-ordered float32 coefficients from `frame.expression`. */
  commitFrame(frame: { expression: ArrayBuffer }): void;
}

/**
 * A neutral-relative profile calibrated for one GNM model/basis.
 * Each named target is a signed delta in that model's expression order.
 */
export interface ExpressionProfile<Control extends string> {
  readonly neutral?: ArrayLike<number>;
  readonly targets: Readonly<Record<Control, ArrayLike<number>>>;
}

export interface ExpressionController<Control extends string> {
  /** Apply absolute weights in [0, 1]. Omitted channels go back to zero. */
  apply(weights: Readonly<Partial<Record<Control, number>>>): void;
  /** Restore the calibrated neutral expression, without touching identity or pose. */
  reset(): void;
}

const FLOAT32_MAX = 3.4028234663852886e38;

/**
 * Compile named, artist-calibrated expression targets against an existing rig.
 * Call once per rig/profile, then drive it with normalized tracking weights.
 * The native rig adds the expression to its cached neutral identity mesh.
 */
export function createExpressionController<Control extends string>(
  rig: ExpressionRig,
  profile: ExpressionProfile<Control>,
): ExpressionController<Control> {
  const size = rig.expressionCount;
  if (!Number.isSafeInteger(size) || size <= 0) {
    throw new RangeError('Expression rig must have a positive coefficient count.');
  }
  const read = (values: ArrayLike<number>, name: string): Float64Array => {
    if (values.length !== size) throw new RangeError(`${name} needs ${size} expression coefficients.`);
    const copy = new Float64Array(size);
    for (let i = 0; i < size; i++) {
      const v = values[i];
      if (typeof v !== 'number' || !Number.isFinite(v) || Math.abs(v) > FLOAT32_MAX) {
        throw new RangeError(`${name} has an invalid coefficient at ${i}.`);
      }
      copy[i] = v;
    }
    return copy;
  };

  const neutral = profile.neutral === undefined ? new Float64Array(size) : read(profile.neutral, 'Neutral');
  const targets = new Map<string, ReadonlyArray<readonly [number, number]>>();
  // Exact blend endpoints in each coefficient bound any legal simultaneous activation.
  const minimum = neutral.slice();
  const maximum = neutral.slice();
  for (const name of Object.keys(profile.targets)) {
    const target = read(profile.targets[name as Control], name);
    const entries: Array<readonly [number, number]> = [];
    for (let i = 0; i < size; i++) {
      const v = target[i]!;
      if (v === 0) continue;
      minimum[i] = minimum[i]! + Math.min(0, v);
      maximum[i] = maximum[i]! + Math.max(0, v);
      if (minimum[i]! < -FLOAT32_MAX || maximum[i]! > FLOAT32_MAX) {
        throw new RangeError(`Combined targets exceed the float32 range at coefficient ${i}.`);
      }
      entries.push([i, v]);
    }
    targets.set(name, entries);
  }
  if (targets.size === 0) throw new RangeError('At least one expression target is required.');

  const blend = new Float64Array(size);
  const output = new Float32Array(size);
  const send = (coefficients: Float64Array) => {
    output.set(coefficients);
    rig.commitFrame({ expression: output.buffer });
  };
  return {
    apply(weights) {
      blend.set(neutral);
      for (const name of Object.keys(weights)) {
        const target = targets.get(name);
        if (!target) throw new RangeError(`Unknown expression control: ${name}.`);
        const value = weights[name as Control];
        if (typeof value !== 'number' || !Number.isFinite(value) || value < 0 || value > 1) {
          throw new RangeError(`${name} must be a finite weight in [0, 1].`);
        }
        if (value !== 0) for (const [i, delta] of target) blend[i] = blend[i]! + value * delta;
      }
      send(blend);
    },
    reset() {
      send(neutral);
    },
  };
}

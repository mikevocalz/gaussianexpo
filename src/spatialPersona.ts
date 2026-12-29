import { createBodyV4GazeWriter, type EyeDirection } from './gaze';
import { createPersonaDriver, type ExpressionTimeline } from './performance';

type Q = readonly [number, number, number, number];
type Hand = Partial<Record<string, { orientation?: Q }>>;
export interface AvatarBinding {
  joint: string;
  side: 'left' | 'right';
  source: string;
  parent: string;
  /** Neutral inverse-parent times child, and GNM bone axes in neutral child space. */
  rest: Q;
  basis: Q;
}
export interface SpatialFrame {
  seconds: number;
  left?: Hand | null;
  right?: Hand | null;
  gaze?: { left?: EyeDirection; right?: EyeDirection };
  /** Calibrated GNM channels. Undefined entries retain the speech sample. */
  face?: readonly (number | undefined)[];
  /** Optional rig-local axis-angle pose including head and wrists. */
  pose?: readonly number[];
}

function unit([x,y,z,w]: Q): Q {
  const n = Math.hypot(x,y,z,w);
  if (!Number.isFinite(n) || n < 1e-8) throw new RangeError('Invalid joint quaternion');
  return [x/n,y/n,z/n,w/n];
}
function inverse([x,y,z,w]: Q): Q { return [-x,-y,-z,w]; }
function mul([x,y,z,w]: Q, [a,b,c,d]: Q): Q {
  return [w*a+x*d+y*c-z*b, w*b-x*c+y*d+z*a, w*c+x*b-y*a+z*d, w*d-x*a-y*b-z*c];
}

/** Compose a single pose per audio timestamp. Bindings come from the model's calibration. */
export function createSpatialPersonaDriver(
  rig: Parameters<typeof createPersonaDriver>[0],
  bindings: readonly AvatarBinding[],
  speech?: ExpressionTimeline,
) {
  const driver = createPersonaDriver(rig);
  const gaze = createBodyV4GazeWriter(rig.jointNames);
  const pose = new Array<number>(rig.jointNames.length * 3).fill(0);
  const face = new Array<number>(rig.expressionCount).fill(0);
  const used = new Set(['left_eye', 'right_eye']);
  const mapped = bindings.map(b => {
    const index = rig.jointNames.indexOf(b.joint);
    if (index < 0 || used.has(b.joint) || b.source === b.parent) {
      throw new RangeError('Invalid hand binding: ' + b.joint);
    }
    used.add(b.joint);
    return { ...b, offset: 3*index, restInv: inverse(unit(b.rest)), basis: unit(b.basis) };
  });
  let last = -Infinity;
  return {
    frame(f: SpatialFrame) {
      if (!Number.isFinite(f.seconds) || f.seconds < 0 || f.seconds <= last) return false;
      if (f.pose && f.pose.length !== pose.length) throw new RangeError('Wrong pose length');
      if (f.face && f.face.length !== face.length) throw new RangeError('Wrong face length');
      for (let i=0; i<pose.length; i++) pose[i] = f.pose?.[i] ?? 0;
      for (const b of mapped) {
        const hand = f[b.side];
        const p = hand?.[b.parent]?.orientation;
        const c = hand?.[b.source]?.orientation;
        if (!p || !c) continue;
        const local = mul(inverse(unit(p)), unit(c));
        const delta = mul(b.restInv, local);
        const [x,y,z,w] = mul(mul(inverse(b.basis), delta), b.basis);
        const n = Math.hypot(x,y,z);
        const k = n < 1e-9 ? 0 : (w < 0 ? -2 : 2) * Math.atan2(n, Math.abs(w)) / n;
        pose[b.offset] = x*k;
        pose[b.offset+1] = y*k;
        pose[b.offset+2] = z*k;
      }
      if (f.gaze) gaze(pose, f.gaze.left, f.gaze.right, true);
      const sample = speech?.sample(f.seconds);
      if (sample && sample.length !== face.length) throw new RangeError('Wrong speech length');
      for (let i=0; i<face.length; i++) face[i] = f.face?.[i] ?? sample?.[i] ?? 0;
      if (!driver.frame(f.seconds, face, pose)) return false;
      last = f.seconds;
      return true;
    },
    reset() { driver.reset(); last = -Infinity; },
  };
}

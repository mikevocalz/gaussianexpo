import { orDispose, release } from "./orDispose";
import { RAISED_HANDS } from "./persona";
import { GaussianScene, GnmRig } from 'gaussianexpo';
import { create } from 'zustand';
import { explain, HttpError, Shown } from './ui/copy';

export const origin = process.env.EXPO_PUBLIC_PERSONA_ORIGIN?.replace(/\/$/, '');
export const configured = !!origin && /^https:\/\/[a-z0-9.-]+(:\d+)?$/i.test(origin);
const idPattern = /^[a-f0-9]{32}$/;
let generation = 0;
let active: AbortController | undefined;

async function request(path: string, signal: AbortSignal, method = 'GET') {
  const token = useCompanion.getState().token;
  if (!configured || !token) throw new Shown('Enter your receiver key.');
  const response = await fetch(origin + '/personas' + path, {
    method, signal, redirect: 'error', headers: { Authorization: 'Bearer ' + token },
  });
  if (!response.ok) throw new HttpError(response.status);
  return response;
}

async function download(id: string, signal: AbortSignal) {
  if (!idPattern.test(id)) throw new Error('Invalid persona ID');
  const get = (file: string) => request('/' + id + file, signal);
  const info = await (await get('')).json();
  if (info.model !== 'gnm-body-v4.0' || info.state !== 'saved' || !Array.isArray(info.steps) || info.steps.length < 3 ||
      info.steps.length > 15 || !info.steps.every((s: unknown) => typeof s === 'string')) {
    throw new Error('Expected a saved persona');
  }
  const binary = async (path: string) => {
    const response = await get(path);
    const length = Number(response.headers.get('content-length'));
    if (!(length > 0 && length <= 64 * 1024 * 1024)) throw new Error('Invalid asset size');
    const data = await response.arrayBuffer();
    if (data.byteLength !== length) throw new Error('Incomplete download');
    return data;
  };
  const frames: unknown = await (await get('/expressions.json')).json();
  if (!Array.isArray(frames) || frames.length !== info.steps.length ||
      frames.some(f => !Array.isArray(f) || f.length !== 383 || !f.every(Number.isFinite))) {
    throw new Error('Invalid expression data');
  }
  const cloud = await binary('/persona.splat');
  if (cloud.byteLength % 32) throw new Error('Incomplete splat record');
  const bytes = new Uint8Array(cloud);
  const { brightness, warmth, touchUp } = info.appearance;
  // Non-destructive colour grade. Keep the receiver's original splats intact.
  const gain = 1 + brightness * 0.35;
  const clamp = (x: number) => Math.min(255, Math.max(0, Math.round(x)));
  for (let p = 24; p < bytes.length; p += 32) {
    for (let c = 0; c < 3; c++) {
      const value = bytes[p + c]!;
      const lift = touchUp ? 0.08 * (155 - value) : 0;
      bytes[p + c] = clamp((value + lift) * gain + (1 - c) * warmth * 24);
    }
  }
  const scene = await GaussianScene.load(cloud, { format: 'splat', upAxis: 'y-up' });
  const rig = await orDispose([scene], async () => GnmRig.load(await binary('/persona.gnmpack')));
  const binding = await orDispose([scene, rig], async () => {
    if (rig.expressionCount !== 383 || rig.jointNames.length !== 64 || rig.jointNames[5] !== 'head' || scene.skippedCount) {
      throw new Error('Incompatible capture rig');
    }
    const binding = await scene.bindToRig(rig);
    if (binding.maxDistanceM > 0.005) throw new Error('Misaligned capture');
    binding.setRegionOpacity('left-hand', 0);
    binding.setRegionOpacity('right-hand', 0);
    return binding;
  });
  return { id, scene, rig, binding, steps: info.steps as string[], frames: frames as number[][] };
}

type Loaded = Awaited<ReturnType<typeof download>>;
interface State {
  token: string;
  importing?: boolean;
  ids?: string[];
  message: string;
  busy: boolean;
  selected?: Loaded;
  confirming?: string;
  index: number;
}

const initial: State = { token: '', message: '', busy: false, index: 0 };
export const useCompanion = create<State>(() => initial);

export function disconnect() {
  generation++;
  active?.abort();
  const { selected } = useCompanion.getState();
  useCompanion.setState(initial, true);
  release(selected);
}

export async function connect(id?: string, remove = false) {
  const serial = ++generation;
  active?.abort();
  active = new AbortController();
  const { signal } = active;
  const timer = setTimeout(() => { if (serial === generation) active?.abort(); }, 120000);
  useCompanion.setState({ busy: true, message: id && !remove ? 'Opening persona…' : remove ? 'Deleting…' : 'Connecting…', confirming: undefined });
  try {
    if (id && !idPattern.test(id)) throw new Error('Invalid ID');
    if (id && !remove) {
      const selected = await download(id, signal);
      if (serial !== generation) {
        release(selected);
      } else {
        const old = useCompanion.getState().selected;
        useCompanion.setState({ selected, index: 0, message: '' });
        release(old);
      }
    } else {
      if (id) await request('/' + id, signal, 'DELETE');
      const { ids } = await (await request('', signal)).json();
      if (!Array.isArray(ids) || !ids.every(s => typeof s === 'string' && idPattern.test(s))) {
        throw new Error('Invalid persona list');
      }
      if (serial === generation) useCompanion.setState({ ids, message: ids.length ? '' : 'No saved personas yet.' });
    }
  } catch (e) {
    const fallback = id && !remove ? "This persona couldn't be opened. Create it again."
      : remove ? "Couldn't delete this persona. Try again." : "Couldn't connect. Check your key and try again.";
    if (serial === generation) useCompanion.setState({ message: explain(e, fallback) });
  } finally {
    clearTimeout(timer);
    if (serial === generation) useCompanion.setState({ busy: false });
  }
}

export function play(persona: Loaded, index: number) {
  const expression = Float32Array.from(persona.frames[index]!);
  const joints = persona.rig.jointNames;
  const rotations = new Float32Array(joints.length * 3);
  const eyes = ['left_eye', 'right_eye'].map(name => 3 * joints.indexOf(name));
  const fingers: number[] = [];
  joints.forEach((name, i) => {
    const pose = RAISED_HANDS[name];
    if (pose) rotations.set(pose, 3*i);
    if (/_hand_(index|middle|ring|pinky)_[1-3]$/.test(name)) fingers.push(3*i);
  });
  let handle = 0;
  const draw = (time: number) => {
    // The store disposes an avatar as soon as it stops holding it, before React cancels this frame.
    if (useCompanion.getState().selected !== persona) return;
    const t = time / 1000;
    rotations[5*3+2] = Math.sin(t * .8) * .25;
    const yaw = Math.sin(t * 1.7) * .16;
    const pitch = Math.sin(t * 1.1) * .06;
    eyes.forEach((offset, side) => rotations.set([-pitch, side ? yaw * .93 : yaw, 0], offset));
    for (const offset of fingers) rotations[offset] = -.22 - .18 * Math.sin(t * 2);
    persona.rig.commitFrame({ expression: expression.buffer, rotations: rotations.buffer });
    handle = requestAnimationFrame(draw);
  };
  handle = requestAnimationFrame(draw);
  return () => cancelAnimationFrame(handle);
}

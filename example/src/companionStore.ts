import { createPersonaDriver, GaussianScene, GnmRig } from 'gaussianexpo';
import { create } from 'zustand';

const origin = process.env.EXPO_PUBLIC_PERSONA_ORIGIN?.replace(/\/$/, '');
export const configured = !!origin && /^https:\/\/[a-z0-9.-]+(:\d+)?$/i.test(origin);
const idPattern = /^[a-f0-9]{32}$/;
let generation = 0;
let active: AbortController | undefined;

async function request(path: string, signal: AbortSignal, method = 'GET') {
  const token = useCompanion.getState().token;
  if (!configured || !token) throw new Error('Enter the receiver key');
  const response = await fetch(origin + '/personas' + path, {
    method, signal, redirect: 'error', headers: { Authorization: 'Bearer ' + token },
  });
  if (!response.ok) throw new Error('Receiver returned ' + response.status);
  return response;
}

async function download(id: string, signal: AbortSignal) {
  if (!idPattern.test(id)) throw new Error('Invalid persona ID');
  const get = (file: string) => request('/' + id + file, signal);
  const info = await (await get('')).json();
  if (info.state !== 'saved' || !Array.isArray(info.steps) || info.steps.length < 3 ||
      info.steps.length > 7 || !info.steps.every((s: unknown) => typeof s === 'string')) {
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
  const rig = await GnmRig.load(await binary('/persona.gnmpack'));
  if (rig.expressionCount !== 383 || rig.jointNames.join() !== 'head' || scene.skippedCount) {
    throw new Error('Incompatible capture rig');
  }
  if ((await scene.bindToRig(rig)) > 0.005) throw new Error('Misaligned capture');
  return { id, scene, rig, steps: info.steps as string[], frames: frames as number[][] };
}

type Loaded = Awaited<ReturnType<typeof download>>;
interface State {
  token: string;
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
  useCompanion.setState(initial, true);
}

export async function connect(id?: string, remove = false) {
  const serial = ++generation;
  active?.abort();
  active = new AbortController();
  const { signal } = active;
  const timer = setTimeout(() => { if (serial === generation) active?.abort(); }, 120000);
  useCompanion.setState({ busy: true, message: id && !remove ? 'Loading 3D capture…' : 'Connecting…', confirming: undefined });
  try {
    if (id && !idPattern.test(id)) throw new Error('Invalid ID');
    if (id && !remove) {
      const selected = await download(id, signal);
      if (serial === generation) useCompanion.setState({ selected, index: 0, message: '' });
    } else {
      if (id) await request('/' + id, signal, 'DELETE');
      const { ids } = await (await request('', signal)).json();
      if (!Array.isArray(ids) || !ids.every(s => typeof s === 'string' && idPattern.test(s))) {
        throw new Error('Invalid persona list');
      }
      if (serial === generation) useCompanion.setState({ ids, message: ids.length ? '' : 'No saved captures yet' });
    }
  } catch (e) {
    if (serial === generation) useCompanion.setState({ message: String(e) });
  } finally {
    clearTimeout(timer);
    if (serial === generation) useCompanion.setState({ busy: false });
  }
}

export function play(persona: Loaded, index: number) {
  const driver = createPersonaDriver(persona.rig);
  const frame = persona.frames[index]!;
  let handle = 0;
  const draw = (time: number) => {
    driver.frame(time / 1000, frame, [0, Math.sin(time / 1600) * 0.34, 0]);
    handle = requestAnimationFrame(draw);
  };
  handle = requestAnimationFrame(draw);
  return () => cancelAnimationFrame(handle);
}

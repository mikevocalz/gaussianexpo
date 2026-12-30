import { create } from 'zustand';
import { fetch as send } from 'expo/fetch';
import { sha256 } from '@noble/hashes/sha2.js';
import { bytesToHex } from '@noble/hashes/utils.js';
import { loadHeadAvatar } from 'gaussianexpo';
import { approved, endpoint, review } from './review';

type Preview = Awaited<ReturnType<typeof loadHeadAvatar>> & { track: Float32Array };
type Fields = {
  url: string;
  token: string;
  busy: string;
  error: string;
  phase: 'setup' | 'preview' | 'saved';
  ready: boolean;
  checks: boolean[];
  preview?: Preview;
};
const initial = (): Fields => ({
  url: '',
  token: '',
  busy: '',
  error: '',
  phase: 'setup',

  ready: false,
  checks: review.map(() => false),
});
export const useSession = create<Fields>(() => initial());
export const set = useSession.setState;
const get = useSession.getState;
/** Replaces the store's state, then disposes the preview it held, so no render reads a disposed scene. */
function replace(next: Partial<Fields>): void;
function replace(next: Fields, whole: true): void;
function replace(next: Partial<Fields>, whole?: true) {
  const old = get().preview;
  if (whole) set(next as Fields, true);
  else set(next);
  if (old && old !== get().preview) {
    old.scene.dispose();
    old.rig.dispose();
  }
}
export function exit() {
  replace(initial(), true);
}
async function request(path: string, method = 'GET') {
  const { url, token } = get();
  const res = await send(endpoint(url) + path, {
    method,

    redirect: 'error',
    headers: { Authorization: 'Bearer ' + token },
  });
  if (!res.ok)
    throw Error(
      'Studio request failed (' + res.status + '). Check pairing, file size and server status.',
    );
  return res;
}
async function perform(task: () => Promise<void>) {
  if (get().busy) return;
  set({ error: '', busy: 'Connecting…' });
  try {
    await task();
  } catch (e) {
    set({ error: e instanceof Error ? e.message : 'Try again.' });
  } finally {
    set({ busy: '' });
  }
}
export function build() {
  return perform(async () => {
    const result = await (await request('/status')).json();
    if (result.stage !== 'review')
      throw Error('Studio could not reconstruct this capture. Check model files and retry.');
    set({ busy: 'Verifying the avatar…' });
    const manifest = await (await request('/manifest.json')).json();
    const read = async (path: string) => (await request(path)).arrayBuffer();
    const head = await loadHeadAvatar({
      manifest,
      splats: await read('/splats.ply'),
      rig: await read('/rig.gnmpack'),
      splatBudget: 150000,
      sha256: async (bytes) => bytesToHex(sha256(new Uint8Array(bytes))),
    });
    const track = new Float32Array(await read('/motion.f32'));
    if (track.length !== 600 * 68 || !track.every((v) => v >= 0 && v <= 1)) {
      head.scene.dispose();
      head.rig.dispose();
      throw Error('Invalid motion track');
    }
    replace({
      phase: 'preview',
      preview: { ...head, track },
      ready: false,
      checks: review.map(() => false),
    });
  });
}
export function approve() {
  if (!approved(get().checks, get().ready) || !get().preview) return;
  return perform(async () => {
    await request('/approve', 'POST');

    replace({ ...initial(), phase: 'saved' }, true);
  });
}
export function discard() {
  return perform(async () => {
    await request('/session', 'DELETE');
    exit();
  });
}

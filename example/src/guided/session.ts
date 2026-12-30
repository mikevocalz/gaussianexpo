import { create } from 'zustand';
import { fetch as send } from 'expo/fetch';
import { Avatar } from 'gaussianexpo';
import { approved, endpoint, review } from './review';

type Preview = { avatar: Avatar; track: Float32Array };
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
  if (old && old !== get().preview) old.avatar.dispose();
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
    const manifest = await (await request('/manifest.json')).text();
    const read = async (path: string) => (await request('/' + path)).arrayBuffer();
    const avatar = await Avatar.load({ manifest, read }, { target: 'standalone', maxSplatCount: 150000 });
    const track = await read('motion.f32')
      .then((bytes) => new Float32Array(bytes))
      .catch((error: unknown) => {
        avatar.dispose();
        throw error;
      });
    if (avatar.profile !== 'head-v4' || track.length !== 600 * 68 || !track.every((v) => v >= 0 && v <= 1)) {
      avatar.dispose();
      throw Error('Studio returned something other than a Head v4 avatar with its motion track');
    }
    replace({
      phase: 'preview',
      preview: { avatar, track },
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

import { create } from 'zustand';
import { File } from 'expo-file-system';
import { fetch as send } from 'expo/fetch';
import { endpoint, nextSlot, slots } from './protocol';
import { Guide } from './voice';

type Fields = {
  url: string;
  token: string;
  voice: boolean;
  guide?: Guide;
  step: number;
  busy: string;
  error: string;
  phase: 'setup' | 'camera' | 'inspect' | 'preview' | 'saved';
  files: Record<string, string>;
  failures: Record<string, string>;
};
const initial = (): Fields => ({
  url: '',
  token: '',
  voice: true,
  step: 0,
  busy: '',
  error: '',
  phase: 'setup',
  files: {},
  failures: {},
});
export const useSession = create<Fields>(() => initial());
export const set = useSession.setState;
const get = useSession.getState;
const uploaded = new Map<string, string>();
const temporary = new Set<string>();
function cleanup() {
  uploaded.clear();
  for (const uri of temporary) {
    try {
      new File(uri).delete();
      temporary.delete(uri);
    } catch {
      /* OS cache */
    }
  }
  get().guide?.close();
}
export function exit() {
  cleanup();
  set(initial(), true);
}
export function choose(uri: string, owned = false) {
  const { step, files, failures } = get();
  const id = slots[step]!;
  if (owned) temporary.add(uri);
  uploaded.delete(id);
  const updated = { ...files, [id]: uri };
  const remaining = { ...failures };
  delete remaining[id];
  const next = nextSlot(updated);
  set({
    files: updated,
    failures: remaining,
    step: next < 0 ? step : next,
    phase: next < 0 ? 'inspect' : 'camera',
    error: '',
  });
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
export function connect() {
  return perform(async () => {
    if (get().token.length < 32) throw Error('Enter the private Studio token.');
    const status = await (await request('/status')).json();
    if (status.stage !== 'capture') throw Error('Start a fresh private Studio session.');
    let guide: Guide | undefined;
    if (get().voice) {
      set({ busy: 'Preparing spoken directions…' });
      guide = new Guide();
      try {
        await guide.prepare(request);
      } catch {
        guide.close();
        throw Error('Voice unavailable. Check audio or turn off spoken directions.');
      }
    }
    set({ phase: 'camera', guide });
  });
}
export function build() {
  return perform(async () => {
    if (nextSlot(get().files) !== -1) throw Error('Complete all nine items first.');
    let result = await (await request('/status')).json();
    if (['capture', 'retake', 'failed'].includes(result.stage)) {
      for (const id of slots) {
        set({ busy: 'Sending ' + id + '…' });
        const f = new File(get().files[id]!);
        if (!f.exists || !f.size || f.size > (id === 'video' ? 512 : 24) * 1024 * 1024)
          throw Error('Replace ' + id + ' with a smaller local file.');
        if (result.stage === 'retake' && uploaded.get(id) === f.uri) continue;
        const sent = await f.upload(endpoint(get().url) + '/media/' + id, {
          httpMethod: 'PUT',
          headers: { Authorization: 'Bearer ' + get().token },
        });
        if (sent.status !== 200) throw Error('Upload failed for ' + id + '. Retry from review.');
        uploaded.set(id, f.uri);
      }
      result = await (await request('/build', 'POST')).json();
    }
    while (['checking', 'fitting'].includes(result.stage)) {
      set({
        busy:
          result.stage === 'checking' ? 'Checking photos and facial motion…' : 'Fitting your avatar…',
      });
      await new Promise((r) => setTimeout(r, 2000));
      result = await (await request('/status')).json();
    }
    if (result.stage === 'retake') {
      const files = { ...get().files };
      for (const id of Object.keys(result.failures)) delete files[id];
      set({ phase: 'camera', step: nextSlot(files), files, failures: result.failures });
      return;
    }
    if (result.stage !== 'review')
      throw Error('Studio could not reconstruct this capture. Check model files and retry.');
    set({ phase: 'preview' });
  });
}
export function refresh() {
  return perform(async () => {
    const status = await (await request('/status')).json();
    if (status.stage === 'saved') {
      cleanup();
      set({ ...initial(), phase: 'saved' }, true);
    } else if (status.stage === 'capture') {
      uploaded.clear();
      set({ phase: 'inspect' });
    } else set({ error: 'Open Avatar Studio in GaussianExpo to review your avatar first.' });
  });
}
export function discard(retry = false) {
  return perform(async () => {
    await request('/session', 'DELETE');
    uploaded.clear();
    if (retry) set({ phase: 'inspect' });
    else exit();
  });
}

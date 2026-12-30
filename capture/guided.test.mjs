import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { cueAt, cues, endpoint, nextSlot, photos, slots } from './src/guided/protocol.ts';

test('Eight photos and a video are mandatory. Retake only the failed view', () => {
  assert.equal(photos.length, 8);
  assert.equal(new Set(slots).size, 9);
  const files = Object.fromEntries(slots.map((id) => [id, id]));
  assert.equal(nextSlot(files), -1);
  for (const id of slots) {
    const missing = { ...files };
    delete missing[id];
    assert.equal(slots[nextSlot(missing)], id);
  }
});
test('Twelve timed cues and both stereo directions', () => {
  assert.equal(cues.length, 12);
  for (let i = 0; i < 12; i++) {
    assert.equal(cueAt(i * 5000), i);
    assert.equal(cueAt(i * 5000 + 4999), i);
  }
  assert.deepEqual(
    cues.slice(1, 3).map((c) => c[2]),
    [-1, 1],
  );
});
import { approved, review } from '../example/src/guided/review.ts';
test('No approval before a rendered frame and all visual checks', () => {
  const ok = review.map(() => true);
  assert.equal(approved(ok, true), true);
  assert.equal(approved(ok, false), false);
  assert.equal(approved([], true), false);
  assert.equal(approved([false, ...ok.slice(1)], true), false);
});
test('Pair only with an explicit HTTPS origin', () => {
  assert.equal(endpoint('https://studio.test:8443/'), 'https://studio.test:8443');
  for (const url of [
    'http://studio.test',
    'https://a@b',
    'https://a/token',
    'https://a?x',
    'file:///a',
  ])
    assert.throws(() => endpoint(url));
});
test('Nitro runtime, core, and generator share a single v1 pin', () => {
  const root = JSON.parse(readFileSync(new URL('../package.json', import.meta.url)));
  const app = JSON.parse(readFileSync(new URL('../example/package.json', import.meta.url)));
  const pin = root.devDependencies.nitrogen;
  assert.match(pin, /^1\./);
  for (const key of ['react-native-nitro-modules', 'nitro-core']) {
    for (const deps of [root.peerDependencies, root.devDependencies, app.dependencies])
      assert.equal(deps[key], pin);
  }
  for (const path of ['../package-lock.json', '../example/package-lock.json']) {
    const lock = JSON.parse(readFileSync(new URL(path, import.meta.url)));
    for (const [k, v] of Object.entries(lock.packages))
      if (/node_modules\/(nitrogen|nitro-core|react-native-nitro-modules)$/.test(k))
        assert.equal(v.version, pin);
  }
});

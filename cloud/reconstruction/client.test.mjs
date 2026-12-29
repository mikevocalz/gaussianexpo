import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fetchApprovedAvatar } from '../../src/ApprovedAvatar.ts';

const ref = { bytes: 3, sha256: 'a'.repeat(64) };
const manifest = { version: 1, format: 'ply', upAxis: 'y-up', shDegree: 1, splatCount: 150000,
  rig: ref, splats: ref, provenance: 'é' };
const json = () => new TextEncoder().encode(JSON.stringify(manifest)).buffer;
test('check device budget before reading payloads', async () => {
  const read = async name => { assert.equal(name, 'manifest.json'); return json(); };
  await assert.rejects(fetchApprovedAvatar(read, 100, null), /budget/);
});
test('only request bounded bundle assets and reject incomplete reads', async () => {
  const seen = [];
  const read = async (name, max) => {
    seen.push([name, max]);
    return name === 'manifest.json' ? json() : new ArrayBuffer(max);
  };
  const bundle = await fetchApprovedAvatar(read, 150000, null);
  assert.equal(bundle.manifest.provenance, 'é');
  assert.deepEqual(seen, [['manifest.json',65536],['splats.ply',3],['rig.gnmpack',3]]);
  await assert.rejects(fetchApprovedAvatar(async name =>
    name === 'manifest.json' ? json() : new ArrayBuffer(1), 150000, null), /size/);
});

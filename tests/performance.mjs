import assert from 'node:assert/strict';
import test from 'node:test';
import { createHeadSpeechPlayer, createPersonaDriver } from '../src/performance.ts';

test('camera weights take precedence over calibrated audio, stale frames are ignored', () => {
  const records = [];
  const record = buffer => records.push([...new Float32Array(buffer)]);
  const driver = createPersonaDriver({
    expressionCount: 2, jointNames: ['head'], setExpression: record, setRotations: record,
  }, { sample: seconds => [seconds, 0] });
  assert.equal(driver.frame(1, undefined, [0, 1, 0]), true);
  assert.equal(driver.frame(2, [0, 1]), true);
  assert.equal(driver.frame(1), false);
  assert.equal(driver.frame(NaN), false);
  assert.throws(() => driver.frame(3, [1, 1], [0, Infinity, 1]));
  assert.throws(() => driver.frame(3, [1]));
  assert.deepEqual(records, [[1, 0], [0, 1, 0], [0, 1]]);
  driver.reset();
  assert.equal(driver.frame(0), true);
  assert.deepEqual(records.slice(-3), [[0, 0], [0, 0, 0], [0, 0]]);
});

test('Head playback uses separate Nitro buffers, seeks and releases the face', () => {
  const a = [], b = [];
  const rig = log => ({identityCount:0, expressionCount:68,
    setExpression: data => log.push(new Float32Array(data)[24])});
  const track = new Float32Array(136);
  track[24] = .5;
  track[92] = 1;
  const mike = createHeadSpeechPlayer(rig(a), track.buffer);
  const mina = createHeadSpeechPlayer(rig(b), track.buffer);
  mike.frame(0);
  assert.equal(mike.frame(.01), false);
  mina.frame(.04);
  mike.frame(2/30);
  mike.frame(0);
  mina.reset();
  assert.deepEqual(a, [.5, 0, .5]);
  assert.deepEqual(b, [1, 0]);
  assert.throws(() => mina.frame(-1));
  for (const n of [0, 271]) assert.throws(() => createHeadSpeechPlayer(rig(a), new ArrayBuffer(n)));
  track[0] = NaN;
  assert.throws(() => createHeadSpeechPlayer(rig(a), track.buffer));
});

import assert from 'node:assert/strict';
import test from 'node:test';
import { createHeadSpeechPlayer, createPersonaDriver } from '../src/performance.ts';

test('camera weights take precedence over calibrated audio, stale frames are ignored', () => {
  const records = [];
  let commits = 0;
  const record = buffer => records.push([...new Float32Array(buffer)]);
  const driver = createPersonaDriver({
    expressionCount: 2, jointNames: ['head'],
    commitFrame(frame) {
      commits++;
      if (frame.expression) record(frame.expression);
      if (frame.rotations) record(frame.rotations);
    },
  }, { sample: seconds => [seconds, 0] });
  assert.equal(driver.frame(1, undefined, [0, 1, 0]), true);
  assert.equal(driver.frame(2, [0, 1]), true);
  assert.equal(driver.frame(1), false);
  assert.equal(driver.frame(NaN), false);
  assert.throws(() => driver.frame(3, [1, 1], [0, Infinity, 1]));
  assert.throws(() => driver.frame(3, [1]));
  assert.deepEqual(records, [[1, 0], [0, 1, 0], [0, 1]]);
  assert.equal(commits, 2, 'expression and rotations of one frame go in one commit');
  driver.reset();
  assert.equal(driver.frame(0), true);
  assert.deepEqual(records.slice(-3), [[0, 0], [0, 0, 0], [0, 0]]);
});

test('Head playback uses separate Nitro buffers, seeks and releases the face', () => {
  const a = [], b = [];
  const rig = log => ({identityCount:0, expressionCount:68,
    commitFrame: frame => log.push(new Float32Array(frame.expression)[24])});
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

test('speech playback takes its frame size from the rig, so Body v4 plays 383 channels', () => {
  const frames = [];
  const body = {identityCount:0, expressionCount:383,
    commitFrame: frame => frames.push(new Float32Array(frame.expression))};
  const track = new Float32Array(383 * 2);
  track[382] = .25;
  track[383 + 382] = .75;
  const player = createHeadSpeechPlayer(body, track.buffer);
  assert.equal(player.frames, 2);
  player.frame(0);
  player.frame(1 / 30);
  assert.deepEqual(frames.map(f => [f.length, f[382]]), [[383, .25], [383, .75]]);
  assert.throws(() => createHeadSpeechPlayer(body, new Float32Array(68).buffer), /frames/);
  assert.throws(() => createHeadSpeechPlayer({...body, expressionCount: 10}, new ArrayBuffer(40)), /expression count 10/);
});

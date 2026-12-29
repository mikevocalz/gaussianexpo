import assert from 'node:assert/strict';
import test from 'node:test';
import { createBodyV4GazeWriter } from '../src/gaze.ts';

const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-6);

test('resolves real eye joint names, writes independent angles, preserves other pose triplets', () => {
  const write = createBodyV4GazeWriter(['head', 'right_eye', 'neck', 'left_eye']);
  const pose = new Float32Array([1,2,3, 9,9,9, 4,5,6, 9,9,9]);
  write(pose, { yaw: 0.2, pitch: 0 }, { yaw: 0, pitch: 0.1 });
  assert.deepEqual([...pose.slice(0,3),...pose.slice(6,9)], [1,2,3,4,5,6]);
  near(pose[3], -0.1);
  near(pose[10], 0.2);
  write(pose, undefined, { yaw: 4, pitch: 0 });
  near(pose[4], 0.42);
  assert.deepEqual(Array.from(pose.slice(9)), [0,0,0]);
});

test('rejects bad joints, invalid data and mismatched arrays without mutating the pose', () => {
  assert.throws(() => createBodyV4GazeWriter(['left_eye','left_eye','right_eye']), RangeError);
  const write = createBodyV4GazeWriter(['right_eye','left_eye']);
  const pose = Array(6).fill(1);
  assert.throws(() => write(pose, {yaw: 0.2, pitch: 0}, {yaw: NaN, pitch: 0}), RangeError);
  assert.throws(() => write([0,0,0]), RangeError);
  assert.deepEqual(pose, [1,1,1,1,1,1]);
});

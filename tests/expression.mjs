import assert from 'node:assert/strict';
import test from 'node:test';
import { createExpressionController } from '../src/expression.ts';

function fixture(profile) {
  const frames = [];
  const buffers = [];
  const rig = {
    expressionCount: 3,
    commitFrame(frame) {
      assert.equal(frame.rotations, undefined, 'never set pose while animating');
      buffers.push(frame.expression);
      frames.push(Array.from(new Float32Array(frame.expression)));
    },
    setIdentity() { assert.fail('never set identity while animating'); },
  };
  return { controller: createExpressionController(rig, profile), frames, buffers };
}

test('jaw, cheek and eyelid deltas blend over stable neutral and reset without drift', () => {
  const neutral = [0.25, -0.25, 0];
  const jaw = [1, -0.5, 0];
  const { controller, frames, buffers } = fixture({
    neutral, targets: { jaw, cheek: [0, 1, 0], blink: [0, 0, -1] },
  });
  neutral[0] = 40;
  jaw[0] = 40;
  controller.apply({ jaw: 0.5, cheek: 0.25, blink: 1 });
  controller.apply({ blink: 0.5 });
  controller.apply({});
  controller.reset();
  assert.deepEqual(frames, [
    [0.75, -0.25, -1], [0.25, -0.25, -0.5], [0.25, -0.25, 0], [0.25, -0.25, 0],
  ]);
  assert.equal(new Set(buffers).size, 1, 'the native setter copies one reused coefficient buffer');
});

test('bad tracking frames do not reach the native rig or affect the next valid frame', () => {
  const { controller, frames } = fixture({ targets: { blink: [0, 0, 1] } });
  for (const weights of [{ blink: 2 }, { blink: NaN }, { blink: undefined }, { smirk: 0 }])
    assert.throws(() => controller.apply(weights), RangeError);
  assert.deepEqual(frames, []);
  controller.apply({ blink: 1 });
  assert.deepEqual(frames, [[0, 0, 1]]);
});

test('rejects wrong basis lengths, nonfinite and overflowing profiles', () => {
  for (const profile of [
    { targets: {} },
    { targets: { jaw: [1, 2] } },
    { neutral: [0, NaN, 0], targets: { jaw: [1, 2, 3] } },
    { targets: { jaw: [-3e38, 0, 0], cheek: [-3e38, 0, 0] } },
    { targets: { jaw: [3e38, 0, 0], cheek: [3e38, 0, 0] } },
    { targets: { jaw: [1e40, 0, 0] } },
  ]) assert.throws(() => fixture(profile), RangeError);
});

import assert from 'node:assert/strict';
import test from 'node:test';
import { createPersonaDriver } from '../src/performance.ts';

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

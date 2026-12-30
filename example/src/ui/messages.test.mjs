import assert from 'node:assert/strict';
import { test } from 'node:test';
import { describe, HttpError, Shown } from './messages.ts';

const code = (error) => /^\[(E_[A-Z_]+)\]/.exec(error?.message ?? '')?.[1];
const say = (error) => describe(error, 'fallback', code);

test('only Shown messages reach the screen verbatim', () => {
  assert.equal(say(new Shown('Choose a photo first.')), 'Choose a photo first.');
  assert.equal(say(new Error('Receiver returned HTTP 418 at /personas/abc')), 'fallback');
  assert.equal(say('a thrown string'), 'fallback');
  assert.equal(say(undefined), 'fallback');
});

test('native codes, statuses, timeouts and network failures get fixed copy', () => {
  assert.match(say(new Error('[E_GPU_LOST] device lost')), /graphics system/);
  assert.match(say(new Error('[E_CLOUD_TOO_LARGE] 400001 > 300000')), /too detailed/);
  assert.equal(say(new Error('[E_RELEASED] gone')), 'fallback');
  assert.match(say(new HttpError(401)), /accept your key/);
  assert.match(say(new HttpError(503)), /server had a problem/);
  assert.equal(say(new HttpError(418)), 'fallback');
  assert.match(say(Object.assign(new Error('aborted'), { name: 'AbortError' })), /took too long/);
  assert.match(say(new TypeError('Network request failed')), /Can't reach/);
});

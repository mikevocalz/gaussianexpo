import assert from 'node:assert/strict';
import test from 'node:test';
import { getGaussianErrorCode } from '../src/errors.ts';

test('reads the code wherever Nitro puts the native message', () => {
  assert.equal(getGaussianErrorCode(new Error('[E_FILE_INVALID] truncated file')), 'E_FILE_INVALID');
  assert.equal(
    getGaussianErrorCode(new Error('GaussianScene.load(...): [E_RELEASED] scene was already released')),
    'E_RELEASED',
  );
  assert.equal(getGaussianErrorCode({ message: '[E_GPU_LOST] device lost' }), 'E_GPU_LOST');
  assert.equal(getGaussianErrorCode(new Error('[E_BINDING_STALE] bind again')), 'E_BINDING_STALE');
  assert.equal(getGaussianErrorCode(new Error('[E_REGION_UNAVAILABLE] no hands')), 'E_REGION_UNAVAILABLE');
  for (const code of ['E_MANIFEST_INVALID', 'E_ASSET_READ', 'E_HASH_MISMATCH', 'E_CLOUD_TOO_LARGE', 'E_PROFILE_UNSUPPORTED']) {
    assert.equal(getGaussianErrorCode(new Error(`Avatar.load(...): [${code}] details`)), code);
  }
  assert.equal(getGaussianErrorCode(new Error('Avatar.createDriver(...): [E_RIG_OWNED] dispose it first')), 'E_RIG_OWNED');
  assert.equal(getGaussianErrorCode(new Error('AvatarDriver.update(...): [E_TIME_REWOUND] call reset')), 'E_TIME_REWOUND');
});

test('returns undefined for anything that is not a known code', () => {
  assert.equal(getGaussianErrorCode(new Error('[E_SOMETHING_ELSE] nope')), undefined);
  assert.equal(getGaussianErrorCode(new Error('E_GPU_LOST without brackets')), undefined);
  assert.equal(getGaussianErrorCode('[E_GPU_LOST] a string, not an error'), undefined);
  assert.equal(getGaussianErrorCode(null), undefined);
  assert.equal(getGaussianErrorCode({ message: 42 }), undefined);
});

test('the first known code wins when a message wraps another', () => {
  const error = new Error('[E_INVALID_ARGUMENT] rig: [E_FILE_INVALID] truncated file');
  assert.equal(getGaussianErrorCode(error), 'E_INVALID_ARGUMENT');
});

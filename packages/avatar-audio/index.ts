import type { AudioNode, AudioBuffer, AudioParam, BaseAudioContext } from 'react-native-audio-api';

type XYZ = readonly [number, number, number];

function valid(...values: number[]) {
  if (!values.every(Number.isFinite)) throw new RangeError('Invalid spatial pose');
}

/** One world-space listener per context, shared across voices. */
export function setListener(ctx: BaseAudioContext, position: XYZ, forward: XYZ, up: XYZ) {
  valid(...position, ...forward, ...up);
  const l = ctx.listener;
  const t = ctx.currentTime;
  smooth(l.positionX, position[0], t);
  smooth(l.positionY, position[1], t);
  smooth(l.positionZ, position[2], t);
  smooth(l.forwardX, forward[0], t);
  smooth(l.forwardY, forward[1], t);
  smooth(l.forwardZ, forward[2], t);
  smooth(l.upX, up[0], t);
  smooth(l.upY, up[1], t);
  smooth(l.upZ, up[2], t);
}

function smooth(param: AudioParam, value: number, time: number) {
  param.setTargetAtTime(value, time, 0.012);
}

/** For a dedicated, unconnected voice. The caller owns source playback and the context. */
export function attachMouth(source: AudioNode, initial: XYZ) {
  valid(...initial);
  const ctx = source.context;
  const p = ctx.createPanner({
    panningModel: 'equalpower', distanceModel: 'inverse', refDistance: 0.8,
    rolloffFactor: 0.85, maxDistance: 16, coneInnerAngle: 360, coneOuterAngle: 360,
    positionX: initial[0], positionY: initial[1], positionZ: initial[2],
  });
  p.connect(ctx.destination);
  source.connect(p);
  let active = true;
  return {
    move(x: number, y: number, z: number) {
      if (!active) return;
      valid(x, y, z);
      const t = ctx.currentTime;
      smooth(p.positionX, x, t);
      smooth(p.positionY, y, t);
      smooth(p.positionZ, z, t);
    },
    dispose() {
      if (!active) return;
      active = false;
      source.disconnect(p);
      p.disconnect();
    },
  };
}

/** Horizontal headphone ring. Supply ordered stereo HRIRs, clockwise from straight ahead. */
export function attachHeadphones(source: AudioNode, responses: readonly AudioBuffer[]) {
  const ctx = source.context;
  const count = responses.length;
  if (count < 4 || count > 16 || responses.some(b =>
    b.numberOfChannels !== 2 || b.sampleRate !== ctx.sampleRate || !b.length)) {
    throw new RangeError('Expected 4–16 stereo impulse responses at context rate');
  }
  const input = ctx.createGain();
  input.channelCount = 1;
  input.channelCountMode = 'explicit';
  const taps = responses.map((response, index) => {
    const convolver = ctx.createConvolver();
    convolver.normalize = false;
    convolver.buffer = response;
    const mix = ctx.createGain();
    mix.gain.value = index === 0 ? 1 : 0;
    input.connect(convolver);
    convolver.connect(mix);
    mix.connect(ctx.destination);
    return { convolver, mix };
  });
  source.connect(input);
  let active = true;
  let previous = 0;
  return {
    /** Listener-relative degrees, positive right. Only touch the old and new adjacent taps. */
    aim(degrees: number, gain = 1) {
      if (!active) return;
      valid(degrees, gain);
      if (gain < 0 || gain > 1) throw new RangeError('Expected gain in [0,1]');
      const pos = ((degrees % 360 + 360) % 360) * count / 360;
      const a = Math.floor(pos);
      const b = (a + 1) % count;
      const oldB = (previous + 1) % count;
      const t = ctx.currentTime;
      if (previous !== a && previous !== b) smooth(taps[previous].mix.gain, 0, t);
      if (oldB !== a && oldB !== b) smooth(taps[oldB].mix.gain, 0, t);
      smooth(taps[a].mix.gain, gain * (1 - (pos - a)), t);
      smooth(taps[b].mix.gain, gain * (pos - a), t);
      previous = a;
    },
    dispose() {
      if (!active) return;
      active = false;
      source.disconnect(input);
      input.disconnect();
      for (const tap of taps) {
        tap.convolver.disconnect();
        tap.mix.disconnect();
      }
    },
  };
}

/** A precomputed native coefficient track, sampled against the same clock as voice.start. */
export function expressionTrack(
  ctx: BaseAudioContext,
  rig: { readonly expressionCount: number; setExpression(frame: ArrayBuffer): void },
  frames: readonly ArrayBuffer[],
  fps: number,
  startsAt: number,
) {
  valid(fps, startsAt);
  if (fps <= 0 || startsAt < 0 || !frames.length || rig.expressionCount !== 383 ||
      frames.some(f => f.byteLength !== 1532 || !new Float32Array(f).every(Number.isFinite))) {
    throw new RangeError('Expected finite GNM Body v4 frames and positive frame rate');
  }
  const neutral = new ArrayBuffer(1532);
  let last = -1;
  let active = true;
  function stop() {
    if (!active) return;
    active = false;
    rig.setExpression(neutral);
  }
  function tick() {
    if (!active) return false;
    const index = Math.floor((ctx.currentTime - startsAt) * fps);
    if (index >= frames.length) {
      stop();
      return false;
    }
    if (index >= 0 && index !== last) {
      rig.setExpression(frames[index]);
      last = index;
    }
    return true;
  }
  return { tick, stop };
}

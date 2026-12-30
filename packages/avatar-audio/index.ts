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

/** Expression channels of each supported rig (D8). */
const PROFILES: Readonly<Record<number, string>> = { 68: 'Head v4', 383: 'Body v4' };

/** A precomputed native coefficient track, sampled against the same clock as voice.start.
 * Each frame holds one float per rig expression channel. */
export function expressionTrack(
  ctx: BaseAudioContext,
  rig: { readonly expressionCount: number; commitFrame(frame: { expression: ArrayBuffer }): void },
  frames: readonly ArrayBuffer[],
  fps: number,
  startsAt: number,
) {
  valid(fps, startsAt);
  const channels = rig.expressionCount;
  const profile = PROFILES[channels];
  if (!profile) throw new RangeError(`Unsupported rig: expression count ${channels}`);
  const bytes = channels * 4;
  if (fps <= 0 || startsAt < 0 || !frames.length ||
      frames.some(f => f.byteLength !== bytes || !new Float32Array(f).every(Number.isFinite))) {
    throw new RangeError(`Expected finite ${channels}-channel ${profile} frames and positive frame rate`);
  }
  const neutral = new ArrayBuffer(bytes);
  let last = -1;
  let active = true;
  function stop() {
    if (!active) return;
    active = false;
    rig.commitFrame({ expression: neutral });
  }
  function tick() {
    if (!active) return false;
    const index = Math.floor((ctx.currentTime - startsAt) * fps);
    if (index >= frames.length) {
      stop();
      return false;
    }
    if (index >= 0 && index !== last) {
      rig.commitFrame({ expression: frames[index] });
      last = index;
    }
    return true;
  }
  return { tick, stop };
}

/** Structural subset of ViroColocationPeer. The sender publishes its head position. */
export interface VoicePeer {
  peerId: string;
  position: [number, number, number];
  localized: boolean;
  timestampMs: number;
}

/** One dedicated mono React Native Audio API source per remote room member.
 * Pass the full Viro peer snapshot on changes, and again when the anchor changes.
 * The host sets the world listener from the local headset with setListener.
 */
export function attachColocatedVoice(
  source: AudioNode,
  peerId: string,
  localPeerId: string,
  toWorld: (position: VoicePeer['position']) => XYZ | null,
) {
  if (!peerId || !localPeerId || peerId === localPeerId) throw new Error('Expected a remote peer');
  const ctx = source.context;
  const gate = ctx.createGain();
  gate.gain.value = 0;
  const mouth = attachMouth(gate, [0, 0, -1]);
  source.connect(gate);
  let last = -Infinity;
  let position: VoicePeer['position'] | undefined;
  let active = true;
  let audible = false;
  function enable(on: boolean) {
    if (on !== audible) {
      smooth(gate.gain, on ? 1 : 0, ctx.currentTime);
      audible = on;
    }
    return on;
  }
  return {
    update(peers: readonly VoicePeer[]) {
      if (!active) return false;
      const peer = peers.find(p => p.peerId === peerId);
      if (!peer) {
        last = -Infinity;
        position = undefined;
        return enable(false);
      }
      // Only compare timestamps within this peer's session, never with the listener clock.
      if (!Number.isFinite(peer.timestampMs)) return enable(false);
      if (peer.timestampMs < last) return audible;
      if (!peer.localized || peer.position.length !== 3 || !peer.position.every(Number.isFinite)) {
        last = peer.timestampMs;
        position = undefined;
        return enable(false);
      }
      if (!position || peer.timestampMs > last) {
        position = [...peer.position];
        last = peer.timestampMs;
      }
      const world = toWorld(position);
      if (!world || world.length !== 3 || !world.every(Number.isFinite)) return enable(false);
      mouth.move(...world);
      return enable(true);
    },
    dispose() {
      if (!active) return;
      active = false;
      source.disconnect(gate);
      mouth.dispose();
    },
  };
}

/** Drive a set of remote media tracks independently of location availability.
 * Only the authenticated media roster can add an audible participant.
 */
export function createVoiceRoom(
  ctx: BaseAudioContext,
  localMediaId: string,
  toWorld: (position: VoicePeer['position']) => XYZ | null,
) {
  type Member = {
    source: AudioNode;
    peerId?: string;
    seat: XYZ;
    route: ReturnType<typeof attachMouth>;
    last: number;
  };
  const members = new Map<string, Member>();
  let disposed = false;
  return {
    join(mediaId: string, source: AudioNode, seat: XYZ, peerId?: string) {
      if (disposed || !mediaId || mediaId === localMediaId || source.context !== ctx ||
          members.has(mediaId) || [...members.values()].some(m =>
            m.source === source || (peerId && m.peerId === peerId))) {
        throw new Error('Expected a unique remote voice in the shared context');
      }
      const route = attachMouth(source, seat);
      members.set(mediaId, {source, peerId, seat, route, last: -Infinity});
    },
    update(peers: readonly VoicePeer[]) {
      const snapshot = new Map(peers.map(p => [p.peerId, p]));
      for (const member of members.values()) {
        const peer = member.peerId ? snapshot.get(member.peerId) : undefined;
        if (!peer) member.last = -Infinity;
        let position: XYZ | null = null;
        if (peer && Number.isFinite(peer.timestampMs)) {
          if (peer.timestampMs < member.last) continue;
          member.last = peer.timestampMs;
          if (peer.localized && peer.position.length === 3 && peer.position.every(Number.isFinite)) {
            position = toWorld(peer.position);
          }
        }
        member.route.move(...(position?.length === 3 && position.every(Number.isFinite)
          ? position : member.seat));
      }
    },
    leave(mediaId: string) {
      members.get(mediaId)?.route.dispose();
      members.delete(mediaId);
    },
    dispose() {
      disposed = true;
      for (const member of members.values()) member.route.dispose();
      members.clear();
    },
  };
}

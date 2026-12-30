import test from 'node:test';
import assert from 'node:assert/strict';
import {attachHeadphones, attachMouth, setListener, attachColocatedVoice, createVoiceRoom} from './index.ts';

function scene() {
  const calls = [];
  const param = () => ({setTargetAtTime(value,t,s) {this.value=value;calls.push([value,t,s])}});
  const gains = [];
  const node = () => ({connect(dest){this.dest=dest},disconnect(dest){assert.ok(!dest || this.dest===dest);this.dest=null}});
  const context = {
    currentTime: 2, sampleRate: 48000, destination: {},
    listener: Object.fromEntries('positionX positionY positionZ forwardX forwardY forwardZ upX upY upZ'.split(' ').map(k=>[k,param()])),
    createPanner(options){calls.push(options);return {...node(), positionX:param(),positionY:param(),positionZ:param()}},
    createGain(){const gain=param();gains.push(gain);return {...node(),gain,context}},
    createConvolver: node,
  };
  return {source:{...node(),context},context,calls,gains};
}

test('world pose, smoothing and detachment', () => {
  const {source,context,calls} = scene();
  setListener(context,[0,1,0],[0,0,-1],[0,1,0]);
  const mouth=attachMouth(source,[1,1,-2]);
  assert.equal(calls[9].distanceModel,'inverse');
  assert.throws(()=>mouth.move(0,NaN,1));
  mouth.move(-1,1,2);
  assert.deepEqual(calls.slice(10),[[-1,2,.012],[1,2,.012],[2,2,.012]]);
  mouth.dispose(); mouth.dispose(); mouth.move(0,0,0);
  assert.equal(source.dest,null);
  assert.equal(calls.length,13);
});

test('headphone front, right, rear, wrap and release', () => {
  const {source,gains}=scene();
  const filters=Array(4).fill({sampleRate:48000,numberOfChannels:2,length:512});
  assert.throws(()=>attachHeadphones(source,filters.slice(1)));
  const ring=attachHeadphones(source,filters);
  const level=()=>gains.slice(1).map(g=>g.value);
  assert.deepEqual(level(),[1,0,0,0]);
  ring.aim(90);assert.deepEqual(level(),[0,1,0,0]);
  ring.aim(180);assert.deepEqual(level(),[0,0,1,0]);
  ring.aim(-45,.5);assert.deepEqual(level(),[.25,0,0,.25]);
  ring.aim(720);assert.deepEqual(level(),[1,0,0,0]);
  ring.dispose();ring.dispose();assert.equal(source.dest,null);
});

import { decodeKemar } from './kemar.ts';
import { expressionTrack } from './index.ts';

test('eight stereo WAVs have correct ear orientation', async () => {
  const bank = await decodeKemar({decodeAudioData(buffer) {
    const b = Buffer.from(buffer);
    assert.equal(b.toString('ascii',0,4),'RIFF');
    assert.equal(b.readUInt16LE(22),2);
    assert.equal(b.readUInt32LE(24),44100);
    const energy=[0,0];
    for(let i=44;i<b.length;i+=2) energy[(i/2)%2]+=b.readInt16LE(i)**2;
    return energy;
  }});
  assert.equal(bank.length,8);
  assert.ok(bank[2][1]>bank[2][0]);
  assert.ok(bank[6][0]>bank[6][1]);
  assert.notDeepEqual(bank[0],bank[4]);
});

test('Nitro expression playback follows audio clock, skips stale frames and releases', () => {
  const {context,calls}=scene();
  const rig={expressionCount:383,commitFrame:f=>calls.push(f.expression)};
  const frames=Array.from({length:3},()=>new ArrayBuffer(1532));
  assert.throws(()=>expressionTrack(context,rig,[new ArrayBuffer(272)],24,3));
  const track=expressionTrack(context,rig,frames,24,3);
  track.tick(); assert.equal(calls.length,0);
  context.currentTime=3;
  track.tick(); track.tick();
  context.currentTime=3.09; track.tick();
  assert.equal(calls.length,2);
  assert.equal(calls[1],frames[2]);
  context.currentTime=3.2; assert.equal(track.tick(),false);
  track.stop();
  assert.equal(calls.length,3);
  assert.ok(new Float32Array(calls[2]).every(v=>v===0));
});

test('Viro positions drive only the matching mono source in listener world space', () => {
  const {source, context, gains} = scene();
  const peer = (x, timestampMs) => ({peerId:'remote', localized:true, position:[x,1,-2], timestampMs});
  assert.throws(() => attachColocatedVoice(source,'local','local',p=>p));
  let origin = 1;
  const route = attachColocatedVoice(source,'remote','local',([x,y,z]) =>
    origin === null ? null : [x+origin,y,z]);
  const panner = source.dest.dest;
  assert.equal(gains[0].value,0);
  const listener = context.listener;
  const lateral = () => -(panner.positionX.value-listener.positionX.value)*listener.forwardZ.value;
  setListener(context,[1,1,0],[0,0,-1],[0,1,0]);
  assert.ok(route.update([{...peer(8,99),peerId:'other'},peer(-2,1)]));
  assert.equal(lateral(),-2);
  route.update([peer(2,2)]);
  assert.equal(lateral(),2);
  route.update([peer(-3,1)]);
  assert.equal(lateral(),2);
  setListener(context,[1,1,0],[0,0,1],[0,1,0]);
  assert.equal(lateral(),-2);
  origin = 4;
  route.update([peer(2,2)]);
  assert.equal(panner.positionX.value,6);
  origin = null;
  assert.equal(route.update([peer(2,2)]),false);
  origin = 1;
  assert.equal(route.update([{...peer(2,3),localized:false}]),false);
  assert.equal(gains[0].value,0);
  assert.equal(route.update([]),false);
  assert.ok(route.update([peer(2,1)]));
  route.dispose();
  route.dispose();
  assert.equal(source.dest,null);
  assert.equal(route.update([peer(3,2)]),false);
});

test('group chat keeps unlocalized and remote members audible at virtual seats', () => {
  const {source,context} = scene();
  const other = {...scene().source, context};
  const room = createVoiceRoom(context,'self',p=>p);
  assert.throws(()=>room.join('self', source,[0,0,0]));
  room.join('a',source,[1,1,-1],'headset');
  room.join('b',other,[-1,1,-1]);
  assert.throws(()=>room.join('c',other,[2,1,-1]));
  const peer = {peerId:'headset',localized:true,position:[-3,1,-1],timestampMs:1};
  room.update([peer]);
  assert.equal(source.dest.positionX.value,-3);
  assert.equal(other.dest.positionX.value,-1);
  room.update([{...peer, localized:false,timestampMs:2}]);
  assert.equal(source.dest.positionX.value,1);
  room.update([]);
  assert.equal(other.dest.positionX.value,-1);
  room.leave('a');
  assert.equal(source.dest,null);
  assert.ok(other.dest);
  room.dispose();
  assert.equal(other.dest,null);
});

test('expression playback takes its frame size from the rig: Studio Head v4 has 68 channels', () => {
  const {context}=scene();
  const calls=[];
  const head={expressionCount:68,commitFrame:f=>calls.push(f.expression)};
  const frames=[new Float32Array(68).fill(.5).buffer];
  const track=expressionTrack(context,head,frames,30,2);
  track.tick();
  assert.equal(calls[0],frames[0]);
  track.stop();
  assert.equal(calls[1].byteLength,272);
  assert.throws(()=>expressionTrack(context,head,[new ArrayBuffer(1532)],30,2),/Head v4/);
  assert.throws(()=>expressionTrack(context,{...head,expressionCount:10},[new ArrayBuffer(40)],30,2),/expression count 10/);
});

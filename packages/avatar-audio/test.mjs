import test from 'node:test';
import assert from 'node:assert/strict';
import {attachHeadphones, attachMouth, setListener} from './index.ts';

function scene() {
  const calls = [];
  const param = () => ({setTargetAtTime(value,t,s) {this.value=value;calls.push([value,t,s])}});
  const gains = [];
  const node = () => ({connect(dest){this.dest=dest},disconnect(dest){assert.ok(!dest || this.dest===dest);this.dest=null}});
  const context = {
    currentTime: 2, sampleRate: 48000, destination: {},
    listener: Object.fromEntries('positionX positionY positionZ forwardX forwardY forwardZ upX upY upZ'.split(' ').map(k=>[k,param()])),
    createPanner(options){calls.push(options);return {...node(), positionX:param(),positionY:param(),positionZ:param()}},
    createGain(){const gain=param();gains.push(gain);return {...node(),gain}},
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

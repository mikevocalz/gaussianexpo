import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = name => stripTypeScriptTypes(readFileSync(new URL('../src/' + name + '.ts', import.meta.url), 'utf8'));
const url = code => 'data:text/javascript;base64,' + Buffer.from(code).toString('base64');
const { createSpatialPersonaDriver } = await import(url(source('spatialPersona')
  .replace("'./gaze'", "'" + url(source('gaze')) + "'")
  .replace("'./performance'", "'" + url(source('performance')) + "'")));

const I = [0,0,0,1];
const h = Math.SQRT1_2;
const binding = { joint:'finger',side:'left',source:'indexIntermediate',parent:'indexProximal',rest:I,basis:I };
function setup() {
  const out = {};
  const rig = {jointNames:['head','left_eye','right_eye','finger'],expressionCount:3,
    commitFrame: f => {
      if (f.expression) out.face = [...new Float32Array(f.expression)];
      if (f.rotations) out.pose = [...new Float32Array(f.rotations)];
    }};
  return { out, rig, driver:createSpatialPersonaDriver(rig,[binding],{sample:t=>[t,1,2]}) };
}
const hand = (p,c) => ({indexProximal:{orientation:p},indexIntermediate:{orientation:c}});
test('sync speech, gaze and parent-relative finger motion without overwriting head', () => {
  const {driver,out} = setup();
  const pose = Array(12).fill(0);
  pose[0] = 1;
  assert.ok(driver.frame({seconds:2,pose,left:hand([0,0,h,h],[.5,.5,.5,.5]),
    gaze:{left:{yaw:.2,pitch:0}},face:[undefined,0,undefined]}));
  assert.deepEqual(out.face,[2,0,2]);
  assert.equal(out.pose[0],1);
  assert.ok(Math.abs(out.pose[4]-.2)<1e-6);
  assert.ok(Math.abs(out.pose[9]-Math.PI/2)<1e-6);
  assert.equal(driver.frame({seconds:1}),false);
  driver.frame({seconds:3,left:null});
  assert.deepEqual(out.pose,Array(12).fill(0));
  driver.reset();
  assert.ok(driver.frame({seconds:0}));
});
test('neutral calibration, invalid input, and retry at same timestamp', () => {
  const {rig,out} = setup();
  const driver = createSpatialPersonaDriver(rig,[{...binding,rest:[0,h,0,h]}]);
  assert.throws(()=>driver.frame({seconds:1,left:hand(I,[0,0,0,0])}),RangeError);
  assert.throws(()=>driver.frame({seconds:1,face:[1]}),RangeError);
  assert.deepEqual(out,{});
  assert.ok(driver.frame({seconds:1,left:hand(I,[0,-h,0,-h])}));
  assert.ok(out.pose.every(v=>v===0));
  assert.throws(()=>createSpatialPersonaDriver(rig,[binding,binding]),RangeError);
});

test('partial gaze preserves the other eye in the incoming pose', () => {
  const {driver,out} = setup();
  const pose = Array(12).fill(0);
  pose.splice(6,3,.125,-.25,.0625);
  assert.ok(driver.frame({seconds:1, pose, gaze:{left:{yaw:.2,pitch:0}}}));
  assert.deepEqual(out.pose.slice(6,9), pose.slice(6,9));
});

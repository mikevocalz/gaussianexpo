import test from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {create, globals} from 'webgpu';
import {prepareHeadForBudget} from './index.ts';

const sha256 = async data => createHash('sha256').update(new Uint8Array(data)).digest('hex');
const digest = async data => ({bytes:data.byteLength,sha256:await sha256(data)});
async function fixture() {
  const names = 'x y z f_dc_0 f_dc_1 f_dc_2 f_rest_0 f_rest_1 f_rest_2 f_rest_3 f_rest_4 f_rest_5 f_rest_6 f_rest_7 f_rest_8 opacity scale_0 scale_1 scale_2 rot_0 rot_1 rot_2 rot_3';
  const header = Buffer.from('ply\nformat binary_little_endian 1.0\nelement vertex 4096\n'+
    names.split(' ').map(s=>'property float '+s+'\n').join('')+'end_header\n');
  const body = new Float32Array(4096*23);
  for(let i=0;i<4096;i++) {
    body[i*23]=i;
    body[i*23+18]=i<2048 ? -1 : 1;
    body[i*23+19]=1;
  }
  const splats=Buffer.concat([header,Buffer.from(body.buffer)]).buffer;
  const rig=new ArrayBuffer(16);
  return {manifest:{version:1,format:'ply',upAxis:'y-up',shDegree:1,splatCount:4096,
    splats:await digest(splats),rig:await digest(rig)}, splats,rig,splatBudget:1501,sha256};
}

test('native bypass and rejection before GPU allocation',async()=>{
  const a=await fixture();
  a.splatBudget=4096;
  assert.equal(await prepareHeadForBudget(null,a),a);
  a.splatBudget=2048;
  a.manifest.dynamic={};
  await assert.rejects(prepareHeadForBudget(null,a),/Unsupported/);
  delete a.manifest.dynamic;
  new Uint8Array(a.rig)[0]=1;
  await assert.rejects(prepareHeadForBudget(null,a),/master/);
  new Uint8Array(a.splats)[7]=0;
  await assert.rejects(prepareHeadForBudget(null,a),/layout/);
});

test('Dawn dispatch preserves strata, tangent coverage, hair and master',async t=>{
  Object.assign(globalThis, globals);
  const gpu=create(["backend=vulkan"]);
  const adapter=await gpu.requestAdapter();
  if (!adapter && !process.env.REQUIRE_GPU) return t.skip('No Vulkan adapter');
  assert.ok(adapter);
  const device=await adapter.requestDevice();
  try {
    const input=await fixture();
    const out=await prepareHeadForBudget(device,input);
    assert.equal(out.rig,input.rig);
    assert.equal(out.manifest.splatCount,1501);
    assert.deepEqual(await digest(out.splats),out.manifest.splats);
    assert.deepEqual(await digest(input.splats),input.manifest.splats);
    const bytes=Buffer.from(out.splats);
    const start=bytes.indexOf('end_header\n')+11;
    assert.equal(bytes.length,start+1501*92);
    for(let i=0;i<1501;i++) {
      const id=Math.floor((i+.5)*4096/1501);
      assert.equal(bytes.readFloatLE(start+i*92),id);
      const scale=id<2048 ? Math.log(4096/1501)/2 : 0;
      assert.ok(Math.abs(bytes.readFloatLE(start+i*92+64)-scale)<1e-5);
    }
  } finally {device.destroy(); assert.ok(gpu)}
});

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
const dest = process.argv[2]
if (!dest) throw new Error('Usage: node packages/avatar-bundle/fixture.mjs <new-directory>')
mkdirSync(dest)
const u32 = n => { const b=Buffer.alloc(4); b.writeUInt32LE(n); return b }
const array = (n,b) => Buffer.concat([u32(n),b])
function floats(n,...values) {
  const b=Buffer.alloc(values.length*4)
  values.forEach((x,i)=>b.writeFloatLE(x,i*4))
  return array(n,b)
}
// Minimal GNMP v1 fixture, one triangle attached to a single root. No model weights.
const rig = Buffer.concat([
  Buffer.from('GNMP'),u32(1), floats(3,-5,-5,0,5,-5,0,0,7,0),
  array(3,Buffer.alloc(3)),floats(3,1,1,1),array(1,Buffer.concat([0,1,2].map(u32))),
  u32(0),u32(0),array(4,Buffer.from('root')),array(1,u32(0)),floats(1,0,0,0),
  u32(0),floats(1,1,0,0,0,1,0,0,0,1),array(1,u32(0)),array(1,u32(0xffffffff)),
  floats(1,0),u32(1),array(3,Buffer.alloc(3)),floats(3,1,1,1)
])
function emit(name,b) {
  writeFileSync(join(dest,name),b)
  return {bytes:b.length,sha256:createHash('sha256').update(b).digest('hex')}
}
const cloud = readFileSync(new URL('../../crates/gaussian-io/tests/fixtures/synthetic.ply',import.meta.url))
const m = {
  version:1,source:'prebuilt',provenance:'gaussian-io synthetic.ply and single-triangle test rig',
  format:'ply',upAxis:'y-up',splatCount:100,shDegree:3,
  splats:emit('splats.ply',cloud),rig:emit('rig.gnmpack',rig),
  alignment:{scale:1,rotation:{x:0,y:0,z:0,w:1},translation:{x:0,y:0,z:0}},
  targets:{
    visionOS27:{backend:'realitykit',splatBudget:150000,shDegree:1,bufferPadding:256},
    androidXR:{backend:'openxr-vulkan',splatBudget:300000,shDegree:1},
    standalone:{backend:'metal',splatBudget:400000,shDegree:2}
  },
  refresh:{version:0,accumulation:'visibility-angle-weighted-uv-sums'}
}
writeFileSync(join(dest,'manifest.json'),JSON.stringify(m,null,2)+'\n')

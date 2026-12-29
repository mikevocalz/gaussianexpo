import { readFileSync } from 'node:fs'
import { writeBundle } from './writer.mjs'
const dest = process.argv[2]
if (!dest) throw new Error('Usage: node packages/avatar-bundle/fixture.mjs <new-directory>')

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
const cloud = readFileSync(new URL('../../crates/gaussian-io/tests/fixtures/synthetic.ply',import.meta.url))
writeBundle(dest,{cloud,rig,source:'prebuilt',splatCount:100,shDegree:3,
  provenance:'gaussian-io synthetic.ply and single-triangle test rig'})

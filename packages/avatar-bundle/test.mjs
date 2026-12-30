import { registerHooks } from 'node:module'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { join } from 'node:path'
registerHooks({ resolve(specifier,context,next) {
  return next(/^\.\/\w+$/.test(specifier) ? specifier+'.ts' : specifier,context)
}})
const {parseAvatarManifest,ingestAvatarBundle} = await import('../../src/avatarBundle.ts')
const dir=process.env.BUNDLE_FIXTURE
const file = name => new Uint8Array(readFileSync(join(dir,name))).buffer
const hash = b => createHash('sha256').update(new Uint8Array(b)).digest('hex')
const base = readFileSync(join(dir,'manifest.json'),'utf8')
const source = {manifest:base,read:async p=>file(p),sha256:async b=>hash(b)}
const manifest = JSON.parse(base)
const scenes={async load(bytes,options){
  assert.deepEqual(bytes,new Uint8Array(readFileSync('crates/gaussian-io/tests/fixtures/synthetic.ply')).buffer)
  assert.deepEqual(options,{format:'ply',upAxis:'y-up'})
  return {skippedCount:0,splatCount:100,shDegree:3,dispose(){},async bindToRig(r,a){
    assert.deepEqual(r.bytes,file('rig.gnmpack'))
    assert.deepEqual(a,manifest.alignment)
    return {maxDistanceM:0}
  }}
}}
const rigs={async load(bytes){return {bytes,dispose(){}}}}
const load = s=>ingestAvatarBundle(s,'visionOS27',scenes,rigs)
test('canonical manifest round trip',()=>assert.deepEqual(parseAvatarManifest(JSON.stringify(parseAvatarManifest(base))),manifest))
test('no dynamic payload uses original bytes and binding',async()=>{
  const a=await load(source)
  assert.equal(a.maxDistance,0)
  assert.equal(a.dynamic,undefined)
})
for(const [key,v] of Object.entries({version:2,shDegree:0,format:'../ply',extra:1,alignment:null,refresh:{version:0}}))
  test('reject '+key,()=>assert.throws(()=>parseAvatarManifest(JSON.stringify({...manifest,[key]:v}))))
for(const changed of ['splats.ply','rig.gnmpack']) test('checksum '+changed,async()=>{
  await assert.rejects(load({...source,read:async p=>{
    const b=file(p)
    if(p===changed)new Uint8Array(b)[0]^=1
    return b
  }}),/checksum/)
})
test('capacity before IO',async()=>assert.rejects(ingestAvatarBundle({...source,read:()=>assert.fail()},'visionOS27',scenes,rigs,99),/splatBudget/))
test('decoded count checked before binding',async()=>assert.rejects(load({...source,manifest:JSON.stringify({...manifest,splatCount:99})}),/decoded cloud/))
test('optional dynamic payloads are verified and retained',async()=>{
  const index=new ArrayBuffer(400),basis=new ArrayBuffer(28)
  const meta=b=>({bytes:b.byteLength,sha256:hash(b)})
  const dynamic={profile:'test',rank:1,width:1,height:1,index:meta(index),basis:meta(basis)}
  const s={...source,manifest:JSON.stringify({...manifest,dynamic}),read:async p=>
    p==='dynamic/index.bin'?index:p==='dynamic/basis.bin'?basis:file(p)}
  assert.equal((await load(s)).dynamic.basis,basis)
  new Uint8Array(basis)[0]=1
  await assert.rejects(load(s),/checksum/)
})
function tracked({sceneFails,rigFails,bindFails,splatCount=100}={}){
  const disposed=[]
  const scene={skippedCount:0,splatCount,shDegree:3,
    async bindToRig(){if(bindFails)throw Error('bind failed');return {maxDistanceM:0}},dispose(){disposed.push('scene')}}
  const rig={dispose(){disposed.push('rig')}}
  return {disposed,
    scenes:{load:async()=>{if(sceneFails)throw Error('scene failed');return scene}},
    rigs:{load:async()=>{if(rigFails)throw Error('rig failed');return rig}}}
}
for(const [name,options,error,expected] of [
  ['the rig fails to load',{rigFails:true},/rig failed/,['scene']],
  ['the scene fails to load',{sceneFails:true},/scene failed/,['rig']],
  ['the decoded cloud is wrong',{splatCount:99},/decoded cloud/,['scene','rig']],
  ['binding fails',{bindFails:true},/bind failed/,['scene','rig']],
]) test('disposes what was loaded when '+name,async()=>{
  const t=tracked(options)
  await assert.rejects(ingestAvatarBundle(source,'visionOS27',t.scenes,t.rigs),error)
  assert.deepEqual(t.disposed.sort(),expected.sort())
})
test('a successful load disposes nothing',async()=>{
  const t=tracked()
  await ingestAvatarBundle(source,'visionOS27',t.scenes,t.rigs)
  assert.deepEqual(t.disposed,[])
})

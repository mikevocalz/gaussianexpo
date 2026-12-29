import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import { pathToFileURL } from 'node:url'

export function writeBundle(dest,{source,provenance,splatCount,shDegree,cloud,rig,sums,decoderSha256,revision=0}) {
  mkdirSync(dest)
  function emit(name,b) {
    writeFileSync(join(dest,name),b)
    return {bytes:b.length,sha256:createHash('sha256').update(b).digest('hex')}
  }
  const m = {
    version:1,source,provenance,
    format:'ply',upAxis:'y-up',splatCount,shDegree,
    splats:emit('splats.ply',cloud),rig:emit('rig.gnmpack',rig),
    alignment:{scale:1,rotation:{x:0,y:0,z:0,w:1},translation:{x:0,y:0,z:0}},
    targets:{
      visionOS27:{backend:'realitykit',splatBudget:150000,shDegree:1,bufferPadding:256},
      androidXR:{backend:'openxr-vulkan',splatBudget:300000,shDegree:1},
      standalone:{backend:'metal',splatBudget:400000,shDegree:Math.min(2,shDegree)}
    },
    refresh:{version:revision,accumulation:'visibility-angle-weighted-uv-sums'}
  }
  if (sums) {
    mkdirSync(join(dest,'refresh'))
    m.refresh.sums=emit('refresh/sums.bin',sums)
    m.refresh.decoderSha256=decoderSha256
  }
  writeFileSync(join(dest,'manifest.json'),JSON.stringify(m,null,2)+'\n')
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const [, , staging, dest] = process.argv
  const input = name => readFileSync(join(staging,name))
  const metadata = JSON.parse(input('metadata.json'))
  writeBundle(dest, {...metadata, cloud:input('splats.ply'), rig:input('rig.gnmpack'), sums:input('sums.bin')})
}

import tgpu, { d } from 'typegpu';

type Digest = { bytes: number; sha256: string };
type Input = {
  manifest: {
    version: number; format: string; upAxis: string; shDegree: number;
    splatCount: number; splats: Digest; rig: Digest; dynamic?: unknown;
  };
  splats: ArrayBuffer;
  rig: ArrayBuffer;
  splatBudget: number;
  sha256: (data: ArrayBuffer) => Promise<string>;
};

const fields = ['x', 'y', 'z', 'f_dc_0', 'f_dc_1', 'f_dc_2',
  ...Array.from({length: 9}, (_, i) => 'f_rest_' + i),
  'opacity', 'scale_0', 'scale_1', 'scale_2', 'rot_0', 'rot_1', 'rot_2', 'rot_3'];
const stride = fields.length * 4;

function header(n: number) {
  const ascii = 'ply\nformat binary_little_endian 1.0\nelement vertex ' + n + '\n' +
    fields.map(f => 'property float ' + f + '\n').join('') + 'end_header\n';
  return Uint8Array.from(ascii.split(''), c => c.charCodeAt(0));
}

async function verify(data: ArrayBuffer, ref: Digest, hash: Input['sha256']) {
  if (ref.bytes !== data.byteLength || !/^[a-f0-9]{64}$/.test(ref.sha256) ||
      await hash(data) !== ref.sha256) throw new Error('Invalid master payload');
}

// Studio samples each layer independently. Stratify over the entire cloud, so
// trailing oral and groom layers survive. Only expand tangents of flat discs.
async function reduce(device: GPUDevice, bytes: Uint8Array, count: number, budget: number) {
  const size = budget * stride;
  if (bytes.byteLength > Math.min(device.limits.maxStorageBufferBindingSize, device.limits.maxBufferSize))
    throw new RangeError('Master exceeds device buffer limits');

  const root = tgpu.initFromDevice({device});
  const allocated: GPUBuffer[] = [];
  try {
    const src = root.createReadonly(d.arrayOf(d.u32, count * 23));
    const input = root.unwrap(src.buffer);
    allocated.push(input);
    const dst = root.createMutable(d.arrayOf(d.u32, budget * 23));
    const output = root.unwrap(dst.buffer);
    allocated.push(output);
    const staging = device.createBuffer({size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ});
    allocated.push(staging);
    const compute = tgpu.computeFn({
      in: {id: d.builtin.globalInvocationId}, workgroupSize: [64],
    })(`{
      let i = id.x;
      if (i >= ${budget}u) { return; }
      let srcBase = min(u32((f32(i) + 0.5) * ${count}.0 / ${budget}.0), ${count - 1}u) * 23u;
      let dstBase = i * 23u;
      for (var j = 0u; j < 23u; j++) { dst[dstBase+j] = src[srcBase+j]; }
      let x = bitcast<f32>(src[srcBase+16u]);
      let y = bitcast<f32>(src[srcBase+17u]);
      let z = bitcast<f32>(src[srcBase+18u]);
      if (abs(x-y) < 0.001 && z < x - 0.5) {
        let expansion = 0.5 * log(${count}.0 / ${budget}.0);
        dst[dstBase+16u] = bitcast<u32>(x + expansion);
        dst[dstBase+17u] = bitcast<u32>(y + expansion);
      }
    }`).$uses({src, dst});
    const pipeline = root.createComputePipeline({compute});
    await pipeline.initAsync();
    device.queue.writeBuffer(input, 0, bytes.buffer as ArrayBuffer, bytes.byteOffset, bytes.byteLength);
    pipeline.dispatchWorkgroups(Math.ceil(budget / 64));
    const encoder = device.createCommandEncoder();
    encoder.copyBufferToBuffer(output, 0, staging, 0, size);
    device.queue.submit([encoder.finish()]);
    await staging.mapAsync(GPUMapMode.READ);
    const prefix = header(budget);
    const result = new Uint8Array(prefix.length + size);
    result.set(prefix);
    result.set(new Uint8Array(staging.getMappedRange()), prefix.length);
    staging.unmap();
    return result.buffer;
  } finally {
    for (const buffer of allocated) buffer.destroy();
    root.destroy();
  }
}

/** Opt-in for verified Studio v1 exports only. Pass the result to loadHeadAvatar.
 * Never persist the derived fields as the master or reuse a dynamic index. */
export async function prepareHeadForBudget<T extends Input>(device: GPUDevice, input: T): Promise<T> {
  const {manifest: m, splatBudget: budget, splats, rig, sha256} = input;
  const count = m.splatCount;
  if (m.version !== 1 || m.format !== 'ply' || m.shDegree !== 1 || m.upAxis !== 'y-up' ||
      m.dynamic !== undefined || !Number.isInteger(count) || count < 1024 || count > 400000 ||
      !Number.isSafeInteger(budget) || budget < 1024) throw new Error('Unsupported Studio head or budget');
  if (count <= budget) return input;
  const prefix = header(count);
  const data = new Uint8Array(splats);
  if (data.length !== prefix.length + count * stride || !prefix.every((v,i) => data[i] === v))
    throw new Error('Expected Studio binary PLY layout');
  await Promise.all([verify(splats, m.splats, sha256), verify(rig, m.rig, sha256)]);
  const reduced = await reduce(device, data.subarray(prefix.length), count, budget);
  const digest = {bytes: reduced.byteLength, sha256: await sha256(reduced)};
  return {...input, splats: reduced, manifest: {...m, splats: digest, splatCount: budget}};
}

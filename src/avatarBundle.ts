import { manifestRules, type AvatarManifest, type Payload } from './avatarManifest';
import type { GaussianScene } from './specs/GaussianScene.nitro';
import type { GnmRig } from './specs/GnmRig.nitro';
import { loadPair } from './loadPair';

export interface BundleSource {
  /** UTF-8 manifest, bounded by the transport before decoding. */
  manifest: string;
  /** Return an owned buffer. Reject symlinks, redirects outside the root and excess bytes. */
  read(path: string, expectedBytes: number): Promise<ArrayBuffer>;
  /** Platform SHA-256, lowercase hexadecimal. */
  sha256(bytes: ArrayBuffer): Promise<string>;
}

export type BundleTarget = keyof AvatarManifest['targets'];

type Rule = {
  $ref?: string; type?: string; enum?: readonly unknown[]; pattern?: string;
  minimum?: number; maximum?: number; minLength?: number; maxLength?: number;
};
type Definition = { required: readonly string[]; properties: Record<string, Rule> };
const rules: Record<string, Definition> = manifestRules;
function requireValid(ok: unknown, field: string): asserts ok {
  if (!ok) throw new Error('Invalid Avatar Bundle: ' + field);
}

// Only the closed subset emitted by generate.mjs is accepted here.
function validate(value: unknown, name: string, path: string): void {
  const def = rules[name];
  requireValid(def && value && typeof value === 'object' && !Array.isArray(value), path);
  for (const key of def.required) requireValid(Object.prototype.hasOwnProperty.call(value, key), path+'.'+key);
  for (const [key, v] of Object.entries(value as Record<string, unknown>)) {
    const p = path+'.'+key;
    const rule = def.properties[key];
    requireValid(rule && Object.prototype.hasOwnProperty.call(def.properties, key), p);
    if (rule.$ref) validate(v, rule.$ref.slice(8), p);
    else if (rule.type === 'string') {
      requireValid(typeof v === 'string' && v.trim() && v.length <= rule.maxLength!, p);
      if (rule.pattern) requireValid(new RegExp(rule.pattern).test(v), p);
    } else {
      requireValid(typeof v === 'number' && Number.isFinite(v), p);
      if (rule.type === 'integer') requireValid(Number.isInteger(v) && v >= rule.minimum! && v <= rule.maximum!, p);
    }
    if (rule.enum) requireValid(rule.enum.includes(v), p);
  }
}

export function parseAvatarManifest(json: string): AvatarManifest {
  requireValid(json.length <= 65536, 'manifest size');
  const m = JSON.parse(json) as AvatarManifest;
  validate(m, 'AvatarManifest', 'manifest');
  const { visionOS27: apple, androidXR: xr, standalone: phone } = m.targets;
  requireValid(apple.backend === 'realitykit' && apple.bufferPadding === 256 &&
    xr.backend === 'openxr-vulkan' && (phone.backend === 'metal' || phone.backend === 'vulkan'), 'backend');
  for (const t of [apple, xr, phone]) requireValid(t.splatBudget > 0, 'splatBudget');
  const {x,y,z,w} = m.alignment.rotation;
  requireValid(m.alignment.scale > 0 && Math.abs(Math.hypot(x,y,z,w)-1) < 1e-5, 'alignment');
  requireValid(Boolean(m.refresh.sums) === Boolean(m.refresh.decoderSha256), 'refresh');
  requireValid(m.splatCount > 0, 'splatCount');
  const d = m.dynamic;
  if (d) {
    requireValid(d.rank && d.width && d.height && d.width*d.height <= 16777216, 'dynamic dimensions');
    requireValid(d.index.bytes === m.splatCount*4 && d.basis.bytes === d.rank*d.width*d.height*7*4, 'dynamic layout');
  }
  return m;
}

export async function ingestAvatarBundle(
  source: BundleSource, target: BundleTarget, scenes: Pick<typeof GaussianScene,'load'>,
  rigs: Pick<typeof GnmRig,'load'>, deviceBudget?: number,
) {
  const manifest = parseAvatarManifest(source.manifest);
  const policy = manifest.targets[target];
  const cap = { visionOS27:150000, androidXR:300000, standalone:400000 }[target];
  requireValid(policy && Number.isInteger(deviceBudget ?? cap) && (deviceBudget ?? cap) > 0, 'device budget');
  if (manifest.splatCount > Math.min(policy.splatBudget, cap, deviceBudget ?? cap)) {
    throw new RangeError('Avatar exceeds splatBudget. Select a smaller variant or authorized streaming.');
  }
  requireValid(manifest.shDegree >= policy.shDegree, 'target SH degree');
  let total = 0;
  async function read(path: string, asset: Payload) {
    total += asset.bytes;
    requireValid(asset.bytes > 0 && total <= 512 * 1024 * 1024, 'payload size');
    const data = await source.read(path, asset.bytes);
    requireValid(data.byteLength === asset.bytes, path+' length');
    requireValid(await source.sha256(data) === asset.sha256, path+' checksum');
    return data;
  }
  const cloud = await read('splats.'+manifest.format, manifest.splats);
  const pack = await read('rig.gnmpack', manifest.rig);
  if (manifest.refresh.sums) await read('refresh/sums.bin', manifest.refresh.sums);
  if (manifest.faceTracks) await read('face_tracks.bin', manifest.faceTracks);
  const d = manifest.dynamic;
  let dynamic: { index: ArrayBuffer; basis: ArrayBuffer; graph?: ArrayBuffer } | undefined;
  if (d) {
    const index = await read('dynamic/index.bin', d.index);
    const basis = await read('dynamic/basis.bin', d.basis);
    const graph = d.graph ? await read('dynamic/model.onnx',d.graph) : undefined;
    dynamic = { index, basis, graph };
  }
  // No per-frame JS, no evaluation of optional graphs. All decoding and binding stay in Nitro.
  return loadPair(
    scenes.load(cloud, { format: manifest.format, upAxis: manifest.upAxis }), rigs.load(pack),
    async (scene, rig) => {
      requireValid(scene.skippedCount === 0 && scene.splatCount === manifest.splatCount &&
        scene.shDegree === manifest.shDegree, 'decoded cloud');
      const binding = await scene.bindToRig(rig, manifest.alignment);
      return { scene, rig, binding, manifest, maxDistance: binding.maxDistanceM, dynamic };
    },
  );
}

import type { HeadBundleInput } from './AvatarStudio';

type Asset = 'manifest.json' | 'splats.ply' | 'rig.gnmpack';

/** Supply a private HTTPS transport bound to one approved avatar.
 * Enforce maxBytes while streaming and reject redirects before forwarding credentials.
 * Pass the result to loadHeadAvatar for integrity checks and Nitro binding.
 */
export async function fetchApprovedAvatar(
  read: (asset: Asset, maxBytes: number) => Promise<ArrayBuffer>,
  splatBudget: number,
  sha256: HeadBundleInput['sha256'],
): Promise<HeadBundleInput> {
  const bytes = await read('manifest.json', 65536);
  if (bytes.byteLength > 65536) throw new Error('Oversize manifest');
  // Decode the UTF-8 manifest without requiring a browser TextDecoder global.
  const encoded = Array.from(new Uint8Array(bytes), b => '%' + b.toString(16).padStart(2, '0')).join('');
  const manifest: HeadBundleInput['manifest'] = JSON.parse(decodeURIComponent(encoded));
  if (manifest.version !== 1 || manifest.format !== 'ply' || manifest.upAxis !== 'y-up' ||
      manifest.shDegree !== 1 || manifest.dynamic !== undefined ||
      !Number.isSafeInteger(splatBudget) || !Number.isSafeInteger(manifest.splatCount) ||
      manifest.splatCount < 1 || manifest.splatCount > splatBudget) {
    throw new Error('Unsupported or over-budget avatar');
  }
  for (const ref of [manifest.splats, manifest.rig]) {
    if (!Number.isSafeInteger(ref.bytes) || ref.bytes < 1 || ref.bytes > 256 * 1024 * 1024 ||
        !/^[a-f0-9]{64}$/.test(ref.sha256)) throw new Error('Invalid avatar asset');
  }
  const splats = await read('splats.ply', manifest.splats.bytes);
  if (splats.byteLength !== manifest.splats.bytes) throw new Error('Wrong splat size');
  const rig = await read('rig.gnmpack', manifest.rig.bytes);
  if (rig.byteLength !== manifest.rig.bytes) throw new Error('Wrong rig size');
  return { manifest, splats, rig, splatBudget, sha256 };
}

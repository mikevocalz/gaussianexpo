# Optional avatar preparation with React Native WebGPU

Use this package only for GaussianExpo Studio v1 baked Head exports. Studio
randomly samples contiguous face, oral and optional groom layers. A compute
pass takes a stratified subset across all layers, widening flat discs along
their tangent axes to approximate the original surface coverage. This is a
lossy level of detail. It can soften thin strands and facial detail. Do not
apply it to spatially sorted assets, indexed dynamic residuals or arbitrary PLYs.

This package is not on npm yet. Pack it with `npm pack --workspace @gaussianexpo/avatar-gpu`
from the repository root, install the tarball in a native host, and install
react-native-webgpu 1.0.0 and its React Native peers. Rebuild the native app.
Use the standard GPUDeviceProvider from react-native-webgpu once at the root.
The optional module uses TypeGPU 0.12.12 with a WGSL function body, so it does
not need a Babel transform or a WebView.

```ts
import { useMainDevice } from 'react-native-webgpu'
import { Avatar, type AvatarManifest } from 'gaussianexpo'
import { loadBudgetedHead } from '@gaussianexpo/avatar-gpu/native'

type Head = { manifest: AvatarManifest; splats: ArrayBuffer; rig: ArrayBuffer; splatBudget: number;
  sha256: (data: ArrayBuffer) => Promise<string> }

const load = (head: Head) => Avatar.load(
  { manifest: JSON.stringify(head.manifest),
    read: async path => (path === 'rig.gnmpack' ? head.rig : head.splats) },
  { target: 'standalone', maxSplatCount: head.splatBudget },
)

export function useLoadParticipant() {
  const {device} = useMainDevice()
  return (head: Head, maxDawnBytes: number) => {
    if (head.manifest.splatCount <= head.splatBudget) return load(head)
    if (!device) throw new Error('Wait for the WebGPU device or load a smaller bundle')
    return loadBudgetedHead(device, head, load, maxDawnBytes)
  }
}
```

Call on participant admission, never per frame. Supply a verified private
manifest, both payloads and a SHA-256 function: the reducer checks the master
digests before reducing and writes the digest of the derived cloud. Keep input
buffers immutable until the promise resolves. Serialize admissions and
apportion the scene budget across visible participants. Cache the result per
participant, master digest and budget. Prefer precomputed variants on
low-memory devices.

getGpuMemory samples Dawn resources once. The check adds input, output and
staging bytes. It excludes allocator overhead, CPU memory, native wgpu and
other apps, so leave headroom. At 400k to 150k the three GPU buffers use
about 64.4 MB. One mapped copy returns the derived PLY, which `Avatar.load`
verifies against the new digest and binds to the unchanged rig.
Sorting, animation, spatial audio and rendering keep their existing owners.
No GPU device or buffers are shared with Rust. The original backend and
full-size loader are unchanged. This is opt-in and not wired to a running call.

`npm run test:js` at the repository root runs this package's tests. Set
REQUIRE_GPU=1 on a Vulkan runner to fail when no adapter is available.
CPU validation covers malformed input. The Dawn test dispatches the actual
kernel with synthetic records and checks the resulting PLY and master hash.

TODO(EXTERNAL) Measure cold load, peak memory, frame times and visual fidelity
on physical Metal and Vulkan targets with two speaking avatars. The optional
module requires native WebGPU support on the host. A software Vulkan run
verifies compute behavior only.

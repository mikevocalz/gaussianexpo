import { getGpuMemory } from 'react-native-webgpu';
import { prepareHeadForBudget } from './index';

/** Supply the device from useMainDevice, and a `load` that serves the bundle to Avatar.load.
 * Cap live Dawn resource bytes separately from native renderer memory.
 */
export async function loadBudgetedHead<T extends Parameters<typeof prepareHeadForBudget>[1], R>(
  device: GPUDevice, input: T, load: (head: T) => Promise<R>, maxDawnBytes: number,
): Promise<R> {
  if (input.manifest.splatCount <= input.splatBudget) return load(input);
  if (!Number.isSafeInteger(maxDawnBytes) || maxDawnBytes <= 0) throw new RangeError('Invalid memory limit');
  const live = getGpuMemory(device);
  const required = input.splats.byteLength + 2 * input.splatBudget * 92;
  if (!live || live.buffers + live.textures + required > maxDawnBytes) {
    throw new RangeError('Insufficient Dawn budget. Supply a precomputed head level.');
  }
  return load(await prepareHeadForBudget(device, input));
}

import plan from './plan.json' with { type: 'json' };

export const photos = plan.photos as [string, string, number][];
export const cues = plan.video as [number, string, number][];
export const slots = [...photos.map(([id]) => id), 'video'];
export function cueAt(elapsedMs: number) {
  return cues.findLastIndex(([start]) => start * 1000 <= elapsedMs);
}
export function endpoint(url: string) {
  if (!/^https:\/\/[a-z0-9.-]+(:\d+)?\/?$/i.test(url))
    throw Error('Use the private HTTPS origin only.');
  return url.replace(/\/$/, '');
}
export function nextSlot(files: Record<string, string>) {
  return slots.findIndex((id) => !files[id]);
}

import { Shown } from '../ui/messages.ts';

export const review = [
  'Same person, lighting, skin tone, hairstyle and clothing across views',
  'Both ears and lobes, hairline, braids or hair, crown and nape in frame',
  'Clear eyelids, lashes, iris motion and blinks without glare or obstructions',
  'Lips, visible teeth, tongue and moving jaw match the recording',
  'Chin and beard follow the jaw without spilling onto the neck or shirt',
];
export function endpoint(url: string) {
  if (!/^https:\/\/[a-z0-9.-]+(:\d+)?\/?$/i.test(url))
    throw new Shown('Enter your server as an HTTPS address, such as https://studio.example.org.');
  return url.replace(/\/$/, '');
}
export function approved(checks: boolean[], ready: boolean) {
  return ready && checks.length === review.length && checks.every(Boolean);
}

/** An error whose message was written for the person using the app, so it can be shown as is. */
export class Shown extends Error {
  override name = 'Shown';
}

/** A response from the receiver or Studio that was not 2xx. */
export class HttpError extends Error {
  override name = 'HttpError';
  readonly status: number;
  constructor(status: number) {
    super(`HTTP ${status}`);
    this.status = status;
  }
}

const native: Record<string, string> = {
  E_GPU_LOST: 'The graphics system stopped responding. Close this screen and open it again.',
  E_CLOUD_TOO_LARGE: 'This persona is too detailed for this device.',
  E_ASSET_READ: "Couldn't download the persona's files. Check your connection and try again.",
  E_HASH_MISMATCH: "The persona's files arrived damaged. Try again.",
  E_MANIFEST_INVALID: "This persona's files are damaged or from an unsupported version. Create it again.",
  E_FILE_INVALID: "This persona's files are damaged or from an unsupported version. Create it again.",
  E_PROFILE_UNSUPPORTED: "This persona's files are damaged or from an unsupported version. Create it again.",
};

function http(status: number): string | undefined {
  if (status === 401 || status === 403) return "The server didn't accept your key. Check it and connect again.";
  if (status === 404) return 'The server no longer has this. Refresh and try again.';
  if (status === 413) return 'These photos are too large for the server. Choose smaller ones.';
  if (status >= 500) return 'The server had a problem. Try again in a moment.';
  return undefined;
}

/**
 * The sentence to show for `error`. Only {@linkcode Shown} messages pass through; everything else
 * maps by native error code, HTTP status, timeout or network failure, and then to `fallback`.
 * Raw messages never reach the screen.
 */
export function describe(error: unknown, fallback: string, code: (error: unknown) => string | undefined): string {
  if (error instanceof Shown) return error.message;
  if (error instanceof HttpError) return http(error.status) ?? fallback;
  const name = error instanceof Error ? error.name : '';
  if (name === 'AbortError' || name === 'TimeoutError') return 'That took too long. Check your connection and try again.';
  if (error instanceof TypeError && /network request failed|failed to fetch/i.test(error.message)) {
    return "Can't reach the server. Check your connection and the server address.";
  }
  return native[code(error) ?? ''] ?? fallback;
}

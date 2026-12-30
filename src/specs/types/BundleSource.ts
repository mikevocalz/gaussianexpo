/**
 * Supplies the bytes of one Avatar Bundle v1 to {@linkcode Avatar.load}. Integrity, profile and
 * budget checks happen natively, so the app only moves bytes.
 */
export interface BundleSource {
  /** The bundle's `manifest.json`, decoded as UTF-8. */
  manifest: string;
  /**
   * Resolves with the asset at `path`, which is a manifest-relative name such as `splats.ply`.
   * Reject if the transport cannot deliver exactly `expectedBytes` bytes.
   */
  read: (path: string, expectedBytes: number) => Promise<ArrayBuffer>;
}

interface Disposable {
  dispose(): void;
}

/**
 * Waits for a scene and a rig that load in parallel, then runs `use` with both.
 * If either load, or `use`, fails, every object that did load is disposed before the error is rethrown.
 */
export async function loadPair<S extends Disposable, R extends Disposable, T>(
  scene: Promise<S>,
  rig: Promise<R>,
  use: (scene: S, rig: R) => Promise<T>,
): Promise<T> {
  const [s, r] = await Promise.allSettled([scene, rig]);
  if (s.status === 'fulfilled' && r.status === 'fulfilled') {
    try {
      return await use(s.value, r.value);
    } catch (error) {
      s.value.dispose();
      r.value.dispose();
      throw error;
    }
  }
  if (s.status === 'fulfilled') s.value.dispose();
  if (r.status === 'fulfilled') r.value.dispose();
  throw s.status === 'rejected' ? s.reason : (r as PromiseRejectedResult).reason;
}

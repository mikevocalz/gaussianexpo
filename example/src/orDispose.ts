/** Runs `body`. If it fails, disposes `objects` before rethrowing, so nothing native is leaked. */
export async function orDispose<T>(objects: readonly { dispose(): void }[], body: () => Promise<T>): Promise<T> {
  try {
    return await body();
  } catch (error) {
    for (const object of objects) object.dispose();
    throw error;
  }
}

/** Disposes the scene and rig of a loaded avatar, if there is one. */
export function release(avatar?: { scene: { dispose(): void }; rig: { dispose(): void } }) {
  avatar?.scene.dispose();
  avatar?.rig.dispose();
}

import type { ViewProps } from 'react-native';
import type { GaussianScene } from './specs/GaussianScene.nitro';
import { NativeGaussianViewComponent } from './specs/NativeGaussianView.nitro';
import type { Camera } from './specs/types/Camera';
import type { Color } from './specs/types/Color';

type AccessibilityProps = {
  [Key in keyof ViewProps as Key extends `accessib${string}` | `aria-${string}` | 'role' ? Key : never]: ViewProps[Key];
};

/** Props of {@linkcode GaussianView}: the scene, camera, background and callbacks, plus `style`, `testID` and every accessibility prop. */
export interface GaussianViewProps extends Pick<ViewProps, 'style' | 'testID'>, AccessibilityProps {
  /** The scene to draw. The view is transparent without one. */
  scene?: GaussianScene;
  /** Frames the whole scene from the front if left out. */
  camera?: Camera;
  /** Drawn behind the splats. Transparent if left out. */
  background?: Color;
  /** Called after the first frame of each scene. */
  onReady?: () => void;
  /**
   * Called when the scene or camera cannot be used, or when the GPU fails.
   * Read the cause with `getGaussianErrorCode(error)`. The view recovers from one GPU failure by
   * itself; `E_GPU_LOST` means that failed too, and the view stays blank until `scene` changes.
   */
  onError?: (error: Error) => void;
}

/**
 * Draws a scene with Metal or Vulkan. Give it an `accessibilityLabel` that describes the persona,
 * because screen readers cannot see the splats.
 */
export function GaussianView({ scene, ...props }: GaussianViewProps) {
  return <NativeGaussianViewComponent {...props} sceneId={scene?.id} />;
}

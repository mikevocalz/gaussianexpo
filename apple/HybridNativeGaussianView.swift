import NitroModules
import UIKit

final class HybridNativeGaussianView: HybridNativeGaussianViewSpec {
  let view: GaussianMetalView = MainActor.assumeIsolated { GaussianMetalView() }

  var sceneId: Double?
  var camera: Camera?
  var background: Color?
  var onReady: (any Callback<(), Void>)?
  var onError: (any Callback<(any Error), Void>)?

  func afterUpdate() {
    MainActor.assumeIsolated { [view, sceneId, camera, background, onReady, onError] in
      view.renderer.update(
        scene: sceneId.map { UInt32($0) } ?? 0,
        camera: camera,
        background: background,
        onReady: onReady,
        onError: onError
      )
    }
  }
}

import GaussianEngine
import NitroModules
import QuartzCore
import os

/// Draws one Metal layer on its own queue, so sorting and uploading splats never block the UI.
///
/// `@unchecked Sendable`: every property without a lock is only used on `queue`.
final class LayerRenderer: @unchecked Sendable {
  private let queue = DispatchQueue(label: "com.gaussianexpo.renderer", qos: .userInteractive)
  private let isDrawing = OSAllocatedUnfairLock(initialState: false)

  /// Nil if the GPU could not be opened or has failed. Every engine call is then skipped.
  private var view: OpaquePointer?
  /// Kept until JavaScript has set `onError`.
  private var creationError: RuntimeError?
  private var scene: UInt32 = 0
  private var awaitsFirstFrame = false
  private var onReady: (any Callback<(), Void>)?
  private var onError: (any Callback<(any Error), Void>)?

  init(layer: CAMetalLayer) {
    nonisolated(unsafe) let layer = layer
    queue.async { [self] in
      view = gaussian_view_create_metal(Unmanaged.passUnretained(layer).toOpaque())
      if view == nil {
        creationError = RuntimeError(String(cString: gaussian_last_error()))
      }
    }
  }

  deinit {
    gaussian_view_destroy(view)
  }

  func resize(width: UInt32, height: UInt32) {
    queue.async { [self] in
      guard let view else { return }
      report(gaussian_view_resize(view, width, height))
    }
  }

  func update(
    scene: UInt32,
    camera: Camera?,
    onReady: (any Callback<(), Void>)?,
    onError: (any Callback<(any Error), Void>)?
  ) {
    queue.async { [self] in
      self.onReady = onReady
      self.onError = onError
      if let error = creationError, let onError {
        creationError = nil
        onError(error)
      }
      guard let view else { return }
      if self.scene != scene {
        self.scene = scene
        awaitsFirstFrame = report(gaussian_view_set_scene(view, scene)) && scene != 0
      }
      setCamera(camera, on: view)
    }
  }

  /// Draws on the queue. Does nothing if the previous frame is still being drawn.
  func drawFrame() {
    let isBusy = isDrawing.withLock { isDrawing in
      defer { isDrawing = true }
      return isDrawing
    }
    guard !isBusy else { return }
    queue.async { [self] in
      defer { isDrawing.withLock { $0 = false } }
      guard let view else { return }
      switch gaussian_view_render(view) {
      case GaussianFrame_Presented where awaitsFirstFrame:
        awaitsFirstFrame = false
        onReady?()
      case GaussianFrame_Failed:
        let error = RuntimeError(String(cString: gaussian_last_error()))
        gaussian_view_destroy(view)
        self.view = nil
        onError?(error)
      default:
        break
      }
    }
  }

  private func setCamera(_ camera: Camera?, on view: OpaquePointer) {
    guard let camera else {
      report(gaussian_view_set_camera(view, nil))
      return
    }
    var engineCamera = GaussianCamera(
      eye: (Float(camera.position.x), Float(camera.position.y), Float(camera.position.z)),
      target: (Float(camera.target.x), Float(camera.target.y), Float(camera.target.z)),
      up: (0, 1, 0),
      vertical_fov: Float(camera.verticalFov),
      near: Float(camera.near),
      far: Float(camera.far)
    )
    report(gaussian_view_set_camera(view, &engineCamera))
  }

  /// Returns whether the call worked. Must directly follow the call that returned `status`.
  @discardableResult
  private func report(_ status: GaussianStatus) -> Bool {
    guard status != GaussianStatus_Ok else { return true }
    onError?(RuntimeError(String(cString: gaussian_last_error())))
    return false
  }
}

import QuartzCore
import UIKit

/// Hosts the engine's Metal layer and asks for a frame on each display refresh.
final class GaussianMetalView: UIView {
  override class var layerClass: AnyClass { CAMetalLayer.self }

  private(set) lazy var renderer = LayerRenderer(layer: layer as! CAMetalLayer)
  private var displayLink: CADisplayLink?

  override init(frame: CGRect) {
    super.init(frame: frame)
    isOpaque = false
    layer.isOpaque = false
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) is not supported")
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    let scale = window?.screen.scale ?? traitCollection.displayScale
    contentScaleFactor = scale
    renderer.resize(width: UInt32(bounds.width * scale), height: UInt32(bounds.height * scale))
  }

  /// A display link retains its target, so it only runs while the view is in a window.
  override func didMoveToWindow() {
    super.didMoveToWindow()
    displayLink?.invalidate()
    displayLink = nil
    if window != nil {
      let link = CADisplayLink(target: self, selector: #selector(drawFrame))
      link.add(to: .main, forMode: .common)
      displayLink = link
      setNeedsLayout()
    }
  }

  @objc private func drawFrame() {
    renderer.drawFrame()
  }
}

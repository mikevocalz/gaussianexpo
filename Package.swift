// SwiftPM manifest for SDK 59 native module integration.
// Rust static-library linkage is added with the renderer integration milestone,
// when per-platform XCFramework artifacts and build scripts are present.
import PackageDescription

let package = Package(
  name: "GaussianExpo",
  platforms: [.iOS(.v15)],
  products: [.library(name: "GaussianExpo", targets: ["GaussianExpo"])],
  dependencies: [
    .package(url: "https://github.com/expo/expo.git", from: "59.0.0")
  ],
  targets: [
    .target(
      name: "GaussianExpo",
      dependencies: [.product(name: "ExpoModulesCore", package: "expo")],
      path: "ios"
    )
  ]
)

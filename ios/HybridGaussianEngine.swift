import Foundation
import NitroModules

/// Nitro v1 HybridObject. Rust C ABI linkage is isolated behind this adapter.
final class HybridGaussianEngine: HybridGaussianEngineSpec {
  func getAbiVersion() throws -> Double {
    // Replaced with gaussian_engine_abi_version() when the Rust static library
    // is linked by the platform build scripts.
    return 1
  }

  func getSplatCount(handle: Double) throws -> Double {
    // Handle validation and Rust FFI dispatch are implemented in the native
    // engine-linking milestone; never fabricate a count for an unknown handle.
    throw GaussianEngineError.notLinked
  }

  func createCloud() throws -> Double {
    throw GaussianEngineError.notLinked
  }

  func destroyCloud(handle: Double) throws {
    throw GaussianEngineError.notLinked
  }
}

private enum GaussianEngineError: Error {
  case notLinked
}

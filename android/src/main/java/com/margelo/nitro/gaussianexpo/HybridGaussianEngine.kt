package com.margelo.nitro.gaussianexpo

import androidx.annotation.Keep
import com.facebook.proguard.annotations.DoNotStrip

/**
 * Nitro v1 HybridObject. Rust C ABI linkage is isolated behind this adapter.
 * The methods fail closed until the Rust library is packaged for this ABI.
 */
@DoNotStrip
@Keep
class HybridGaussianEngine : HybridGaussianEngineSpec() {
  override fun getAbiVersion(): Double = 1.0

  override fun getSplatCount(handle: Double): Double {
    throw IllegalStateException("Rust Gaussian core is not linked into this Android build yet")
  }

  override fun createCloud(): Double {
    throw IllegalStateException("Rust Gaussian core is not linked into this Android build yet")
  }

  override fun destroyCloud(handle: Double) {
    throw IllegalStateException("Rust Gaussian core is not linked into this Android build yet")
  }
}

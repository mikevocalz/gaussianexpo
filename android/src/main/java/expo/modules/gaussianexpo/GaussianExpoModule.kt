package expo.modules.gaussianexpo

import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

class GaussianExpoModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("GaussianExpo")

    Function("getEngineInfo") {
      mapOf(
        "name" to "GaussianExpo",
        "engine" to "Rust",
        "abiVersion" to 1,
        "rustCoreLinked" to false,
        "rendererStatus" to "not-integrated",
        "expoSdk" to 59
      )
    }
  }
}

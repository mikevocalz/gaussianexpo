import ExpoModulesCore

public final class GaussianExpoModule: Module {
  public func definition() -> ModuleDefinition {
    Name("GaussianExpo")

    Function("getEngineInfo") { () -> [String: Any] in
      [
        "name": "GaussianExpo",
        "engine": "Rust",
        "abiVersion": 1,
        "rendererStatus": "not-integrated",
        "expoSdk": 59
      ]
    }
  }
}

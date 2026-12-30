#pragma once

#include <GaussianEngine/gaussian_engine.h>
#include <GaussianExpo/HybridGaussianSceneSpec.hpp>

namespace margelo::nitro::gaussianexpo {

class HybridGaussianScene final : public HybridGaussianSceneSpec {
public:
  HybridGaussianScene(uint32_t scene, const GaussianSceneInfo& info);
  ~HybridGaussianScene() override;

  static Promise<std::shared_ptr<HybridGaussianSceneSpec>> load(const ArrayBuffer& data,
                                                                const std::optional<LoadOptions>& options);

  double getId() override;
  double getSplatCount() override;
  double getSkippedCount() override;
  double getShDegree() override;
  Vector3 getMin() override;
  Vector3 getMax() override;

  Promise<std::shared_ptr<HybridRigBindingSpec>> bindToRig(const std::shared_ptr<HybridGnmRigSpec>& rig,
                                                           const std::optional<Alignment>& alignment) override;

  /// The engine's number for this scene.
  uint32_t scene() const {
    return _scene;
  }

  void dispose() override;
  size_t getExternalMemorySize() noexcept override;

private:
  const uint32_t _scene;
  const GaussianSceneInfo _info;
};

} // namespace margelo::nitro::gaussianexpo

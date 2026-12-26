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

  Promise<double> bindToRig(const std::shared_ptr<HybridGnmRigSpec>& rig,
                            const std::optional<Alignment>& alignment) override;
  void setRegionOpacity(PersonaRegion region, double opacity) override;

  void dispose() override;
  size_t getExternalMemorySize() noexcept override;

private:
  const uint32_t _scene;
  const GaussianSceneInfo _info;
};

} // namespace margelo::nitro::gaussianexpo

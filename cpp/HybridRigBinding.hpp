#pragma once

#include <GaussianEngine/gaussian_engine.h>
#include <GaussianExpo/HybridRigBindingSpec.hpp>

namespace margelo::nitro::gaussianexpo {

class HybridGaussianScene;

class HybridRigBinding final : public HybridRigBindingSpec {
public:
  /// Keeps `scene` alive while JavaScript holds the binding.
  HybridRigBinding(std::shared_ptr<HybridGaussianScene> scene, const GaussianBinding& binding);

  double getMaxDistanceM() override;
  std::vector<PersonaRegion> getAvailableRegions() override;
  bool getIsStale() override;
  void setRegionOpacity(PersonaRegion region, double opacity) override;

private:
  const std::shared_ptr<HybridGaussianScene> _scene;
  const GaussianBinding _binding;
};

} // namespace margelo::nitro::gaussianexpo

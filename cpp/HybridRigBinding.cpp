#include "HybridRigBinding.hpp"
#include "EngineError.hpp"
#include "HybridGaussianScene.hpp"

namespace margelo::nitro::gaussianexpo {

namespace {

constexpr std::pair<PersonaRegion, uint32_t> kRegions[] = {
    {PersonaRegion::BUST, GAUSSIAN_REGION_BUST},
    {PersonaRegion::LEFT_HAND, GAUSSIAN_REGION_LEFT_HAND},
    {PersonaRegion::RIGHT_HAND, GAUSSIAN_REGION_RIGHT_HAND},
};

uint32_t toEngine(PersonaRegion region) {
  for (const auto& [persona, engine] : kRegions) {
    if (persona == region) {
      return engine;
    }
  }
  throw std::invalid_argument("unknown persona region");
}

} // namespace

HybridRigBinding::HybridRigBinding(std::shared_ptr<HybridGaussianScene> scene, const GaussianBinding& binding)
    : _scene(std::move(scene)), _binding(binding) {}

double HybridRigBinding::getMaxDistanceM() {
  return _binding.max_distance;
}

std::vector<PersonaRegion> HybridRigBinding::getAvailableRegions() {
  std::vector<PersonaRegion> regions;
  for (const auto& [persona, engine] : kRegions) {
    if (_binding.regions & (1u << engine)) {
      regions.push_back(persona);
    }
  }
  return regions;
}

bool HybridRigBinding::getIsStale() {
  bool stale = true;
  check(gaussian_scene_binding_is_stale(_scene->scene(), _binding.ticket, &stale));
  return stale;
}

void HybridRigBinding::setRegionOpacity(PersonaRegion region, double opacity) {
  check(gaussian_scene_set_region_opacity(_scene->scene(), _binding.ticket, toEngine(region),
                                          static_cast<float>(opacity)));
}

} // namespace margelo::nitro::gaussianexpo

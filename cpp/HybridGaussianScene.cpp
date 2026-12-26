#include "HybridGaussianScene.hpp"
#include "EngineError.hpp"
#include "HybridGnmRig.hpp"

namespace margelo::nitro::gaussianexpo {

namespace {

uint32_t toEngine(const std::optional<SplatFormat>& format) {
  if (!format.has_value()) {
    return GAUSSIAN_FORMAT_AUTO;
  }
  switch (*format) {
    case SplatFormat::PLY:
      return GAUSSIAN_FORMAT_PLY;
    case SplatFormat::SPZ:
      return GAUSSIAN_FORMAT_SPZ;
    case SplatFormat::SPLAT:
      return GAUSSIAN_FORMAT_SPLAT;
  }
  throw std::invalid_argument("unknown splat format");
}

uint32_t toEngine(PersonaRegion region) {
  switch (region) {
    case PersonaRegion::BUST:
      return GAUSSIAN_REGION_BUST;
    case PersonaRegion::LEFT_HAND:
      return GAUSSIAN_REGION_LEFT_HAND;
    case PersonaRegion::RIGHT_HAND:
      return GAUSSIAN_REGION_RIGHT_HAND;
  }
  throw std::invalid_argument("unknown persona region");
}

GaussianAlignment toEngine(const Alignment& alignment) {
  const auto& [x, y, z, w] = alignment.rotation;
  const auto& [tx, ty, tz] = alignment.translation;
  return GaussianAlignment{
      .scale = static_cast<float>(alignment.scale),
      .rotation = {static_cast<float>(x), static_cast<float>(y), static_cast<float>(z), static_cast<float>(w)},
      .translation = {static_cast<float>(tx), static_cast<float>(ty), static_cast<float>(tz)},
  };
}

/// Approximate engine and GPU memory for one splat, without view-dependent colour.
constexpr size_t kBytesPerSplat = 56 + 48 + 32 + 4;
/// Bytes for one RGB coefficient, in the engine and on the GPU.
constexpr size_t kBytesPerCoefficient = 2 * 3 * 2;

} // namespace

HybridGaussianScene::HybridGaussianScene(uint32_t scene, const GaussianSceneInfo& info) : _scene(scene), _info(info) {}

HybridGaussianScene::~HybridGaussianScene() {
  gaussian_scene_release(_scene);
}

Promise<std::shared_ptr<HybridGaussianSceneSpec>> HybridGaussianScene::load(const ArrayBuffer& data,
                                                                            const std::optional<LoadOptions>& options) {
  const uint32_t format = options.has_value() ? toEngine(options->format) : GAUSSIAN_FORMAT_AUTO;
  const bool isYUp = options.has_value() && options->upAxis == UpAxis::Y_UP;
  const uint32_t axes = isYUp ? GAUSSIAN_AXES_Y_UP : GAUSSIAN_AXES_Y_DOWN;
  // JavaScript buffers are only readable on this thread.
  return Promise<std::shared_ptr<HybridGaussianSceneSpec>>::async([bytes = ArrayBuffer::copy(data), format, axes]() {
    uint32_t scene = 0;
    GaussianSceneInfo info{};
    check(gaussian_scene_load(bytes.data(), bytes.size(), format, axes, &scene, &info));
    return std::make_shared<HybridGaussianScene>(scene, info);
  });
}

double HybridGaussianScene::getId() {
  return _scene;
}

double HybridGaussianScene::getSplatCount() {
  return _info.splat_count;
}

double HybridGaussianScene::getSkippedCount() {
  return _info.skipped_count;
}

double HybridGaussianScene::getShDegree() {
  return _info.sh_degree;
}

Vector3 HybridGaussianScene::getMin() {
  return Vector3(_info.min[0], _info.min[1], _info.min[2]);
}

Vector3 HybridGaussianScene::getMax() {
  return Vector3(_info.max[0], _info.max[1], _info.max[2]);
}

Promise<double> HybridGaussianScene::bindToRig(const std::shared_ptr<HybridGnmRigSpec>& rig,
                                               const std::optional<Alignment>& alignment) {
  auto hybridRig = std::dynamic_pointer_cast<HybridGnmRig>(rig);
  if (hybridRig == nullptr) {
    throw std::invalid_argument("rig was not created by GnmRig.load");
  }
  std::optional<GaussianAlignment> engineAlignment;
  if (alignment.has_value()) {
    engineAlignment = toEngine(*alignment);
  }
  // Both objects are captured so that neither is released while the engine works.
  auto self = shared_cast<HybridGaussianScene>();
  return Promise<double>::async([self, hybridRig, engineAlignment]() -> double {
    float distance = 0;
    const GaussianAlignment* pointer = engineAlignment.has_value() ? &*engineAlignment : nullptr;
    check(gaussian_scene_bind(self->_scene, hybridRig->rig(), pointer, &distance));
    return distance;
  });
}

void HybridGaussianScene::setRegionOpacity(PersonaRegion region, double opacity) {
  check(gaussian_scene_set_region_opacity(_scene, toEngine(region), static_cast<float>(opacity)));
}

void HybridGaussianScene::dispose() {
  gaussian_scene_release(_scene);
}

size_t HybridGaussianScene::getExternalMemorySize() noexcept {
  const size_t bands = _info.sh_degree + 1;
  return _info.splat_count * (kBytesPerSplat + (bands * bands - 1) * kBytesPerCoefficient);
}

} // namespace margelo::nitro::gaussianexpo

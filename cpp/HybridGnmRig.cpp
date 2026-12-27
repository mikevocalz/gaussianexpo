#include "HybridGnmRig.hpp"
#include "EngineError.hpp"

namespace margelo::nitro::gaussianexpo {

namespace {

using SetFloats = GaussianStatus (*)(uint32_t, const float*, size_t);

void setFloats(SetFloats set, uint32_t rig, const ArrayBuffer& values) {
  if (values.size() % sizeof(float) != 0) {
    throw std::invalid_argument("buffer does not hold 32-bit floats");
  }
  check(set(rig, reinterpret_cast<const float*>(values.data()), values.size() / sizeof(float)));
}

} // namespace

HybridGnmRig::HybridGnmRig(uint32_t rig, const GaussianRigInfo& info, size_t fileSize)
    : _rig(rig), _info(info), _fileSize(fileSize) {}

HybridGnmRig::~HybridGnmRig() {
  gaussian_rig_release(_rig);
}

Promise<std::shared_ptr<HybridGnmRigSpec>> HybridGnmRig::load(const ArrayBuffer& data) {
  // JavaScript buffers are only readable on this thread.
  return Promise<std::shared_ptr<HybridGnmRigSpec>>::async([bytes = ArrayBuffer::copy(data)]() {
    uint32_t rig = 0;
    GaussianRigInfo info{};
    check(gaussian_rig_load(bytes.data(), bytes.size(), &rig, &info));
    return std::make_shared<HybridGnmRig>(rig, info, bytes.size());
  });
}

double HybridGnmRig::getIdentityCount() {
  return _info.identity_count;
}

double HybridGnmRig::getExpressionCount() {
  return _info.expression_count;
}

std::vector<std::string> HybridGnmRig::getJointNames() {
  std::vector<std::string> names;
  names.reserve(_info.joint_count);
  char name[64];
  for (uint32_t joint = 0; joint < _info.joint_count; joint++) {
    check(gaussian_rig_joint_name(_rig, joint, name, sizeof(name)));
    names.emplace_back(name);
  }
  return names;
}

void HybridGnmRig::setIdentity(const ArrayBuffer& coefficients) {
  setFloats(gaussian_rig_set_identity, _rig, coefficients);
}

void HybridGnmRig::setExpression(const ArrayBuffer& coefficients) {
  setFloats(gaussian_rig_set_expression, _rig, coefficients);
}

void HybridGnmRig::setRotations(const ArrayBuffer& rotations) {
  setFloats(gaussian_rig_set_rotations, _rig, rotations);
}

void HybridGnmRig::setTranslation(double x, double y, double z) {
  check(gaussian_rig_set_translation(_rig, static_cast<float>(x), static_cast<float>(y), static_cast<float>(z)));
}

void HybridGnmRig::dispose() {
  gaussian_rig_release(_rig);
}

size_t HybridGnmRig::getExternalMemorySize() noexcept {
  return _fileSize;
}

} // namespace margelo::nitro::gaussianexpo

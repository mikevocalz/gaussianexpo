#include "HybridGnmRig.hpp"
#include "EngineError.hpp"

namespace margelo::nitro::gaussianexpo {

namespace {

const float* floats(const ArrayBuffer& values, size_t& count) {
  if (values.size() % sizeof(float) != 0) {
    throw std::invalid_argument("buffer does not hold 32-bit floats");
  }
  count = values.size() / sizeof(float);
  return reinterpret_cast<const float*>(values.data());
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
  size_t count = 0;
  const float* data = floats(coefficients, count);
  check(gaussian_rig_set_identity(_rig, data, count));
}

void HybridGnmRig::commitFrame(const RigFrame& frame) {
  GaussianRigFrame native{};
  if (frame.expression.has_value()) {
    native.expression = floats(*frame.expression, native.expression_length);
  }
  if (frame.rotations.has_value()) {
    native.rotations = floats(*frame.rotations, native.rotations_length);
  }
  float translation[3];
  if (frame.translation.has_value()) {
    translation[0] = static_cast<float>(frame.translation->x);
    translation[1] = static_cast<float>(frame.translation->y);
    translation[2] = static_cast<float>(frame.translation->z);
    native.translation = translation;
  }
  check(gaussian_rig_commit_frame(_rig, &native));
}

void HybridGnmRig::dispose() {
  gaussian_rig_release(_rig);
}

size_t HybridGnmRig::getExternalMemorySize() noexcept {
  return _fileSize;
}

} // namespace margelo::nitro::gaussianexpo

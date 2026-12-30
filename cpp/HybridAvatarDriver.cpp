#include "HybridAvatarDriver.hpp"
#include "EngineError.hpp"
#include "Floats.hpp"
#include <array>
#include <string>
#include <vector>

namespace margelo::nitro::gaussianexpo {

namespace {

const uint8_t* bytes(const ArrayBuffer& values, size_t& count) {
  count = values.size();
  return values.data();
}

std::array<float, 4> quaternion(const Quaternion& q) {
  return {static_cast<float>(q.x), static_cast<float>(q.y), static_cast<float>(q.z), static_cast<float>(q.w)};
}

GaussianHand hand(const HandSample& sample) {
  GaussianHand native{};
  native.orientations = floats(sample.orientations, native.orientations_length);
  native.valid = bytes(sample.orientationValid, native.valid_length);
  return native;
}

GaussianEye eye(const EyeDirection& direction) {
  return {static_cast<float>(direction.yawRadians), static_cast<float>(direction.pitchRadians)};
}

} // namespace

HybridAvatarDriver::HybridAvatarDriver(uint32_t rig, size_t expressionCount, const AvatarDriverOptions& options) {
  GaussianDriverOptions native{};
  if (options.speechTrack.has_value()) {
    native.speech = floats(options.speechTrack->frames, native.speech_length);
    native.speech_frames_per_second = options.speechTrack->framesPerSecond;
    _optionsSize += options.speechTrack->frames.size();
  }
  std::vector<GaussianHandBinding> bindings;
  if (options.handBindings.has_value()) {
    bindings.reserve(options.handBindings->size());
    for (const auto& binding : *options.handBindings) {
      GaussianHandBinding entry{};
      entry.joint = binding.joint.c_str();
      entry.side = binding.side == HandSide::LEFT ? GAUSSIAN_SIDE_LEFT : GAUSSIAN_SIDE_RIGHT;
      entry.source = static_cast<uint32_t>(binding.source);
      entry.parent = static_cast<uint32_t>(binding.parent);
      auto rest = quaternion(binding.rest);
      auto basis = quaternion(binding.basis);
      std::copy(rest.begin(), rest.end(), entry.rest);
      std::copy(basis.begin(), basis.end(), entry.basis);
      bindings.push_back(entry);
    }
    native.hand_bindings = bindings.data();
    native.hand_binding_count = bindings.size();
  }
  std::vector<float> targets;
  if (options.expressionTargets.has_value()) {
    targets.reserve(options.expressionTargets->size() * expressionCount);
    for (size_t index = 0; index < options.expressionTargets->size(); index++) {
      size_t count = 0;
      const float* delta = floats((*options.expressionTargets)[index].delta, count);
      if (count != expressionCount) {
        throw std::invalid_argument("[E_INVALID_ARGUMENT] expressionTargets[" + std::to_string(index) + "].delta has " +
                                    std::to_string(count) + " values, expected " + std::to_string(expressionCount));
      }
      targets.insert(targets.end(), delta, delta + count);
    }
    native.targets = targets.data();
    native.target_count = options.expressionTargets->size();
    _optionsSize += targets.size() * sizeof(float);
  }
  GaussianDriver* driver = nullptr;
  check(gaussian_driver_create(rig, &native, &driver));
  _driver.reset(driver);
}

void HybridAvatarDriver::update(const DriverInput& input) {
  GaussianDriverInput native{};
  native.time_seconds = input.timeSeconds;
  if (input.face.has_value()) {
    native.face_weights = floats(input.face->weights, native.face_weights_length);
    if (input.face->trackedChannels.has_value()) {
      native.face_tracked = bytes(*input.face->trackedChannels, native.face_tracked_length);
    }
  }
  GaussianEye left{};
  GaussianEye right{};
  if (input.gaze.has_value()) {
    if (input.gaze->left.has_value()) {
      left = eye(*input.gaze->left);
      native.left_eye = &left;
    }
    if (input.gaze->right.has_value()) {
      right = eye(*input.gaze->right);
      native.right_eye = &right;
    }
  }
  GaussianHand leftHand{};
  GaussianHand rightHand{};
  if (input.hands.has_value()) {
    if (input.hands->left.has_value()) {
      leftHand = hand(*input.hands->left);
      native.left_hand = &leftHand;
    }
    if (input.hands->right.has_value()) {
      rightHand = hand(*input.hands->right);
      native.right_hand = &rightHand;
    }
  }
  float translation[3];
  if (input.pose.has_value()) {
    const PoseSample& pose = *input.pose;
    if (pose.rotations.has_value()) {
      native.pose_rotations = floats(*pose.rotations, native.pose_rotations_length);
    }
    if (pose.translation.has_value()) {
      translation[0] = static_cast<float>(pose.translation->x);
      translation[1] = static_cast<float>(pose.translation->y);
      translation[2] = static_cast<float>(pose.translation->z);
      native.pose_translation = translation;
    }
    if (pose.expressionWeights.has_value()) {
      native.pose_weights = floats(*pose.expressionWeights, native.pose_weights_length);
    }
  }
  check(gaussian_driver_update(_driver.get(), &native));
}

void HybridAvatarDriver::reset() {
  check(gaussian_driver_reset(_driver.get()));
}

void HybridAvatarDriver::dispose() {
  gaussian_driver_detach(_driver.get());
}

size_t HybridAvatarDriver::getExternalMemorySize() noexcept {
  return _optionsSize;
}

} // namespace margelo::nitro::gaussianexpo

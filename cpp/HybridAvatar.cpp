#include "HybridAvatar.hpp"
#include "EngineError.hpp"

namespace margelo::nitro::gaussianexpo {

namespace {

using AvatarPromise = Promise<std::shared_ptr<HybridAvatarSpec>>;
using Plan = std::shared_ptr<GaussianAvatarPlan>;

uint32_t toEngine(BundleTarget target) {
  switch (target) {
    case BundleTarget::VISIONOS27:
      return GAUSSIAN_TARGET_VISION_OS_27;
    case BundleTarget::ANDROIDXR:
      return GAUSSIAN_TARGET_ANDROID_XR;
    case BundleTarget::STANDALONE:
      return GAUSSIAN_TARGET_STANDALONE;
  }
  throw std::invalid_argument("unknown bundle target");
}

Plan makePlan(const BundleSource& source, const LoadAvatarOptions& options) {
  const auto* manifest = reinterpret_cast<const uint8_t*>(source.manifest.data());
  const double* cap = options.maxSplatCount.has_value() ? &*options.maxSplatCount : nullptr;
  GaussianAvatarPlan* plan = nullptr;
  check(gaussian_avatar_plan(manifest, source.manifest.size(), toEngine(options.target), cap, &plan));
  return Plan(plan, gaussian_avatar_plan_release);
}

GaussianAsset asset(const Plan& plan, uint32_t which) {
  GaussianAsset asset{};
  check(gaussian_avatar_plan_asset(plan.get(), which, &asset));
  return asset;
}

std::string describe(const std::exception_ptr& error) {
  try {
    std::rethrow_exception(error);
  } catch (const std::exception& exception) {
    return exception.what();
  } catch (...) {
    return "unknown error";
  }
}

/// Asks the app for one asset. Call it on the JavaScript thread, where the app's buffer is readable;
/// the result is a native copy.
Promise<ArrayBuffer> read(const BundleSource& source, const GaussianAsset& asset) {
  auto result = Promise<ArrayBuffer>::pending();
  auto fail = [result, path = std::string(asset.path)](const std::exception_ptr& error) {
    result.reject(std::make_exception_ptr(std::runtime_error("[E_ASSET_READ] " + path + ": " + describe(error))));
  };
  try {
    Promise<ArrayBuffer> pending = source.read.callSync(asset.path, asset.bytes);
    // The JavaScript promise settles in a later microtask on this thread, after these listeners exist.
    pending.addOnResolvedListener([result](const ArrayBuffer& buffer) { result.resolve(ArrayBuffer::copy(buffer)); });
    pending.addOnRejectedListener(fail);
  } catch (...) {
    fail(std::current_exception());
  }
  return result;
}

std::shared_ptr<HybridAvatarSpec> build(const Plan& plan, const ArrayBuffer& splats, const ArrayBuffer& rig) {
  GaussianAvatar avatar{};
  check(gaussian_avatar_plan_load(plan.get(), splats.data(), splats.size(), rig.data(), rig.size(), &avatar));
  auto scene = std::make_shared<HybridGaussianScene>(avatar.scene, avatar.scene_info);
  auto hybridRig = std::make_shared<HybridGnmRig>(avatar.rig, avatar.rig_info, rig.size());
  auto binding = std::make_shared<HybridRigBinding>(scene, avatar.binding);
  const auto profile = avatar.profile == GaussianProfile_HeadV4 ? AvatarProfile::HEAD_V4 : AvatarProfile::BODY_V4;
  return std::make_shared<HybridAvatar>(profile, scene, hybridRig, binding);
}

} // namespace

HybridAvatar::HybridAvatar(AvatarProfile profile, std::shared_ptr<HybridGaussianScene> scene,
                           std::shared_ptr<HybridGnmRig> rig, std::shared_ptr<HybridRigBinding> binding)
    : _profile(profile), _scene(std::move(scene)), _rig(std::move(rig)), _binding(std::move(binding)) {}

AvatarPromise HybridAvatar::load(const BundleSource& source, const LoadAvatarOptions& options) {
  Plan plan;
  GaussianAsset splats{};
  GaussianAsset rig{};
  try {
    plan = makePlan(source, options);
    splats = asset(plan, GAUSSIAN_ASSET_SPLATS);
    rig = asset(plan, GAUSSIAN_ASSET_RIG);
  } catch (...) {
    return AvatarPromise::rejected(std::current_exception());
  }
  auto result = AvatarPromise::pending();
  auto reject = [result](const std::exception_ptr& error) { result.reject(std::exception_ptr(error)); };
  // The rig is requested once the cloud has arrived, so a failed read asks for nothing more.
  auto cloud = read(source, splats);
  cloud.addOnRejectedListener(reject);
  cloud.addOnResolvedListener([source, plan, rig, result, reject](const ArrayBuffer& splatBytes) {
    auto pack = read(source, rig);
    pack.addOnRejectedListener(reject);
    pack.addOnResolvedListener([plan, splatBytes, result, reject](const ArrayBuffer& rigBytes) {
      auto built = AvatarPromise::async([plan, splatBytes, rigBytes]() { return build(plan, splatBytes, rigBytes); });
      built.addOnResolvedListener([result](const std::shared_ptr<HybridAvatarSpec>& avatar) {
        result.resolve(std::shared_ptr<HybridAvatarSpec>(avatar));
      });
      built.addOnRejectedListener(reject);
    });
  });
  return result;
}

AvatarProfile HybridAvatar::getProfile() {
  return _profile;
}

std::shared_ptr<HybridGaussianSceneSpec> HybridAvatar::getScene() {
  return _scene;
}

std::shared_ptr<HybridGnmRigSpec> HybridAvatar::getRig() {
  return _rig;
}

std::shared_ptr<HybridRigBindingSpec> HybridAvatar::getBinding() {
  return _binding;
}

std::shared_ptr<HybridAvatarDriverSpec> HybridAvatar::createDriver(const AvatarDriverOptions& options) {
  auto driver =
      std::make_shared<HybridAvatarDriver>(_rig->rig(), static_cast<size_t>(_rig->getExpressionCount()),
                                           _profile == AvatarProfile::HEAD_V4, options);
  _driver = driver;
  return driver;
}

void HybridAvatar::dispose() {
  if (auto driver = _driver.lock()) {
    driver->dispose();
  }
  _scene->dispose();
  _rig->dispose();
}

} // namespace margelo::nitro::gaussianexpo

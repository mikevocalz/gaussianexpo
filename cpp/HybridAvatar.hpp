#pragma once

#include "HybridAvatarDriver.hpp"
#include "HybridGaussianScene.hpp"
#include "HybridGnmRig.hpp"
#include "HybridRigBinding.hpp"
#include <GaussianExpo/HybridAvatarSpec.hpp>

namespace margelo::nitro::gaussianexpo {

class HybridAvatar final : public HybridAvatarSpec {
public:
  HybridAvatar(AvatarProfile profile, std::shared_ptr<HybridGaussianScene> scene, std::shared_ptr<HybridGnmRig> rig,
               std::shared_ptr<HybridRigBinding> binding);

  static Promise<std::shared_ptr<HybridAvatarSpec>> load(const BundleSource& source, const LoadAvatarOptions& options);

  AvatarProfile getProfile() override;
  std::shared_ptr<HybridGaussianSceneSpec> getScene() override;
  std::shared_ptr<HybridGnmRigSpec> getRig() override;
  std::shared_ptr<HybridRigBindingSpec> getBinding() override;
  std::shared_ptr<HybridAvatarDriverSpec> createDriver(const AvatarDriverOptions& options) override;

  void dispose() override;

private:
  const AvatarProfile _profile;
  const std::shared_ptr<HybridGaussianScene> _scene;
  const std::shared_ptr<HybridGnmRig> _rig;
  const std::shared_ptr<HybridRigBinding> _binding;
  /// The last driver created, so that disposing the avatar releases it first.
  std::weak_ptr<HybridAvatarDriver> _driver;
};

} // namespace margelo::nitro::gaussianexpo

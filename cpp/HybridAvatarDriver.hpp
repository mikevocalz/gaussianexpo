#pragma once

#include <GaussianEngine/gaussian_engine.h>
#include <GaussianExpo/AvatarDriverOptions.hpp>
#include <GaussianExpo/HybridAvatarDriverSpec.hpp>
#include <memory>

namespace margelo::nitro::gaussianexpo {

class HybridAvatarDriver final : public HybridAvatarDriverSpec {
public:
  /// Makes the new driver the rig's one writer. Throws `E_RIG_OWNED` if the rig has one.
  /// `openxrFace` says the rig's channels are the 68 OpenXR channels in order (`head-v4`).
  HybridAvatarDriver(uint32_t rig, size_t expressionCount, bool openxrFace, const AvatarDriverOptions& options);

  void update(const DriverInput& input) override;
  void reset() override;

  void dispose() override;
  size_t getExternalMemorySize() noexcept override;

private:
  struct Destroy {
    void operator()(GaussianDriver* driver) const {
      gaussian_driver_destroy(driver);
    }
  };

  std::unique_ptr<GaussianDriver, Destroy> _driver;
  size_t _optionsSize = 0;
};

} // namespace margelo::nitro::gaussianexpo

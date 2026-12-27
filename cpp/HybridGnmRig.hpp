#pragma once

#include <GaussianEngine/gaussian_engine.h>
#include <GaussianExpo/HybridGnmRigSpec.hpp>

namespace margelo::nitro::gaussianexpo {

class HybridGnmRig final : public HybridGnmRigSpec {
public:
  HybridGnmRig(uint32_t rig, const GaussianRigInfo& info, size_t fileSize);
  ~HybridGnmRig() override;

  static Promise<std::shared_ptr<HybridGnmRigSpec>> load(const ArrayBuffer& data);

  uint32_t rig() const {
    return _rig;
  }

  double getIdentityCount() override;
  double getExpressionCount() override;
  std::vector<std::string> getJointNames() override;

  void setIdentity(const ArrayBuffer& coefficients) override;
  void setExpression(const ArrayBuffer& coefficients) override;
  void setRotations(const ArrayBuffer& rotations) override;
  void setTranslation(double x, double y, double z) override;

  void dispose() override;
  size_t getExternalMemorySize() noexcept override;

private:
  const uint32_t _rig;
  const GaussianRigInfo _info;
  const size_t _fileSize;
};

} // namespace margelo::nitro::gaussianexpo

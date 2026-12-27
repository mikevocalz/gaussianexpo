#pragma once

#include <GaussianEngine/gaussian_engine.h>
#include <stdexcept>

namespace margelo::nitro::gaussianexpo {

/// Throws the engine's message if a call failed.
inline void check(GaussianStatus status) {
  if (status != GaussianStatus_Ok) {
    throw std::runtime_error(gaussian_last_error());
  }
}

} // namespace margelo::nitro::gaussianexpo

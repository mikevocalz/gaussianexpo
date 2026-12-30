#pragma once

#include <NitroModules/ArrayBuffer.hpp>
#include <stdexcept>

namespace margelo::nitro::gaussianexpo {

/// Views a buffer of 32-bit floats and stores how many it holds in `count`.
inline const float* floats(const ArrayBuffer& values, size_t& count) {
  if (values.size() % sizeof(float) != 0) {
    throw std::invalid_argument("[E_INVALID_ARGUMENT] buffer does not hold 32-bit floats");
  }
  count = values.size() / sizeof(float);
  return reinterpret_cast<const float*>(values.data());
}

} // namespace margelo::nitro::gaussianexpo

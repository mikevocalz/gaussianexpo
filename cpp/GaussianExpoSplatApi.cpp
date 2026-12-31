#include "GaussianExpoSplatApi.h"

namespace {

constexpr GaussianExpoSplatApi kApi{
    .version = GAUSSIANEXPO_SPLAT_API_VERSION,
    .abi_version = GAUSSIAN_ABI_VERSION,
    .create = gaussian_export_create,
    .write = gaussian_export_write,
    .expression = gaussian_export_expression,
    .invalidate = gaussian_export_invalidate,
    .destroy = gaussian_export_destroy,
    .last_error = gaussian_last_error,
};

} // namespace

extern "C" const GaussianExpoSplatApi* gaussianexpo_splat_api(uint32_t version) {
  return version == GAUSSIANEXPO_SPLAT_API_VERSION ? &kApi : nullptr;
}

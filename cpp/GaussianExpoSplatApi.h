/*
 * Posed splats for a renderer outside GaussianExpo, such as an XR engine's own splat pass.
 *
 * GaussianExpo's engine symbols are private to its shared library, so this one function is the
 * entry point. Find it at run time, so that GaussianExpo stays an optional dependency:
 *
 *   void* library = dlopen("libGaussianExpo.so", RTLD_NOW | RTLD_NOLOAD);   // Android
 *   void* library = RTLD_DEFAULT;                                            // iOS, statically linked
 *   auto get = (GaussianExpoSplatApiGetter)dlsym(library, GAUSSIANEXPO_SPLAT_API_SYMBOL);
 *   const GaussianExpoSplatApi* api = get ? get(GAUSSIANEXPO_SPLAT_API_VERSION) : NULL;
 *
 * A null table means the library is missing or speaks another version. Pass a scene's `id` from
 * JavaScript to `create`. See docs/splat-export.md.
 */
#ifndef GAUSSIANEXPO_SPLAT_API_H
#define GAUSSIANEXPO_SPLAT_API_H

#include "GaussianEngine/gaussian_engine.h"

#define GAUSSIANEXPO_SPLAT_API_VERSION 1
#define GAUSSIANEXPO_SPLAT_API_SYMBOL "gaussianexpo_splat_api"

#ifdef __cplusplus
extern "C" {
#endif

/** The export functions of `gaussian_engine.h`, reachable from outside the library. */
typedef struct GaussianExpoSplatApi {
  /** `GAUSSIANEXPO_SPLAT_API_VERSION` of this table. */
  uint32_t version;
  /** `GAUSSIAN_ABI_VERSION` of the engine behind it. */
  uint32_t abi_version;
  /** `gaussian_export_create`. */
  enum GaussianStatus (*create)(uint32_t scene, struct GaussianSplatExport** out_export, uint32_t* out_splat_count);
  /** `gaussian_export_write`. */
  enum GaussianStatus (*write)(struct GaussianSplatExport* handle, const struct GaussianWorldPlacement* placement,
                               struct GaussianWorldSplat* out, size_t capacity, bool* out_written);
  /** `gaussian_export_expression`: the solved expression, for a renderer that deforms splats itself. */
  enum GaussianStatus (*expression)(const struct GaussianSplatExport* handle, float* out, size_t capacity,
                                    uint32_t* out_count);
  /** `gaussian_export_invalidate`. */
  void (*invalidate)(struct GaussianSplatExport* handle);
  /** `gaussian_export_destroy`. */
  void (*destroy)(struct GaussianSplatExport* handle);
  /** `gaussian_last_error`: the coded message of this thread's last failure. */
  const char* (*last_error)(void);
} GaussianExpoSplatApi;

/** Type of `gaussianexpo_splat_api`, for `dlsym`. */
typedef const GaussianExpoSplatApi* (*GaussianExpoSplatApiGetter)(uint32_t version);

/** Returns the table if `version` is `GAUSSIANEXPO_SPLAT_API_VERSION`, else null. */
__attribute__((visibility("default"), used)) const GaussianExpoSplatApi* gaussianexpo_splat_api(uint32_t version);

#ifdef __cplusplus
}
#endif

#endif

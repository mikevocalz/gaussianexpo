#ifndef GAUSSIAN_CORE_H
#define GAUSSIAN_CORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct GaussianCloud GaussianCloud;

typedef struct GaussianSplat {
  float position[3];
  float scale[3];
  float rotation[4];
  float opacity;
  float color_dc[3];
} GaussianSplat;

uint32_t gaussian_engine_abi_version(void);
GaussianCloud *gaussian_cloud_new(void);
void gaussian_cloud_free(GaussianCloud *cloud);
size_t gaussian_cloud_count(const GaussianCloud *cloud);
int32_t gaussian_cloud_push(GaussianCloud *cloud, const GaussianSplat *splat);

#ifdef __cplusplus
}
#endif
#endif

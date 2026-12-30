// Finds the splat API the way an outside renderer does, then exports a scene through it.
#include <dlfcn.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "GaussianExpoSplatApi.h"

static void fail(const char* message) {
  fprintf(stderr, "FAIL: %s\n", message);
  exit(1);
}

typedef uint32_t (*LoadScene)(const char* path);

int main(int argc, char** argv) {
  if (argc != 3) {
    fail("usage: splat_api_test <library> <scene file>");
  }
  void* library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
  if (!library) {
    fail(dlerror());
  }
  if (dlsym(library, "gaussian_export_create") || dlsym(library, "gaussian_scene_load")) {
    fail("engine symbols are visible outside the library");
  }
  GaussianExpoSplatApiGetter get = (GaussianExpoSplatApiGetter)dlsym(library, GAUSSIANEXPO_SPLAT_API_SYMBOL);
  LoadScene load = (LoadScene)dlsym(library, "test_load_scene");
  if (!get || !load) {
    fail("the splat API is not exported");
  }
  if (get(GAUSSIANEXPO_SPLAT_API_VERSION + 1)) {
    fail("another version gave a table");
  }
  const GaussianExpoSplatApi* api = get(GAUSSIANEXPO_SPLAT_API_VERSION);
  if (!api || api->version != GAUSSIANEXPO_SPLAT_API_VERSION || api->abi_version != GAUSSIAN_ABI_VERSION) {
    fail("the table does not match this header");
  }

  const uint32_t scene = load(argv[2]);
  if (scene == 0) {
    fail("the scene did not load");
  }
  struct GaussianSplatExport* handle = NULL;
  uint32_t count = 0;
  if (api->create(scene, &handle, &count) != GaussianStatus_Ok || !handle || count == 0) {
    fail(api->last_error());
  }
  struct GaussianWorldSplat* out = calloc(count, sizeof *out);
  const struct GaussianWorldPlacement placement = {{0.0f, 1.5f, -1.5f}, 1.0f, {0.0f, 0.0f, 0.0f, 1.0f}};
  bool written = false;
  if (api->write(handle, &placement, out, count, &written) != GaussianStatus_Ok || !written) {
    fail(api->last_error());
  }
  for (uint32_t i = 0; i < count; ++i) {
    const float* color = out[i].color;
    if (!isfinite(out[i].position[1]) || fabsf(color[3] - out[i].opacity) > 1e-6f) {
      fail("a written splat is malformed");
    }
  }
  if (api->write(handle, &placement, out, count, &written) != GaussianStatus_Ok || written) {
    fail("an unchanged scene was written again");
  }
  if (api->write(handle, &placement, out, count - 1, &written) != GaussianStatus_InvalidArgument ||
      strncmp(api->last_error(), "[E_INVALID_ARGUMENT]", 20) != 0) {
    fail("a short buffer was accepted");
  }
  float expression[68];
  uint32_t channels = 0;
  if (api->expression(handle, expression, 68, &channels) != GaussianStatus_InvalidArgument ||
      strstr(api->last_error(), "not bound to a rig") == NULL) {
    fail("an unbound scene reported an expression");
  }
  api->invalidate(handle);
  if (api->write(handle, NULL, out, count, &written) != GaussianStatus_Ok || !written) {
    fail(api->last_error());
  }
  api->destroy(handle);
  free(out);
  printf("splat API: %u splats exported through %s\n", count, GAUSSIANEXPO_SPLAT_API_SYMBOL);
  return 0;
}

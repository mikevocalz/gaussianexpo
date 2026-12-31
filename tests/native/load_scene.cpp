// Stands in for the JavaScript side, which loads a scene and passes its id to native code.
#include <fstream>
#include <iterator>
#include <vector>

#include "GaussianEngine/gaussian_engine.h"

extern "C" __attribute__((visibility("default"))) uint32_t test_load_scene(const char* path) {
  std::ifstream file(path, std::ios::binary);
  const std::vector<uint8_t> bytes{std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};
  uint32_t scene = 0;
  GaussianSceneInfo info{};
  if (gaussian_scene_load(bytes.data(), bytes.size(), GAUSSIAN_FORMAT_AUTO, GAUSSIAN_AXES_Y_UP, &scene, &info) !=
      GaussianStatus_Ok) {
    return 0;
  }
  return scene;
}
